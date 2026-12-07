// Working on the diagram from the keyboard, and what the keyboard does (and
// does not do) while the pointer is in the middle of something.
import { expect, test, type Page } from "@playwright/test";
import {
  busPoint,
  clickNode,
  connectToBus,
  drag,
  getProject,
  names,
  nodeByName,
  nodePoint,
  openApp,
  placeByClick,
  portPoint,
  selectedNames,
  wires,
} from "./helpers";

const announcement = (page: Page) => page.getByTestId("canvas-announcement");
const history = (page: Page) => page.evaluate(() => window.__prc025!.history());
const draftCount = (page: Page) =>
  page.evaluate(() => Object.keys(localStorage).filter((key) => key.startsWith("prc025.draft.v1")).length);

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

test("the selection moves from component to component, and wires are reached, without the mouse", async ({ page }) => {
  // (The grid stands near the top of the canvas, where the list of keys will be shown.)
  await placeByClick(page, "grid", 300, 50);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await placeByClick(page, "syncGenerator", 250, 330);
  await placeByClick(page, "load", 450, 330);
  await page.keyboard.press("Escape");
  expect(await selectedNames(page)).toEqual([]);

  // From here on only the keyboard is used. The diagram is one tab stop; a
  // frame shows that it has the focus, and the keys that work on it are listed.
  const keys = page.getByTestId("canvas-keys");
  await expect(keys).toHaveCount(0);
  await page.getByTestId("results-resizer").focus();
  await page.keyboard.press("Shift+Tab");
  await expect(page.getByTestId("canvas")).toBeFocused();
  await expect(page.getByTestId("canvas")).toHaveClass(/has-keyboard-focus/);
  await expect(keys).toBeVisible();
  await expect(keys).toContainText("Alt+Arrow select next");
  await expect(keys).toContainText("Alt+Shift+Arrow add to selection");
  await expect(keys).toContainText("C connect two selected");
  await page.keyboard.press("Home");
  expect(await selectedNames(page)).toEqual(["GRID1"]);
  await expect(announcement(page)).toHaveText("Grid GRID1 selected, 1 wire attached.");
  // The component the keyboard is on is in view: not under the list of keys either.
  const listed = (await keys.boundingBox())!;
  const onGrid = (await page.getByTestId(`node-${(await nodeByName(page, "GRID1")).id}`).boundingBox())!;
  expect(onGrid.y).toBeGreaterThanOrEqual(listed.y + listed.height);

  await page.keyboard.press("Alt+ArrowDown");
  expect(await selectedNames(page)).toEqual(["BUS1"]);
  await page.keyboard.press("Alt+ArrowDown");
  expect(await selectedNames(page)).toEqual(["G1"]);
  await expect(announcement(page)).toHaveText("Synchronous generator G1 selected, not connected.");
  await page.keyboard.press("Alt+ArrowRight");
  expect(await selectedNames(page)).toEqual(["LD1"]);
  // Nothing further that way: the selection stays and this is said.
  await page.keyboard.press("Alt+ArrowRight");
  expect(await selectedNames(page)).toEqual(["LD1"]);
  await expect(announcement(page)).toHaveText("Nothing to the right of LD1.");

  // The usual keys now act on the component the keyboard is on.
  await page.keyboard.press("r");
  expect((await nodeByName(page, "LD1")).rotation).toBe(90);
  await page.keyboard.press("Shift+R");
  expect((await nodeByName(page, "LD1")).rotation).toBe(0);
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("component-dialog")).toBeVisible();
  await expect(page.getByTestId("field-name")).toHaveValue("LD1");
  await expect(keys).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("component-dialog")).toHaveCount(0);
  // Back on the diagram, still by keyboard.
  await expect(page.getByTestId("canvas")).toBeFocused();
  await expect(keys).toBeVisible();

  // Shift+Alt+arrow adds to the selection; C connects the two selected components.
  await page.keyboard.press("Alt+ArrowLeft");
  expect(await selectedNames(page)).toEqual(["G1"]);
  await page.keyboard.press("Alt+Shift+ArrowUp");
  expect(await selectedNames(page)).toEqual(["BUS1", "G1"]);
  await expect(announcement(page)).toHaveText("Bus BUS1 added to the selection, 1 wire attached. 2 components selected.");
  await page.keyboard.press("c");
  expect(await wires(page)).toEqual(["G1.t-BUS1.*", "GRID1.t-BUS1.*"]);
  await expect(page.getByTestId("notice")).toHaveText("Connected G1 to BUS1.");
  await expect(announcement(page)).toHaveText("Connected G1 to BUS1.");
  // One undo step.
  await page.keyboard.press("Control+z");
  expect(await wires(page)).toEqual(["GRID1.t-BUS1.*"]);
  await page.keyboard.press("Control+y");
  expect(await wires(page)).toEqual(["G1.t-BUS1.*", "GRID1.t-BUS1.*"]);

  // C needs exactly two components.
  await page.keyboard.press("End");
  expect(await selectedNames(page)).toEqual(["LD1"]);
  await page.keyboard.press("c");
  await expect(page.getByTestId("notice")).toHaveText("Select exactly two components to connect them.");

  // W steps through the wires of the component the keyboard is on.
  await page.keyboard.press("Alt+ArrowLeft");
  await page.keyboard.press("Alt+ArrowUp");
  expect(await selectedNames(page)).toEqual(["BUS1"]);
  await page.keyboard.press("w");
  expect(await selectedNames(page)).toEqual([]);
  await expect(page.locator('[data-testid^="wire-"][data-selected="true"]')).toHaveCount(1);
  await expect(announcement(page)).toHaveText("Wire 1 of 2 of BUS1, to GRID1, selected. Delete removes it.");
  await page.keyboard.press("w");
  await expect(announcement(page)).toHaveText("Wire 2 of 2 of BUS1, to G1, selected. Delete removes it.");
  await page.keyboard.press("w");
  expect(await selectedNames(page)).toEqual(["BUS1"]);
  await page.keyboard.press("Shift+W");
  await expect(announcement(page)).toHaveText("Wire 2 of 2 of BUS1, to G1, selected. Delete removes it.");
  await page.keyboard.press("Delete");
  expect(await wires(page)).toEqual(["GRID1.t-BUS1.*"]);
  expect(await names(page)).toEqual(["BUS1", "G1", "GRID1", "LD1"]);

  // With the mouse the frame and the key list are not needed, and go.
  await clickNode(page, "LD1");
  await expect(page.getByTestId("canvas")).toBeFocused();
  await expect(page.getByTestId("canvas")).not.toHaveClass(/has-keyboard-focus/);
  await expect(keys).toHaveCount(0);
});

test("keys pressed in the middle of a drag leave the drag alone, and the drag stays one undo step", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  await placeByClick(page, "load", 500, 200);
  const before = await getProject(page);
  expect(await history(page)).toEqual({ undo: 2, redo: 0, gestureOpen: false });

  // Delete, Cut, Undo and Escape while the button is down: nothing happens to the document.
  const from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x + 100, y: from.y + 60 }, async () => {
    expect((await history(page)).gestureOpen).toBe(true);
    await page.keyboard.press("Delete");
    await page.keyboard.press("Backspace");
    await page.keyboard.press("Control+x");
    await page.keyboard.press("Control+z");
    await page.keyboard.press("Escape");
    await page.keyboard.press("r");
    expect(await names(page)).toEqual(["G1", "LD1"]);
  });
  expect(await history(page)).toEqual({ undo: 3, redo: 0, gestureOpen: false });
  const start = before.nodes.find((node) => node.name === "LD1")!;
  const moved = await nodeByName(page, "LD1");
  expect([moved.x, moved.y, moved.rotation]).toEqual([start.x + 100, start.y + 60, 0]);

  // The work is kept for recovery (it is not, while a drag is on record as still going on).
  await expect.poll(() => draftCount(page)).toBe(1);

  // Undo takes back the move, and only the move.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
  await page.keyboard.press("Control+y");

  // The same while the length of a bus is being dragged.
  const bus = await placeByClick(page, "bus", 300, 400);
  const length = bus.size ?? 0;
  const grip = (await page.getByTestId(`bus-grip-${bus.id}-end`).boundingBox())!;
  const hold = { x: grip.x + grip.width / 2, y: grip.y + grip.height / 2 };
  await drag(page, hold, { x: hold.x + 80, y: hold.y }, async () => {
    await page.keyboard.press("Delete");
    await page.keyboard.press("Control+x");
    expect(await names(page)).toEqual(["BUS1", "G1", "LD1"]);
  });
  expect((await nodeByName(page, "BUS1")).size).toBe(length + 80);
  expect(await history(page)).toEqual({ undo: 5, redo: 0, gestureOpen: false });

  // Every later step is its own undo step again.
  await placeByClick(page, "grid", 600, 400);
  await placeByClick(page, "relay", 700, 400);
  await page.keyboard.press("Control+z");
  expect(await names(page)).toEqual(["BUS1", "G1", "GRID1", "LD1"]);
  await page.keyboard.press("Control+z");
  expect(await names(page)).toEqual(["BUS1", "G1", "LD1"]);
  await page.keyboard.press("Control+z");
  expect((await nodeByName(page, "BUS1")).size).toBe(length);
});

test("keys pressed while a wire is being drawn leave the diagram alone", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  await placeByClick(page, "bus", 400, 80);
  await clickNode(page, "G1");
  expect(await selectedNames(page)).toEqual(["G1"]);
  const before = await getProject(page);
  const canvas = page.getByTestId("canvas");
  const line = page.getByTestId("connection-line");

  // Delete, Cut, Undo and R with the button down on a wire from the selected
  // component: the component stays, and the wire is made on release.
  await drag(page, await portPoint(page, "G1", "t"), await busPoint(page, "BUS1", 100), async () => {
    await expect(canvas).toHaveClass(/is-connecting/);
    for (const key of ["Delete", "Backspace", "Control+x", "Control+z", "r"]) await page.keyboard.press(key);
    expect(await getProject(page)).toEqual(before);
    await expect(line).toBeVisible();
  });
  expect(await wires(page)).toEqual(["G1.t-BUS1.*"]);
  await expect(page.getByTestId("notice")).toHaveCount(0);
  expect(await history(page)).toEqual({ undo: 3, redo: 0, gestureOpen: false });

  // The window loses the pointer while a wire is being drawn: the wire is
  // dropped, nothing is connected on release, and the keyboard works again.
  await placeByClick(page, "load", 500, 200);
  await drag(page, await portPoint(page, "LD1", "t"), await busPoint(page, "BUS1", 160), async () => {
    await expect(canvas).toHaveClass(/is-connecting/);
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await expect(canvas).not.toHaveClass(/is-connecting/);
    await expect(line).toHaveCount(0);
  });
  expect(await wires(page)).toEqual(["G1.t-BUS1.*"]);
  await expect(page.getByTestId("notice")).toHaveCount(0);
  expect(await selectedNames(page)).toEqual(["LD1"]);
  await page.keyboard.press("Delete");
  expect(await names(page)).toEqual(["BUS1", "G1"]);

  // The next wire is drawn as usual.
  await page.keyboard.press("Control+z");
  await connectToBus(page, ["LD1", "t"], "BUS1", 160);
  expect(await wires(page)).toEqual(["G1.t-BUS1.*", "LD1.t-BUS1.*"]);
});

test("a drag whose end is never reported is closed when the window loses the pointer", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  await placeByClick(page, "load", 500, 200);
  const placed = await getProject(page);

  const from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x + 100, y: from.y + 60 }, async () => {
    expect((await history(page)).gestureOpen).toBe(true);
    // The window loses the pointer (another window comes to the front).
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await expect.poll(async () => (await history(page)).gestureOpen).toBe(false);
  });
  expect((await history(page)).gestureOpen).toBe(false);

  // The move was kept, as one step; what follows is undone step by step.
  const moved = await nodeByName(page, "LD1");
  const start = placed.nodes.find((node) => node.name === "LD1")!;
  expect([moved.x, moved.y]).toEqual([start.x + 100, start.y + 60]);
  await placeByClick(page, "grid", 600, 400);
  await page.keyboard.press("Control+z");
  expect(await names(page)).toEqual(["G1", "LD1"]);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(placed);
  await expect.poll(() => draftCount(page)).toBe(1);
});

test("the application's own shortcuts never reach the browser while a dialog is open", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  const before = await getProject(page);
  let downloads = 0;
  let choosers = 0;
  page.on("download", () => downloads++);
  page.on("filechooser", () => choosers++);

  // What became of every Ctrl combination, once all listeners have had their turn.
  await page.evaluate(() => {
    const seen: Array<{ key: string; prevented: boolean }> = [];
    (window as unknown as { __keys: typeof seen }).__keys = seen;
    window.addEventListener(
      "keydown",
      (event) => {
        if (!event.ctrlKey || event.key === "Control") return;
        window.setTimeout(() => seen.push({ key: event.key.toLowerCase(), prevented: event.defaultPrevented }), 0);
      },
      true,
    );
  });
  const pressed = () =>
    page.evaluate(() => (window as unknown as { __keys: Array<{ key: string; prevented: boolean }> }).__keys.splice(0));
  const all = ["s", "o", "n", "d"].map((key) => ({ key, prevented: true }));
  const pressAll = async () => {
    for (const key of ["s", "o", "n", "d"]) await page.keyboard.press(`Control+${key}`);
    await expect.poll(async () => (await page.evaluate(() => (window as unknown as { __keys: unknown[] }).__keys.length))).toBe(4);
    return pressed();
  };

  // In a text field of a dialog.
  const point = await nodePoint(page, "G1");
  await page.mouse.dblclick(point.x, point.y);
  await expect(page.getByTestId("field-name")).toBeFocused();
  expect(await pressAll()).toEqual(all);
  // On a button of the dialog.
  await page.getByTestId("component-dialog-cancel").focus();
  expect(await pressAll()).toEqual(all);
  // In a question box.
  await page.keyboard.press("Escape");
  await page.getByTestId("tool-new").click();
  await expect(page.getByTestId("unsaved-dialog")).toBeVisible();
  expect(await pressAll()).toEqual(all);
  await page.keyboard.press("Escape");

  // Nothing was saved, opened, replaced or duplicated.
  expect(downloads).toBe(0);
  expect(choosers).toBe(0);
  expect(await getProject(page)).toEqual(before);

  // Outside dialogs the same keys are the application's, and equally kept from the browser.
  await page.getByTestId("canvas").focus();
  await page.keyboard.press("Control+d");
  await expect.poll(async () => (await pressed())[0]).toEqual({ key: "d", prevented: true });
  expect(await names(page)).toEqual(["G1", "G2"]);
});
