// Project files: save, open, the unsaved-changes guard, bad files, and the
// crash-recovery draft.
import { expect, test, type Page } from "@playwright/test";
import {
  acceptLeavePrompt,
  chooseFile,
  connectToBus,
  getProject,
  names,
  nodeEngine,
  openApp,
  placeByClick,
  saveVia,
} from "./helpers";

const APP = "PRC-025 Loadability Studio";

/** The crash-recovery drafts in storage (one per window that has unsaved work). */
const drafts = (page: Page): Promise<string[]> =>
  page.evaluate(() =>
    Object.keys(localStorage)
      .filter((key) => key.startsWith("prc025.draft.v1"))
      .map((key) => localStorage.getItem(key) ?? ""),
  );

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

test("saves a project file and opens it again unchanged", async ({ page }) => {
  await expect(page).toHaveTitle(`Untitled.prc025.json – ${APP}`);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);

  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await expect(page).toHaveTitle(`Untitled.prc025.json (modified) – ${APP}`);
  await expect(page.getByTestId("status-modified")).toHaveText("(modified)");

  // Save: pretty JSON with a final newline, named *.prc025.json.
  const built = await getProject(page);
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(saved.name).toBe("Untitled.prc025.json");
  expect(saved.text.endsWith("}\n")).toBe(true);
  expect(saved.text).toBe(`${JSON.stringify(JSON.parse(saved.text), null, 2)}\n`);
  // The file holds the project and names the application that wrote it; the document itself is not changed by saving.
  const written = { ...built, savedBy: { application: APP, version: expect.stringMatching(/^\d+\.\d+\.\d+/) } };
  expect(JSON.parse(saved.text)).toEqual(written);
  expect(await getProject(page)).toEqual(built);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  await expect(page).toHaveTitle(`Untitled.prc025.json – ${APP}`);
  // A download is not called "saved": the browser decides whether and where the file is kept.
  await expect(page.getByTestId("notice")).toContainText("Downloaded Untitled.prc025.json");

  // The engine reads the file back without changing anything and has nothing to say about it.
  const engine = await nodeEngine();
  const readBack = engine.loadProject(saved.text);
  expect(readBack.project).toEqual(written);
  expect(readBack.migratedFrom).toBeNull();
  expect(readBack.warnings).toEqual([]);

  // Undo back to the saved state is "not modified" again; a new edit is.
  await placeByClick(page, "load", 500, 300);
  await expect(page.getByTestId("status-modified")).toHaveCount(1);
  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("status-modified")).toHaveCount(0);

  // Nothing to save, so New replaces the document without asking.
  await page.getByTestId("tool-new").click();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await expect(page.getByTestId("unsaved-dialog")).toHaveCount(0);
  await expect(page.getByTestId("tool-undo")).toBeDisabled();

  // Open the saved file under another name.
  await chooseFile(page, () => page.getByTestId("tool-open").click(), {
    name: "plant-a.prc025.json",
    text: saved.text,
  });
  await expect(page.getByTestId("status-file")).toContainText("plant-a.prc025.json");
  // The same project, as the file holds it: nothing to report, nothing modified.
  expect(await getProject(page)).toEqual(written);
  await expect(page.getByTestId("load-report-dialog")).toHaveCount(0);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  await expect(page.getByTestId("tool-undo")).toBeDisabled();
  await expect(page).toHaveTitle(`plant-a.prc025.json – ${APP}`);
  await expect(page.locator('[data-testid^="node-"]')).toHaveCount(2);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(1);

  // Save as writes the same bytes again.
  const again = await saveVia(page, () => page.getByTestId("tool-save-as").click());
  expect(again.name).toBe("plant-a.prc025.json");
  expect(again.text).toBe(saved.text);
});

test("a file the engine refuses shows its message and leaves the document alone", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  const before = await getProject(page);
  const error = page.getByTestId("error-dialog");

  const open = (name: string, text: string) =>
    chooseFile(
      page,
      async () => {
        await page.getByTestId("tool-open").click();
        await page.getByTestId("unsaved-dialog-discard").click();
      },
      { name, text },
    );

  // Not JSON at all.
  await open("notes.json", "this is not a project");
  await expect(error).toBeVisible();
  await expect(error).toContainText("The file could not be opened");
  // The headline says what happened; the engine says why (as a sentence).
  await expect(page.getByTestId("error-dialog-message")).toHaveText('"notes.json" could not be opened.');
  await expect(page.getByTestId("error-dialog-detail")).toContainText("The project file could not be read");
  await page.getByTestId("error-dialog-ok").click();
  await expect(error).toHaveCount(0);
  expect(await getProject(page)).toEqual(before);
  await expect(page.getByTestId("status-file")).toContainText("Untitled.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(1);

  // Valid JSON that is not a project.
  await open("other.json", JSON.stringify({ nodes: 5 }));
  await expect(page.getByTestId("error-dialog-detail")).toContainText("The project file could not be read");
  await page.keyboard.press("Escape");
  await expect(error).toHaveCount(0);

  // A file from a newer version of the tool.
  await open("future.prc025.json", JSON.stringify({ ...before, schemaVersion: 99 }));
  // A file that is a project, only from a later version, is not called invalid.
  await expect(page.getByTestId("error-dialog-message")).toHaveText('"future.prc025.json" could not be opened.');
  await expect(page.getByTestId("error-dialog-detail")).toContainText("newer version");
  await page.keyboard.press("Enter");
  await expect(error).toHaveCount(0);
  expect(await getProject(page)).toEqual(before);
});

test("asks before unsaved changes are replaced", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  const dialog = page.getByTestId("unsaved-dialog");

  // Cancel (button or Escape) keeps the document.
  await page.getByTestId("tool-new").click();
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("unsaved-dialog-message")).toContainText("Untitled.prc025.json");
  await page.getByTestId("unsaved-dialog-cancel").click();
  await expect(dialog).toHaveCount(0);
  expect(await names(page)).toEqual(["GRID1"]);
  await page.keyboard.press("Control+n");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await names(page)).toEqual(["GRID1"]);

  // Editor shortcuts are off while the question is open.
  await page.getByTestId("tool-new").click();
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Delete");
  expect(await names(page)).toEqual(["GRID1"]);

  // Save, then go on. Here the browser is only handed a download (where it
  // goes, and whether it is kept, is not known), so the document is let go
  // only when the user says the file is there.
  const saved = await saveVia(page, () => page.getByTestId("unsaved-dialog-save").click());
  expect(JSON.parse(saved.text).nodes).toHaveLength(1);
  const download = page.getByTestId("download-dialog");
  await expect(download).toBeVisible();
  await expect(page.getByTestId("download-dialog-message")).toContainText("Untitled.prc025.json");
  expect(await names(page)).toEqual(["GRID1"]);
  // The download did not arrive (the browser asked where to keep it and that
  // was cancelled, say): Cancel keeps the document, and it has not become
  // "saved" by the attempt. The modified mark and the recovery copy stay.
  await page.getByTestId("download-dialog-cancel").click();
  await expect(download).toHaveCount(0);
  expect(await names(page)).toEqual(["GRID1"]);
  await expect(page.getByTestId("status-modified")).toHaveCount(1);
  await expect(page).toHaveTitle(`Untitled.prc025.json (modified) – ${APP}`);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(1);
  expect((await drafts(page))[0]).toContain("GRID1");

  // So New asks again. This time the file is there: Continue lets the document go.
  await page.getByTestId("tool-new").click();
  await expect(dialog).toBeVisible();
  await saveVia(page, () => page.getByTestId("unsaved-dialog-save").click());
  await page.getByTestId("download-dialog-continue").click();
  await expect(download).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(0);

  // "Do not save" discards.
  await placeByClick(page, "load", 300, 80);
  await page.getByTestId("tool-new").click();
  await page.getByTestId("unsaved-dialog-discard").click();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  // The new document starts its own names and history.
  expect((await placeByClick(page, "load", 300, 80)).name).toBe("LD1");
});

test("offers unsaved work again after the page was closed", async ({ page }) => {
  acceptLeavePrompt(page);
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const built = await getProject(page);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(1);
  await expect.poll(() => drafts(page).then((found) => found[0]?.includes("BUS1") ?? false)).toBe(true);

  // Restore.
  await page.reload();
  const restore = page.getByTestId("restore-dialog");
  await expect(restore).toBeVisible();
  await expect(page.getByTestId("restore-dialog-message")).toContainText("Unsaved work");
  await page.getByTestId("restore-dialog-restore").click();
  await expect(restore).toHaveCount(0);
  expect(await getProject(page)).toEqual(built);
  await expect(page.getByTestId("status-modified")).toHaveCount(1);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(1);

  // Discard: the draft is gone for good.
  await page.reload();
  await expect(restore).toBeVisible();
  await page.getByTestId("restore-dialog-discard").click();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await page.reload();
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await expect(restore).toHaveCount(0);

  // A saved document leaves no draft behind.
  await placeByClick(page, "load", 300, 80);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(1);
  await saveVia(page, () => page.keyboard.press("Control+s"));
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(0);
});

test("an edit made just before the page goes away is in the recovered work", async ({ page }) => {
  acceptLeavePrompt(page);
  await placeByClick(page, "grid", 300, 80);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(1);

  // The last edit, and the page is gone before the usual pause has passed.
  await page.getByTestId("palette-load").click();
  await page.mouse.click(600, 400);
  await page.reload();
  await expect(page.getByTestId("restore-dialog")).toBeVisible();
  await page.getByTestId("restore-dialog-restore").click();
  expect(await names(page)).toEqual(["GRID1", "LD1"]);
});

test("every window keeps its own recovery copy", async ({ page, context }) => {
  // Window A has unsaved work.
  await placeByClick(page, "grid", 300, 80);
  await expect.poll(() => drafts(page).then((found) => found.length)).toBe(1);

  // Window B, opened next to it, is not offered the work of A, which is still open.
  const second = await context.newPage();
  await openApp(second);
  await expect(second.getByTestId("restore-dialog")).toHaveCount(0);
  // B makes and saves a document of its own: only its own copy comes and goes.
  await placeByClick(second, "load", 300, 80);
  await expect.poll(() => drafts(second).then((found) => found.length)).toBe(2);
  await saveVia(second, () => second.keyboard.press("Control+s"));
  await expect.poll(() => drafts(second).then((found) => found.length)).toBe(1);
  expect((await drafts(second))[0]).toContain("GRID1");

  // A goes away without saving. A window opened afterwards is offered its work.
  await page.close({ runBeforeUnload: false });
  const third = await context.newPage();
  await openApp(third);
  await expect(third.getByTestId("restore-dialog")).toBeVisible();
  await third.getByTestId("restore-dialog-restore").click();
  expect(await names(third)).toEqual(["GRID1"]);
  // The copy now belongs to the window that took it over; B is still not offered it.
  await expect.poll(() => drafts(third).then((found) => found.length)).toBe(1);
  await second.reload();
  await expect(second.getByTestId("status-engine")).toContainText(/Engine \d/);
  await expect(second.getByTestId("restore-dialog")).toHaveCount(0);
});

test("a file whose diagram does not hang together is repaired when opened, and says so", async ({ page }) => {
  // Built with the interface, then damaged as a hand edit or another tool would.
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await placeByClick(page, "load", 500, 300);
  const good = await getProject(page);
  const [grid, bus, load] = good.nodes as [(typeof good.nodes)[0], (typeof good.nodes)[0], (typeof good.nodes)[0]];
  const wire = good.edges[0]!;
  const damaged = {
    ...good,
    nodes: [
      grid,
      bus,
      { ...load, id: grid.id }, // the same id twice
      { ...load, id: "n-extra", name: "", x: 600, y: 300, rotation: 45 }, // no name, impossible rotation
    ],
    edges: [
      wire,
      { ...wire, id: "e-lost", to: { node: "n-missing", port: "t" } }, // to a component that does not exist
      { ...wire, id: "e-port", from: { node: grid.id, port: "nope" } }, // from a terminal the grid does not have
    ],
  };
  // The loader of the engine reads the file: the rotation is the one thing it has to say.
  const engine = await nodeEngine();
  const loaderWarnings = engine.loadProject(JSON.stringify(damaged)).warnings;
  expect(loaderWarnings.map((warning) => [warning.code, warning.path])).toEqual([["display-value-reset", "nodes[3].rotation"]]);

  await chooseFile(
    page,
    async () => {
      await page.getByTestId("tool-open").click();
      await page.getByTestId("unsaved-dialog-discard").click();
    },
    { name: "edited.prc025.json", text: JSON.stringify(damaged) },
  );
  const report = page.getByTestId("load-report-dialog");
  await expect(report).toBeVisible();
  await expect(report).toContainText("The file was changed on opening");
  await expect(page.getByTestId("load-report-dialog-message")).toContainText('"edited.prc025.json"');
  // One list: what the loader reports, with its path and in its words, then what the editor put right.
  const entries = page.getByTestId("load-report-dialog-items").locator("li");
  await expect(entries).toHaveCount(4);
  await expect(entries.nth(0)).toContainText("Reset");
  await expect(entries.nth(0)).toContainText("nodes[3].rotation");
  await expect(entries.nth(0)).toContainText(loaderWarnings[0]!.message);
  const list = page.getByTestId("load-report-dialog-items");
  await expect(list).toContainText("Gave a new id to 1 component whose id was already used by another component (LD1).");
  await expect(list).toContainText("Named 1 component that had no name (LD2).");
  await expect(list).toContainText("Removed 2 wires that named components or terminals that do not exist.");
  await page.getByTestId("load-report-dialog-ok").click();
  await expect(report).toHaveCount(0);

  // What is shown is what is stored: four components with ids of their own, one wire.
  const opened = await getProject(page);
  expect(new Set(opened.nodes.map((node) => node.id)).size).toBe(4);
  expect(opened.nodes.map((node) => node.name).sort()).toEqual(["BUS1", "GRID1", "LD1", "LD2"]);
  expect(opened.nodes.map((node) => node.rotation)).toEqual([0, 0, 0, 90]);
  expect(opened.edges).toEqual([wire]);
  await expect(page.locator('[data-testid^="node-"]')).toHaveCount(4);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(1);
  await expect(page.getByTestId("status-counts")).toHaveText("4 components, 1 wire");
  // The document differs from the file, so it counts as modified; the file is untouched until saved.
  await expect(page.getByTestId("status-file")).toContainText("edited.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(1);

  // A file that is in order opens without a word.
  await chooseFile(
    page,
    async () => {
      await page.getByTestId("tool-open").click();
      await page.getByTestId("unsaved-dialog-discard").click();
    },
    { name: "good.prc025.json", text: JSON.stringify(good) },
  );
  await expect(page.getByTestId("status-file")).toContainText("good.prc025.json");
  await expect(report).toHaveCount(0);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  expect(await getProject(page)).toEqual(good);

  // The same file as Windows PowerShell writes it: UTF-16 with a byte order mark.
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.getByTestId("tool-open").click()]);
  await chooser.setFiles({
    name: "utf16.prc025.json",
    mimeType: "application/json",
    buffer: Buffer.from(`\ufeff${JSON.stringify(good)}`, "utf16le"),
  });
  await expect(page.getByTestId("status-file")).toContainText("utf16.prc025.json");
  await expect(report).toHaveCount(0);
  expect(await getProject(page)).toEqual(good);

  // A format version that never existed: the loader refuses the file, and the document stays.
  expect(() => engine.loadProject(JSON.stringify({ ...good, schemaVersion: 0 }))).toThrow(/schemaVersion/);
  await chooseFile(page, () => page.getByTestId("tool-open").click(), {
    name: "version0.prc025.json",
    text: JSON.stringify({ ...good, schemaVersion: 0 }),
  });
  await expect(page.getByTestId("error-dialog-detail")).toContainText("schemaVersion");
  await page.getByTestId("error-dialog-ok").click();
  await expect(report).toHaveCount(0);
  expect(await getProject(page)).toEqual(good);
  await expect(page.getByTestId("status-file")).toContainText("utf16.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
});

test("a project that the engine could not read back is not saved without a warning", async ({ page }) => {
  await placeByClick(page, "asyncResource", 300, 200);
  const project = await getProject(page);
  // A value no dialog of this version writes: a fraction where the engine wants a whole number.
  const broken = { ...project, nodes: [{ ...project.nodes[0]!, component: { ...project.nodes[0]!.component, unitCount: 2.5 } }] };
  const engine = await nodeEngine();
  expect(() => engine.loadProject(JSON.stringify(broken))).toThrow();
  await page.evaluate((next) => window.__prc025!.loadProject(next as never), broken);

  // The engine cannot evaluate it either. That is said in the results and in
  // the status bar, and no figures stand beside it as if they were results.
  await expect(page.getByTestId("results-engine-error")).toBeVisible();
  await expect(page.getByTestId("engine-error")).toBeVisible();
  await expect(page.getByTestId("results-summary")).toHaveCount(0);
  await expect(page.getByTestId("results-not-evaluated")).toHaveText("Not evaluated");
  expect(await page.evaluate(() => window.__prc025!.getEvaluation())).toBeNull();

  let downloads = 0;
  page.on("download", () => downloads++);
  await page.keyboard.press("Control+s");
  const check = page.getByTestId("save-check-dialog");
  await expect(check).toBeVisible();
  await expect(page.getByTestId("save-check-dialog-message")).toContainText("would not open again");
  await expect(page.getByTestId("save-check-dialog-detail")).not.toBeEmpty();
  // Enter takes the safe answer.
  await page.keyboard.press("Enter");
  await expect(check).toHaveCount(0);
  expect(downloads).toBe(0);

  // A copy can still be kept on purpose.
  const saved = await saveVia(page, async () => {
    await page.keyboard.press("Control+s");
    await page.getByTestId("save-check-dialog-save").click();
  });
  // The copy is the project as it is, with the application that wrote it named in it.
  expect({ ...JSON.parse(saved.text), savedBy: null }).toEqual(broken);
});

test("New, Open and Save work after the file window was closed without a word from the browser", async ({ page }) => {
  // Older browsers do not report that the file window was closed without a
  // choice, and nothing else tells the page either: here the file window
  // opens, nothing is chosen, and no event of any kind follows.
  const first = page.waitForEvent("filechooser");
  await page.keyboard.press("Control+o");
  await first;
  await expect(page.locator('[data-testid="file-input"]')).toHaveCount(1);

  // Save is not held up by the Open that never ended ...
  await placeByClick(page, "grid", 300, 80);
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(JSON.parse(saved.text).nodes).toHaveLength(1);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  // ... and what it waited with is gone.
  await expect(page.locator('[data-testid="file-input"]')).toHaveCount(0);

  // The same from a toolbar button, and for New and Open.
  const second = page.waitForEvent("filechooser");
  await page.getByTestId("tool-open").click();
  await second;
  await page.getByTestId("tool-new").click();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  const third = page.waitForEvent("filechooser");
  await page.keyboard.press("Control+o");
  await third;
  await chooseFile(page, () => page.keyboard.press("Control+o"), { name: "again.prc025.json", text: saved.text });
  await expect(page.getByTestId("status-file")).toContainText("again.prc025.json");
  expect(await names(page)).toEqual(["GRID1"]);
  // Only the file window that is waiting now counts: one hidden input at most.
  await expect(page.locator('[data-testid="file-input"]')).toHaveCount(0);
});

test("with file pickers: Save in the unsaved-changes question, then the open picker asks for a click of its own", async ({ page }) => {
  // A project file as Windows Notepad saves it, with a byte order mark in front.
  await placeByClick(page, "load", 300, 80);
  const other = `﻿${JSON.stringify(await getProject(page))}`;

  // Chrome and Edge: file pickers. The open picker refuses when the click
  // that asked for it has been used up by the save picker before it.
  await page.addInitScript((fileText) => {
    const record = { saved: [] as string[], opens: 0 };
    const target = window as unknown as Record<string, unknown>;
    target.__pickers = record;
    target.showSaveFilePicker = async (options: { suggestedName?: string }) => ({
      kind: "file",
      name: options.suggestedName ?? "saved.prc025.json",
      createWritable: async () => ({
        write: async (data: string | Blob) => {
          record.saved.push(typeof data === "string" ? data : await data.text());
        },
        close: async () => undefined,
      }),
    });
    target.showOpenFilePicker = async () => {
      record.opens++;
      if (record.opens === 1) throw new DOMException("User activation required.", "NotAllowedError");
      return [{ kind: "file", name: "other.prc025.json", getFile: async () => new File([fileText], "other.prc025.json", { type: "application/json" }) }];
    };
  }, other);
  await page.goto("/");
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
  // The page before was left with unsaved work, which is offered now. It is not wanted here.
  await page.getByTestId("restore-dialog-discard").click();
  await expect(page.getByTestId("restore-dialog")).toHaveCount(0);
  const record = () =>
    page.evaluate(() => (window as unknown as { __pickers: { saved: string[]; opens: number } }).__pickers);

  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  const mine = await getProject(page);
  await page.getByTestId("tool-open").click();
  await page.getByTestId("unsaved-dialog-save").click();

  // Saved through the picker (a real save: no "check the download" question) ...
  await expect.poll(async () => (await record()).saved.length).toBe(1);
  expect({ ...JSON.parse((await record()).saved[0]!), savedBy: null }).toEqual(mine);
  await expect(page.getByTestId("download-dialog")).toHaveCount(0);
  // ... and instead of an error box, a button whose click the picker accepts.
  const again = page.getByTestId("open-again-dialog");
  await expect(again).toBeVisible();
  await expect(page.getByTestId("error-dialog")).toHaveCount(0);
  expect(await names(page)).toEqual(["BUS1", "GRID1"]);
  await page.getByTestId("open-again-dialog-choose").click();

  await expect(page.getByTestId("status-file")).toContainText("other.prc025.json");
  await expect(page.getByTestId("error-dialog")).toHaveCount(0);
  expect((await record()).opens).toBe(2);
  // The byte order mark did not stop the file from opening.
  expect(await names(page)).toEqual(["LD1"]);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
});

test("results and messages belong to the document on screen", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("status-evaluating")).toHaveAttribute("data-active", "false");
  await expect.poll(() => page.evaluate(() => window.__prc025!.getEvaluation() !== null)).toBe(true);

  // An error message goes away with the next change, so it cannot be read as being about it.
  await page.getByTestId("canvas").focus();
  await page.keyboard.press("c");
  await expect(page.getByTestId("notice")).toHaveText("Select exactly two components to connect them.");
  await placeByClick(page, "load", 500, 300);
  await expect(page.getByTestId("notice")).toHaveCount(0, { timeout: 2000 });

  // Another document: the results of the one before are gone at once, not when the engine has caught up.
  await expect.poll(() => page.evaluate(() => window.__prc025!.getEvaluation() !== null)).toBe(true);
  const stale = await page.evaluate(() => {
    const hook = window.__prc025!;
    hook.loadProject({ ...hook.getProject(), nodes: [], edges: [] });
    return hook.getEvaluation();
  });
  expect(stale).toBeNull();
  await expect.poll(() => page.evaluate(() => window.__prc025!.getEvaluation() !== null)).toBe(true);
});
