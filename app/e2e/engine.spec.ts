// The editor in step with the engine: its examples, its loader (files of an
// older format, files it refuses), files written in the current format, and
// the way from a diagnostic to its place.
import { readdir, readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import type { Project } from "../src/engine/bindings";
import { checkProjectIntegrity } from "../src/model/integrity";
import {
  chooseFile,
  connectPorts,
  connectToBus,
  getEvaluation,
  getProject,
  nodeEngine,
  openApp,
  placeByClick,
  saveVia,
  selectedNames,
  waitForEvaluation,
  wires,
} from "./helpers";

const FIXTURES = fileURLToPath(new URL("../../crates/engine/tests/fixtures/", import.meta.url));

/** The symbols and wires on the canvas (a wire that is selected also shows its two ends). */
const drawnNodes = (page: Page) => page.locator('[data-testid^="node-"][data-selected]');
const drawnWires = (page: Page) => page.locator('[data-testid^="wire-"][data-selected]');

/** Open a file from the toolbar; the question about unsaved changes, when it comes, is answered "do not save". */
async function openFile(page: Page, name: string, text: string, discard = false): Promise<void> {
  await chooseFile(
    page,
    async () => {
      await page.getByTestId("tool-open").click();
      if (discard) await page.getByTestId("unsaved-dialog-discard").click();
    },
    { name, text },
  );
}

const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

test("every example of the engine opens from the menu as the engine gives it", async ({ page }) => {
  test.slow();
  const engine = await nodeEngine();
  const examples = engine.exampleProjects();
  expect(examples.length).toBeGreaterThan(0);

  // The menu lists the examples of the engine, by their titles, in its order.
  await page.getByTestId("tool-examples").click();
  await expect(page.getByTestId("examples-menu").getByRole("menuitem")).toHaveCount(examples.length);
  for (const example of examples) await expect(page.getByTestId(`menu-example-${example.id}`)).toContainText(example.title);
  await page.keyboard.press("Escape");

  for (const example of examples) {
    await page.getByTestId("tool-examples").click();
    await page.getByTestId(`menu-example-${example.id}`).click();
    await expect(page.getByTestId("status-file")).toContainText(example.title);
    // The document is the project of the engine, value for value, and nothing is reported or repaired.
    expect(await getProject(page), example.id).toEqual(example.project);
    await expect(page.getByTestId("load-report-dialog")).toHaveCount(0);
    await expect(page.getByTestId("status-modified")).toHaveCount(0);
    // Every component and every wire of it is drawn: no terminal of the engine is unknown to the editor.
    await expect(drawnNodes(page)).toHaveCount(example.project.nodes.length);
    await expect(drawnWires(page)).toHaveCount(example.project.edges.length);
    const check = checkProjectIntegrity(example.project);
    expect(check.repairs, example.id).toEqual([]);
    expect(check.warnings, example.id).toEqual([]);
    // It is evaluated as it stands.
    await waitForEvaluation(page);
    await expect(page.getByTestId("engine-error")).toHaveCount(0);
    expect((await getEvaluation(page))?.inputFingerprint, example.id).toBe(engine.evaluate(example.project).inputFingerprint);
  }
});

test("a file of format 1 is converted when it is opened, and the report of the conversion can be read and copied", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const engine = await nodeEngine();
  const text = await readFile(`${FIXTURES}project-v1.json`, "utf8");
  const loaded = engine.loadProject(text);
  expect(loaded.migratedFrom).toBe(1);
  expect(loaded.warnings.length).toBeGreaterThan(0);

  await openFile(page, "old-plant.prc025.json", text);
  const report = page.getByTestId("load-report-dialog");
  await expect(report).toBeVisible();
  await expect(report).toContainText("The file was converted");
  await expect(page.getByTestId("load-report-dialog-message")).toContainText('"old-plant.prc025.json" was written in file format 1');
  await expect(page.getByTestId("load-report-dialog-message")).toContainText(`current format ${loaded.project.schemaVersion}`);

  // What the loader reports is listed entry by entry: its path in the file and its message, as it gives them.
  const check = checkProjectIntegrity(loaded.project);
  const entries = page.getByTestId("load-report-dialog-items").locator("li");
  await expect(entries).toHaveCount(loaded.warnings.length + check.repairs.length + check.warnings.length);
  for (const [index, warning] of loaded.warnings.entries()) {
    await expect(entries.nth(index)).toContainText(warning.path);
    await expect(entries.nth(index)).toContainText(warning.message);
  }
  await expect(entries.first()).toContainText("Converted");

  // The answer keeps the focus; the list is copied whole with one button.
  await expect(page.getByTestId("load-report-dialog-ok")).toBeFocused();
  await page.getByTestId("load-report-dialog-copy").click();
  await expect(page.getByTestId("load-report-dialog-copied")).toHaveText("Copied.");
  const copied = await clipboard(page);
  expect(copied).toContain("The file was converted");
  for (const warning of loaded.warnings) expect(copied).toContain(`${warning.path}: ${warning.message}`);
  await page.getByTestId("load-report-dialog-ok").click();
  await expect(report).toHaveCount(0);

  // The document is the converted project; the file on disk is not touched, so it counts as modified.
  const opened = await getProject(page);
  expect(opened).toEqual(check.project);
  expect(opened.schemaVersion).toBe(loaded.project.schemaVersion);
  expect(opened.migrationNotes).toEqual(loaded.project.migrationNotes);
  await expect(drawnNodes(page)).toHaveCount(opened.nodes.length);
  await expect(drawnWires(page)).toHaveCount(opened.edges.length);
  await expect(page.getByTestId("status-file")).toContainText("old-plant.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(1);
  await waitForEvaluation(page);
  await expect(page.getByTestId("engine-error")).toHaveCount(0);

  // Saving writes the current format: the loader reads the new file without converting or remarking anything.
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  const again = engine.loadProject(saved.text);
  expect(again.migratedFrom).toBeNull();
  expect(again.warnings).toEqual([]);
  expect({ ...again.project, savedBy: null }).toEqual({ ...opened, savedBy: null });
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
});

test("every file of format 1 the engine keeps as a fixture opens with its report", async ({ page }) => {
  test.slow();
  const engine = await nodeEngine();
  const names = (await readdir(`${FIXTURES}v1`)).filter((name) => name.endsWith(".json")).sort();
  expect(names.length).toBeGreaterThan(5);
  let modified = false;
  for (const name of names) {
    const text = await readFile(`${FIXTURES}v1/${name}`, "utf8");
    const loaded = engine.loadProject(text);
    const check = checkProjectIntegrity(loaded.project);
    await openFile(page, name, text, modified);
    const report = page.getByTestId("load-report-dialog");
    await expect(report, name).toBeVisible();
    await expect(page.getByTestId("load-report-dialog-message")).toContainText(`"${name}" was written in file format 1`);
    const expected = loaded.warnings.length + check.repairs.length + check.warnings.length;
    if (expected > 0) await expect(page.getByTestId("load-report-dialog-items").locator("li")).toHaveCount(expected);
    else await expect(page.getByTestId("load-report-dialog-items")).toHaveCount(0);
    await page.getByTestId("load-report-dialog-ok").click();
    await expect(report).toHaveCount(0);
    expect(await getProject(page), name).toEqual(check.project);
    await expect(drawnNodes(page)).toHaveCount(check.project.nodes.length);
    await expect(drawnWires(page)).toHaveCount(check.project.edges.length);
    await expect(page.getByTestId("status-modified")).toHaveCount(1);
    modified = true;
  }
});

test("a file the loader refuses is not opened, and the reason names the value and can be copied", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const bus = await placeByClick(page, "bus", 400, 200);
  const before = await getProject(page);
  const error = page.getByTestId("error-dialog");

  // A voltage written as text: a value of the wrong type is refused, never replaced by a default.
  const wrong = { ...before, nodes: [{ ...bus, component: { ...bus.component, nominalKv: "345" } }] };
  await openFile(page, "wrong-value.prc025.json", JSON.stringify(wrong), true);
  await expect(error).toBeVisible();
  await expect(page.getByTestId("error-dialog-message")).toHaveText('"wrong-value.prc025.json" could not be opened.');
  // The reason is the loader's, and begins with the place of the value in the file.
  await expect(page.getByTestId("error-dialog-detail")).toContainText("nodes[0].component.nominalKv");
  await page.getByTestId("error-dialog-copy").click();
  await expect(page.getByTestId("error-dialog-copied")).toHaveText("Copied.");
  const copied = await clipboard(page);
  expect(copied).toContain("wrong-value.prc025.json");
  expect(copied).toContain("nodes[0].component.nominalKv");
  await page.getByTestId("error-dialog-ok").click();
  await expect(error).toHaveCount(0);

  // The document on screen is the one from before, under its own name, with its changes.
  expect(await getProject(page)).toEqual(before);
  await expect(page.getByTestId("status-file")).toContainText("Untitled.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(1);
  await expect(drawnNodes(page)).toHaveCount(1);

  // A key written twice states two values for one input: refused as well, with the key.
  const twice = JSON.stringify(before).replace('"nodes":', '"nodes":[],"nodes":');
  await openFile(page, "twice.prc025.json", twice, true);
  await expect(page.getByTestId("error-dialog-detail")).toContainText("nodes");
  await page.keyboard.press("Enter");
  await expect(error).toHaveCount(0);
  expect(await getProject(page)).toEqual(before);
});

test("a small plant is drawn, saved and found again as it was after the page is loaded anew", async ({ page }) => {
  await page.getByTestId("results-toggle").click();
  await placeByClick(page, "grid", 500, 60);
  await placeByClick(page, "bus", 500, 160);
  await placeByClick(page, "syncGenerator", 500, 280);
  await placeByClick(page, "ct", 500, 380);
  await placeByClick(page, "ct", 620, 240);
  await placeByClick(page, "vt", 700, 240);
  await placeByClick(page, "relay", 300, 300);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await connectToBus(page, ["G1", "t"], "BUS1", 100);
  // The neutral end of the unit carries a CT; the relay reads it and the VT on its inputs.
  await connectPorts(page, ["G1", "n"], ["CT1", "a"]);
  await connectToBus(page, ["VT1", "p"], "BUS1", 180);
  await connectPorts(page, ["CT1", "s"], ["R1", "i"]);
  await connectPorts(page, ["VT1", "s"], ["R1", "v"]);
  // A CT secondary is not taken by the voltage input.
  await connectPorts(page, ["CT2", "s"], ["R1", "v"]);
  await expect(page.getByTestId("notice")).toContainText("A CT secondary connects to a current input of the relay");
  expect(await wires(page)).toEqual(
    ["GRID1.t-BUS1.*", "G1.t-BUS1.*", "G1.n-CT1.a", "VT1.p-BUS1.*", "CT1.s-R1.i", "VT1.s-R1.v"].sort(),
  );

  const drawn = await getProject(page);
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  const written = JSON.parse(saved.text) as Project;
  expect({ ...written, savedBy: null }).toEqual(drawn);
  expect(written.schemaVersion).toBe((await nodeEngine()).loadProject(saved.text).project.schemaVersion);

  // The page is loaded anew: an empty document, and no unsaved work to offer.
  await page.reload();
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
  await expect(page.getByTestId("restore-dialog")).toHaveCount(0);
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");

  await openFile(page, saved.name, saved.text);
  await expect(page.getByTestId("status-counts")).toHaveText("7 components, 6 wires");
  await expect(page.getByTestId("load-report-dialog")).toHaveCount(0);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  const found = await getProject(page);
  expect(found).toEqual(written);
  expect({ ...found, savedBy: null }).toEqual(drawn);
  await expect(drawnNodes(page)).toHaveCount(7);
  await expect(drawnWires(page)).toHaveCount(6);
  expect(await wires(page)).toEqual(
    ["GRID1.t-BUS1.*", "G1.t-BUS1.*", "G1.n-CT1.a", "VT1.p-BUS1.*", "CT1.s-R1.i", "VT1.s-R1.v"].sort(),
  );
  // Saved again without a change, the file is the same, byte for byte.
  const again = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(again.text).toBe(saved.text);
});

test("a diagnostic of the study, clicked in the list, brings the user to its place", async ({ page }) => {
  // Two units drawn by hand; what the study says about them comes with the file.
  await placeByClick(page, "syncGenerator", 400, 200);
  await placeByClick(page, "syncGenerator", 600, 200);
  const drawn = await getProject(page);
  const [first, second] = drawn.nodes as [Project["nodes"][0], Project["nodes"][0]];
  const study: Project = {
    ...drawn,
    operatingConfigurations: {
      // G2 runs only with G1, and the one state that has G2 in service is not evaluated.
      dependences: [{ unit: second.id, runsOnlyWith: [first.id] }],
      changes: [
        { inService: [first.id, second.id], outOfService: [], evaluated: false, reason: "Not an operating state.", realPower: [] },
        // A change that names no state the tool generates.
        { inService: [second.id], outOfService: [first.id], evaluated: false, reason: "", realPower: [] },
      ],
    },
    assumptions: [{ id: "ua-1", title: "", statement: "", appliesTo: [], reference: "", by: "", date: "" }],
  };
  await openFile(page, "study.prc025.json", JSON.stringify(study), true);
  await waitForEvaluation(page);
  expect(await getProject(page)).toEqual(study);

  // The list shows what the engine returns, each with the name of its place.
  const evaluation = (await getEvaluation(page))!;
  const codes = evaluation.diagnostics.map((diagnostic) => diagnostic.code);
  expect(codes).toEqual(expect.arrayContaining(["unit-never-in-service", "configuration-entry-not-applied", "user-assumption-incomplete"]));
  const list = page.getByTestId("results-diagnostics");
  const row = (code: string) => list.locator(`li[data-code="${code}"]`);
  await expect(list.locator("li")).toHaveCount(evaluation.diagnostics.length);

  // About a unit: the unit is selected on the diagram, and no dialog is in the way.
  await expect(row("unit-never-in-service")).toContainText("G2");
  await row("unit-never-in-service").getByTestId("diagnostic-open").click();
  expect(await selectedNames(page)).toEqual(["G2"]);
  await expect(page.locator('[role="dialog"]')).toHaveCount(0);

  // About a stored change of the operating configurations: their page opens on that entry.
  const notApplied = evaluation.diagnostics.find((diagnostic) => diagnostic.code === "configuration-entry-not-applied")!;
  expect(notApplied.at?.path).toBe("operatingConfigurations.changes[1]");
  await expect(row("configuration-entry-not-applied")).toContainText("Operating configurations");
  await row("configuration-entry-not-applied").getByTestId("diagnostic-open").click();
  const configurations = page.getByTestId("operating-configurations-dialog");
  await expect(configurations).toBeVisible();
  await expect(configurations.locator('[data-field="operatingConfigurations.changes[1]"]')).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(configurations).toHaveCount(0);

  // About an assumption of the user: the page of the assumptions, on that assumption.
  await row("user-assumption-incomplete").getByTestId("diagnostic-open").click();
  const record = page.getByTestId("basis-record-dialog");
  await expect(record).toBeVisible();
  await expect(record.locator('[data-field="assumptions[ua-1]"]')).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(record).toHaveCount(0);

  // The count of warnings in the status bar leads to the first of them, with the results open.
  await page.getByTestId("results-toggle").click();
  await expect(page.getByTestId("results-body")).toHaveCount(0);
  const warnings = evaluation.diagnostics.filter((diagnostic) => diagnostic.severity === "warning");
  await expect(page.getByTestId("status-warnings")).toHaveText(`${warnings.length} warnings`);
  await page.getByTestId("status-warnings").click();
  await expect(page.getByTestId("results-body")).toBeVisible();
  const firstPlace = warnings.find((diagnostic) => diagnostic.at !== null)!.at!;
  if (firstPlace.target === "node") {
    const name = study.nodes.find((node) => node.id === firstPlace.nodeId)?.name ?? "";
    expect(await selectedNames(page)).toEqual([name]);
    await expect(page.locator('[role="dialog"]')).toHaveCount(0);
  } else {
    await expect(page.locator('[role="dialog"]')).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.locator('[role="dialog"]')).toHaveCount(0);
  }

  // Going there changed nothing in the project.
  expect(await getProject(page)).toEqual(study);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
});

test("the copy of the engine's data that the unit tests use is what the engine gives", async () => {
  const engine = await nodeEngine();
  const stored = JSON.parse(await readFile(fileURLToPath(new URL("../src/test/engine-data.json", import.meta.url)), "utf8")) as unknown;
  // Out of date after a change of the engine: run `npm run wasm`, then `npm run engine-data`, in app/.
  expect(stored).toEqual(engine.engineData());
});
