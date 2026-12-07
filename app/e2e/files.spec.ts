// Project files: save, open, the unsaved-changes guard, bad files, and the
// crash-recovery draft.
import { expect, test } from "@playwright/test";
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
  expect(JSON.parse(saved.text)).toEqual(built);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  await expect(page).toHaveTitle(`Untitled.prc025.json – ${APP}`);
  await expect(page.getByTestId("notice")).toContainText("Saved Untitled.prc025.json");

  // The engine reads the file back without changing anything.
  const engine = await nodeEngine();
  expect(engine.normalizeProject(saved.text)).toEqual(built);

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
  expect(await getProject(page)).toEqual(built);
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
  await expect(page.getByTestId("error-dialog-message")).toContainText("notes.json");
  await expect(page.getByTestId("error-dialog-detail")).toContainText("the project file could not be read");
  await page.getByTestId("error-dialog-ok").click();
  await expect(error).toHaveCount(0);
  expect(await getProject(page)).toEqual(before);
  await expect(page.getByTestId("status-file")).toContainText("Untitled.prc025.json");
  await expect(page.getByTestId("status-modified")).toHaveCount(1);

  // Valid JSON that is not a project.
  await open("other.json", JSON.stringify({ nodes: 5 }));
  await expect(page.getByTestId("error-dialog-detail")).toContainText("the project file could not be read");
  await page.keyboard.press("Escape");
  await expect(error).toHaveCount(0);

  // A file from a newer version of the tool.
  await open("future.prc025.json", JSON.stringify({ ...before, schemaVersion: 99 }));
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

  // Save, then go on.
  const saved = await saveVia(page, () => page.getByTestId("unsaved-dialog-save").click());
  expect(JSON.parse(saved.text).nodes).toHaveLength(1);
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await expect(page.getByTestId("status-modified")).toHaveCount(0);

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
  await expect.poll(() => page.evaluate(() => localStorage.getItem("prc025.draft.v1") !== null)).toBe(true);
  await expect
    .poll(() => page.evaluate(() => (localStorage.getItem("prc025.draft.v1") ?? "").includes("BUS1")))
    .toBe(true);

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
  await expect.poll(() => page.evaluate(() => localStorage.getItem("prc025.draft.v1") !== null)).toBe(true);
  await saveVia(page, () => page.keyboard.press("Control+s"));
  await expect.poll(() => page.evaluate(() => localStorage.getItem("prc025.draft.v1"))).toBeNull();
});
