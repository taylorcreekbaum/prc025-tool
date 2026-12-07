// The application frame: toolbar, palette, results panel, status bar, themes,
// project-level dialogs and the file shortcuts.
import { expect, test } from "@playwright/test";
import {
  chooseFile,
  connectToBus,
  getEvaluation,
  getProject,
  names,
  openApp,
  placeByClick,
  saveVia,
  waitForEvaluation,
} from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

test("starts with an empty diagram, the palette and the engine version", async ({ page }) => {
  await expect(page.getByTestId("canvas-empty")).toBeVisible();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await expect(page.getByTestId("status-file")).toContainText("Untitled.prc025.json");
  await expect(page.getByTestId("status-engine")).toHaveText(/^Engine \d+\.\d+\.\d+/);

  // Every component type is in the palette, in its group.
  const palette = page.getByTestId("palette");
  const types = [
    "grid",
    "syncGenerator",
    "asyncResource",
    "bus",
    "line",
    "transformer2W",
    "transformer3W",
    "breaker",
    "load",
    "reactiveDevice",
    "ct",
    "vt",
    "relay",
  ];
  await expect(palette.locator('[data-testid^="palette-"]')).toHaveCount(types.length);
  for (const type of types) await expect(page.getByTestId(`palette-${type}`)).toBeVisible();
  for (const group of ["Sources", "Network", "Loads and compensation", "Instrument transformers", "Protection"]) {
    await expect(palette.getByText(group, { exact: true })).toBeVisible();
  }
  await expect(page.getByTestId("palette-transformer2W")).toHaveText("Two-winding transformer");

  // The hint goes away with the first component.
  await placeByClick(page, "bus", 400, 200);
  await expect(page.getByTestId("canvas-empty")).toHaveCount(0);
});

test("toolbar buttons say what they do and which key does the same", async ({ page }) => {
  const titles: Record<string, string> = {
    "tool-new": "New project (Ctrl+N)",
    "tool-open": "Open (Ctrl+O)",
    "tool-save": "Save (Ctrl+S)",
    "tool-save-as": "Save as (Ctrl+Shift+S)",
    "tool-undo": "Undo (Ctrl+Z)",
    "tool-redo": "Redo (Ctrl+Y)",
    "tool-rotate": "Rotate (R)",
    "tool-delete": "Delete (Delete)",
    "tool-zoom-out": "Zoom out",
    "tool-zoom-reset": "Zoom to 100 %",
    "tool-zoom-in": "Zoom in",
    "tool-fit": "Fit to window",
    "tool-minimap": "Overview map",
    "tool-project-info": "Project information",
    "tool-study-settings": "Study settings",
    "tool-theme": "Switch to dark theme",
  };
  for (const [id, title] of Object.entries(titles)) {
    await expect(page.getByTestId(id), id).toHaveAttribute("title", title);
    await expect(page.getByTestId(id), id).toHaveAccessibleName(/\S/);
  }
  await expect(page.getByTestId("tool-examples")).toHaveAccessibleName(/Examples/);

  // Nothing to undo, rotate or delete yet.
  for (const id of ["tool-undo", "tool-redo", "tool-rotate", "tool-delete"]) {
    await expect(page.getByTestId(id)).toBeDisabled();
  }
  await placeByClick(page, "grid", 300, 100);
  for (const id of ["tool-undo", "tool-rotate", "tool-delete"]) await expect(page.getByTestId(id)).toBeEnabled();

  // Palette entries explain themselves too.
  await expect(page.getByTestId("palette-ct")).toHaveAttribute("title", /Current transformer/);
});

test("every control can be reached and used from the keyboard", async ({ page }) => {
  // Tab walks the toolbar first, then the palette.
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("tool-new")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("tool-open")).toBeFocused();

  const focusable = await page
    .locator('[data-testid^="tool-"], [data-testid^="palette-"], [data-testid="results-toggle"], [data-testid="canvas"]')
    .evaluateAll((elements) => elements.filter((element) => (element as HTMLElement).tabIndex < 0).length);
  expect(focusable).toBe(0);

  // A toolbar button works with Space, a dialog closes with Escape and focus comes back.
  await page.getByTestId("tool-project-info").focus();
  await page.keyboard.press("Space");
  await expect(page.getByTestId("project-info-dialog")).toBeVisible();
  await expect(page.getByTestId("field-facility-name")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("project-info-dialog")).toHaveCount(0);
  await expect(page.getByTestId("tool-project-info")).toBeFocused();

  // Tab stays inside an open dialog.
  await page.keyboard.press("Enter");
  const dialog = page.getByTestId("project-info-dialog");
  await expect(dialog).toBeVisible();
  for (let index = 0; index < 20; index++) {
    await page.keyboard.press("Tab");
    expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
  }
  await page.keyboard.press("Shift+Tab");
  expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
  await page.keyboard.press("Escape");

  // The palette places a component without the mouse.
  await page.getByTestId("palette-relay").focus();
  await page.keyboard.press("Enter");
  expect(await names(page)).toEqual(["R1"]);
});

test("switches between the light and the dark theme and remembers the choice", async ({ page }) => {
  const root = page.locator("html");
  await expect(root).toHaveAttribute("data-theme", "light");
  const light = await page.getByTestId("canvas").evaluate((element) => getComputedStyle(element).backgroundColor);

  await page.getByTestId("tool-theme").click();
  await expect(root).toHaveAttribute("data-theme", "dark");
  await expect(page.getByTestId("tool-theme")).toHaveAttribute("title", "Switch to light theme");
  const dark = await page.getByTestId("canvas").evaluate((element) => getComputedStyle(element).backgroundColor);
  expect(dark).not.toBe(light);

  await page.reload();
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
  await expect(root).toHaveAttribute("data-theme", "dark");
  await page.getByTestId("tool-theme").click();
  await expect(root).toHaveAttribute("data-theme", "light");
});

test("follows the system theme until one is chosen", async ({ browser }) => {
  const context = await browser.newContext({ colorScheme: "dark" });
  const page = await context.newPage();
  await openApp(page);
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await context.close();
});

test("the examples menu is ready for the examples the engine will supply", async ({ page }) => {
  await page.getByTestId("tool-examples").click();
  const menu = page.getByTestId("examples-menu");
  await expect(menu).toBeVisible();
  const items = menu.getByRole("menuitem");
  if ((await page.getByTestId("menu-examples-empty").count()) > 0) {
    await expect(items).toHaveText(["No examples yet"]);
    await expect(page.getByTestId("menu-examples-empty")).toHaveAttribute("aria-disabled", "true");
    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);
  } else {
    // The engine has examples: the first one opens as a new document.
    await items.first().click();
    await expect(menu).toHaveCount(0);
    await expect(page.locator('[data-testid^="node-"]').first()).toBeVisible();
  }
});

test("project information is edited in a dialog and is one undo step", async ({ page }) => {
  await page.getByTestId("tool-project-info").click();
  const dialog = page.getByTestId("project-info-dialog");
  await expect(dialog).toBeVisible();
  await page.getByTestId("field-facility-name").fill("Cedar Ridge Plant");
  await page.getByTestId("field-entity-name").fill("Cedar Ridge Power LLC");

  // Apply commits and keeps the dialog open; OK with nothing new adds no step.
  await page.getByTestId("project-info-dialog-apply").click();
  await expect(dialog).toBeVisible();
  expect((await getProject(page)).info.facilityName).toBe("Cedar Ridge Plant");
  await page.getByTestId("project-info-dialog-ok").click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status-modified")).toHaveCount(1);

  await page.keyboard.press("Control+z");
  const info = (await getProject(page)).info;
  expect([info.facilityName, info.entityName]).toEqual(["", ""]);
  await expect(page.getByTestId("tool-undo")).toBeDisabled();
  await page.keyboard.press("Control+y");
  expect((await getProject(page)).info.entityName).toBe("Cedar Ridge Power LLC");

  // Cancel discards what was typed.
  await page.getByTestId("tool-project-info").click();
  await page.getByTestId("field-facility-name").fill("Something else");
  await page.getByTestId("project-info-dialog-cancel").click();
  expect((await getProject(page)).info.facilityName).toBe("Cedar Ridge Plant");

  // Study settings open in their own dialog.
  await page.getByTestId("tool-study-settings").click();
  await expect(page.getByTestId("study-settings-dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("study-settings-dialog")).toHaveCount(0);
});

test("the results panel shows the evaluation, collapses and changes height", async ({ page }) => {
  const panel = page.getByTestId("results-panel");
  const body = page.getByTestId("results-body");
  await expect(body).toBeVisible();
  await waitForEvaluation(page);
  await expect(page.getByTestId("results-summary")).toContainText("Elements");
  await expect(page.getByTestId("chip-total")).toContainText("0 elements");
  await expect(page.getByTestId("engine-error")).toHaveCount(0);

  // An edit is evaluated again shortly afterwards.
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await waitForEvaluation(page);
  const evaluation = await getEvaluation(page);
  expect(evaluation?.standard).toContain("PRC-025");
  expect(evaluation?.summary.total).toBe(evaluation?.elements.length);

  // Collapse and expand; the diagram gets the space.
  const canvas = page.getByTestId("canvas");
  const open = (await canvas.boundingBox())!.height;
  await page.getByTestId("results-toggle").click();
  await expect(body).toHaveCount(0);
  await expect(page.getByTestId("results-toggle")).toHaveAttribute("aria-expanded", "false");
  expect((await canvas.boundingBox())!.height).toBeGreaterThan(open + 50);
  await page.getByTestId("results-toggle").click();
  await expect(body).toBeVisible();

  // Drag the top edge, or use the arrow keys on it.
  const before = (await panel.boundingBox())!.height;
  const grip = (await page.getByTestId("results-resizer").boundingBox())!;
  await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
  await page.mouse.down();
  await page.mouse.move(grip.x + grip.width / 2, grip.y - 80, { steps: 4 });
  await page.mouse.up();
  const dragged = (await panel.boundingBox())!.height;
  expect(dragged).toBeGreaterThan(before + 60);
  await page.getByTestId("results-resizer").focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  expect((await panel.boundingBox())!.height).toBeLessThan(dragged - 30);

  // The height is remembered.
  const kept = (await panel.boundingBox())!.height;
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await page.reload();
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
  expect((await page.getByTestId("results-panel").boundingBox())!.height).toBeCloseTo(kept, 0);
});

test("file shortcuts: Ctrl+S, Ctrl+Shift+S, Ctrl+O and Ctrl+N", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  const first = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(first.name).toBe("Untitled.prc025.json");
  const second = await saveVia(page, () => page.keyboard.press("Control+Shift+S"));
  expect(second.text).toBe(first.text);

  await page.keyboard.press("Control+n");
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");

  await chooseFile(page, () => page.keyboard.press("Control+o"), { name: "one.prc025.json", text: first.text });
  await expect(page.getByTestId("status-file")).toContainText("one.prc025.json");
  expect(await names(page)).toEqual(["GRID1"]);

  // The same keys do nothing while a dialog is open.
  await page.getByTestId("tool-project-info").click();
  await page.keyboard.press("Control+n");
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("project-info-dialog")).toHaveCount(0);
  expect(await names(page)).toEqual(["GRID1"]);
});

test("the report commands have their place, and say so while this build cannot write a report", async ({ page }) => {
  // Where the commands of the results go: the right end of the panel header. Nothing is offered yet.
  await expect(page.getByTestId("results-actions")).toHaveCount(1);
  await expect(page.getByTestId("results-actions")).toBeHidden();

  const formats = await page.evaluate(() => window.__prc025!.reportFormats());
  test.skip(formats.length > 0, "this build has a report generator; the rest is about a build without one");

  // Asked for anyway, the command explains itself and writes nothing.
  await placeByClick(page, "grid", 300, 80);
  let downloads = 0;
  page.on("download", () => downloads++);
  const written = page.evaluate(() =>
    window.__prc025!.exportReport({ id: "pdf", label: "PDF document", extension: "pdf" }),
  );
  const error = page.getByTestId("error-dialog");
  await expect(error).toBeVisible();
  await expect(error).toContainText("The report could not be written");
  await expect(page.getByTestId("error-dialog-message")).toHaveText("No PDF document was written.");
  await expect(page.getByTestId("error-dialog-detail")).toHaveText("This version cannot write reports yet.");
  await page.getByTestId("error-dialog-ok").click();
  expect(await written).toBe(false);
  expect(downloads).toBe(0);
  // The file commands are free again afterwards.
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(JSON.parse(saved.text).nodes).toHaveLength(1);
});
