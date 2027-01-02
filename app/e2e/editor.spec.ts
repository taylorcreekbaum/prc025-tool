import { expect, test } from "@playwright/test";
import {
  busPoint,
  clickNode,
  connectPorts,
  connectToBus,
  drag,
  getProject,
  names,
  nodeByName,
  nodePoint,
  openApp,
  placeByClick,
  placeByDrag,
  portPoint,
  selectedNames,
  toScreen,
  wirePoint,
  wirePoints,
  wires,
} from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

test("places components by click, by drag and with the keyboard", async ({ page }) => {
  await expect(page.getByTestId("canvas-empty")).toBeVisible();

  const grid = await placeByClick(page, "grid", 300, 100);
  expect(grid.name).toBe("GRID1");
  expect([grid.x, grid.y]).toEqual([280, 80]);
  await expect(page.getByTestId("canvas-empty")).toHaveCount(0);

  // An off-grid click still lands on the 10 px grid.
  const generator = await placeByClick(page, "syncGenerator", 503, 297);
  expect(generator.name).toBe("G1");
  expect([generator.x, generator.y]).toEqual([480, 280]);

  const breaker = await placeByDrag(page, "breaker", 900, 150);
  expect(breaker.name).toBe("52-1");
  expect([breaker.x, breaker.y]).toEqual([890, 130]);

  // Keyboard: Enter on a palette item places it in the middle of the canvas.
  await page.getByTestId("palette-bus").focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => names(page)).toEqual(["52-1", "BUS1", "G1", "GRID1"]);
  await page.keyboard.press("Enter");
  await expect.poll(() => names(page)).toEqual(["52-1", "BUS1", "BUS2", "G1", "GRID1"]);
  const bus1 = await nodeByName(page, "BUS1");
  const bus2 = await nodeByName(page, "BUS2");
  expect([bus2.x, bus2.y]).not.toEqual([bus1.x, bus1.y]);
  expect(bus1.size).toBe(200);

  // Test hooks on the node element.
  const element = page.getByTestId(`node-${grid.id}`);
  await expect(element).toHaveAttribute("data-kind", "grid");
  await expect(element).toHaveAttribute("data-name", "GRID1");
  await expect(page.getByTestId("status-counts")).toHaveText("5 components, 0 wires");
});

test("Escape cancels click-to-place", async ({ page }) => {
  await page.getByTestId("palette-load").click();
  await expect(page.getByTestId("palette-load")).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByTestId("placement-layer")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("palette-load")).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByTestId("placement-layer")).toHaveCount(0);
  const point = await toScreen(page, 300, 200);
  await page.mouse.click(point.x, point.y);
  expect((await getProject(page)).nodes).toHaveLength(0);
});

test("connects components and refuses invalid connections", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "ct", 300, 300);
  await placeByClick(page, "relay", 140, 300);
  await placeByClick(page, "vt", 460, 300);
  expect(await wires(page)).toEqual([]);

  // Power to a bus: each new bus connection takes the next free port name.
  await connectToBus(page, ["GRID1", "t"], "BUS1", 60);
  await connectToBus(page, ["CT1", "a"], "BUS1", 140);
  let project = await getProject(page);
  expect(project.edges.map((edge) => [edge.kind, edge.to.port])).toEqual([
    ["power", "p0"],
    ["power", "p1"],
  ]);
  expect(await wires(page)).toEqual(["CT1.a-BUS1.*", "GRID1.t-BUS1.*"]);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(2);

  // A signal port does not connect to a bus: refused while dragging and on release.
  await drag(page, await portPoint(page, "CT1", "s"), await busPoint(page, "BUS1", 20), async () => {
    await expect(page.getByTestId("connection-line")).toHaveClass(/connection-invalid/);
  });
  await expect(page.getByTestId("notice")).toHaveAttribute("data-tone", "error");
  await expect(page.getByTestId("notice")).toContainText("power terminal cannot be wired");
  expect(await wires(page)).toHaveLength(2);

  // Power terminal to a relay input: refused.
  await connectPorts(page, ["GRID1", "t"], ["R1", "i"]);
  expect(await wires(page)).toHaveLength(2);

  // CT secondary to the voltage input: refused with the reason.
  await connectPorts(page, ["CT1", "s"], ["R1", "v"]);
  await expect(page.getByTestId("notice")).toContainText("A CT secondary connects to a current input of the relay");
  expect(await wires(page)).toHaveLength(2);

  // A component cannot be connected to itself.
  await connectPorts(page, ["CT1", "a"], ["CT1", "b"]);
  expect(await wires(page)).toHaveLength(2);

  // Valid signal wires, drawn from either end, are stored from the transformer to the relay.
  await drag(page, await portPoint(page, "R1", "i"), await portPoint(page, "CT1", "s"), async () => {
    await expect(page.getByTestId("connection-line")).toHaveClass(/connection-valid/);
  });
  await connectPorts(page, ["VT1", "s"], ["R1", "v"]);
  project = await getProject(page);
  const signal = project.edges.filter((edge) => edge.kind === "signal");
  expect(signal).toHaveLength(2);
  expect(await wires(page)).toEqual(["CT1.a-BUS1.*", "CT1.s-R1.i", "GRID1.t-BUS1.*", "VT1.s-R1.v"]);
  await expect(page.locator('[data-testid^="wire-"][data-kind="signal"]')).toHaveCount(2);

  // No second wire between the same two ports.
  await connectPorts(page, ["CT1", "s"], ["R1", "i"]);
  await expect(page.getByTestId("notice")).toContainText("already connected");
  expect(await wires(page)).toHaveLength(4);

  // Several wires may share one port. The refusal is not left standing over
  // the wire that was drawn next: it goes with the next change, long before
  // its eight seconds are up.
  await connectToBus(page, ["VT1", "p"], "BUS1", 180);
  await expect(page.getByTestId("notice")).toHaveCount(0, { timeout: 2000 });
  await placeByClick(page, "load", 460, 420);
  await connectPorts(page, ["LD1", "t"], ["VT1", "p"]);
  expect(await wires(page)).toContain("LD1.t-VT1.p");
  expect(await wires(page)).toContain("VT1.p-BUS1.*");
});

test("rotates with the R key, the toolbar and the context menu", async ({ page }) => {
  const generator = await placeByClick(page, "syncGenerator", 300, 200);
  const element = page.getByTestId(`node-${generator.id}`);
  await expect(element).toHaveAttribute("data-rotation", "0");

  await page.keyboard.press("r");
  await expect(element).toHaveAttribute("data-rotation", "90");

  // The terminal turned with the symbol: it is now on the right-hand side.
  const box = await element.boundingBox();
  const port = await portPoint(page, "G1", "t");
  expect(port.x).toBeCloseTo(box!.x + box!.width, 0);
  expect(port.y).toBeCloseTo(box!.y + box!.height / 2, 0);

  await page.getByTestId("tool-rotate").click();
  await expect(element).toHaveAttribute("data-rotation", "180");

  const point = await nodePoint(page, "G1");
  await page.mouse.click(point.x, point.y, { button: "right" });
  await expect(page.getByTestId("context-menu")).toBeVisible();
  await page.getByTestId("menu-rotate").click();
  await expect(element).toHaveAttribute("data-rotation", "270");
  expect((await nodeByName(page, "G1")).rotation).toBe(270);

  await page.keyboard.press("Shift+R");
  await expect(element).toHaveAttribute("data-rotation", "180");

  // The name tag stays upright whichever way the symbol faces.
  const tag = element.locator(".cnode-name");
  await expect(tag).toHaveText("G1");
  expect(await tag.evaluate((label) => getComputedStyle(label).transform)).toBe("none");
});

test("several selected components turn together as a group", async ({ page }) => {
  await placeByClick(page, "bus", 500, 200);
  await placeByClick(page, "breaker", 500, 260);
  await placeByClick(page, "load", 500, 340);
  await connectToBus(page, ["52-1", "a"], "BUS1", 100);
  await connectPorts(page, ["52-1", "b"], ["LD1", "t"]);
  const before = await getProject(page);
  const straight = async () => {
    for (const edge of (await getProject(page)).edges) {
      const points = await wirePoints(page, edge.id);
      expect(points).toHaveLength(2);
      expect(points[0]![0] === points[1]![0] || points[0]![1] === points[1]![1]).toBe(true);
    }
  };
  await straight();

  await page.keyboard.press("Control+a");
  await page.keyboard.press("r");
  const turned = await getProject(page);
  expect(turned.nodes.map((node) => node.rotation)).toEqual([90, 90, 90]);
  // The feeder that hung below the bus now lies to its left, still in one straight line.
  expect((await nodeByName(page, "LD1")).x).toBeLessThan((await nodeByName(page, "BUS1")).x);
  await straight();
  // One undo step; and three more turns come back to the start exactly.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
  await page.keyboard.press("Control+y");
  for (let turn = 0; turn < 3; turn++) await page.getByTestId("tool-rotate").click();
  expect((await getProject(page)).nodes).toEqual(before.nodes);
  await straight();
});

test("opens the property dialog by double-click and renames", async ({ page }) => {
  const generator = await placeByClick(page, "syncGenerator", 300, 200);
  await placeByClick(page, "syncGenerator", 500, 200);
  const point = await nodePoint(page, "G1");
  await page.mouse.dblclick(point.x, point.y);

  const dialog = page.getByTestId("component-dialog");
  await expect(dialog).toBeVisible();
  const name = dialog.getByTestId("field-name");
  await expect(name).toBeFocused();
  await expect(name).toHaveValue("G1");

  // A name used by another component is refused.
  await name.fill("G2");
  await expect(dialog.getByTestId("component-dialog-ok")).toBeDisabled();
  await expect(dialog).toContainText("Another component already has this name.");

  // Typing in the dialog does not trigger editor shortcuts.
  await name.fill("GEN-AB");
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  expect((await getProject(page)).nodes).toHaveLength(2);
  await name.fill("GEN-A");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId(`node-${generator.id}`)).toHaveAttribute("data-name", "GEN-A");

  // One undo step for the dialog.
  await page.keyboard.press("Control+z");
  expect((await nodeByName(page, "G1")).id).toBe(generator.id);
  await page.keyboard.press("Control+y");
  expect((await nodeByName(page, "GEN-A")).id).toBe(generator.id);

  // Enter on the selected component opens the dialog; Escape discards the edit.
  await clickNode(page, "GEN-A");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeVisible();
  await dialog.getByTestId("field-name").fill("CHANGED");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await names(page)).toEqual(["G2", "GEN-A"]);

  // Apply commits and keeps the dialog open; the read-only data tab shows the component.
  await page.keyboard.press("Enter");
  await dialog.getByTestId("field-notes").fill("Unit 1");
  await dialog.getByTestId("component-dialog-apply").click();
  await expect(dialog).toBeVisible();
  expect((await nodeByName(page, "GEN-A")).notes).toBe("Unit 1");
  await dialog.getByTestId("component-dialog-tab-data").click();
  await expect(dialog.getByTestId("component-json")).toContainText('"type": "syncGenerator"');
  await dialog.getByTestId("component-dialog-cancel").click();
  await expect(dialog).toHaveCount(0);
  expect((await nodeByName(page, "GEN-A")).notes).toBe("Unit 1");
});

test("undo and redo restore every step exactly", async ({ page }) => {
  await expect(page.getByTestId("tool-undo")).toBeDisabled();
  const snapshots = [await getProject(page)];
  const record = async () => snapshots.push(await getProject(page));

  await placeByClick(page, "grid", 300, 80);
  await record();
  await placeByClick(page, "bus", 300, 200);
  await record();
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await record();

  // A drag is one step, recorded when the button is released.
  const from = await nodePoint(page, "GRID1");
  await drag(page, from, { x: from.x + 60, y: from.y - 30 });
  expect((await nodeByName(page, "GRID1")).x).toBe(340);
  await record();

  await page.keyboard.press("r");
  await record();
  await page.keyboard.press("ArrowDown");
  await record();
  await clickNode(page, "BUS1");
  await page.keyboard.press("Delete");
  await record();
  expect(await names(page)).toEqual(["GRID1"]);

  for (let index = snapshots.length - 2; index >= 0; index--) {
    await page.keyboard.press("Control+z");
    expect(await getProject(page)).toEqual(snapshots[index]);
  }
  await expect(page.getByTestId("tool-undo")).toBeDisabled();
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(snapshots[0]);

  for (let index = 1; index < snapshots.length; index++) {
    // Ctrl+Y, Ctrl+Shift+Z and the toolbar button all redo.
    if (index % 3 === 0) await page.keyboard.press("Control+y");
    else if (index % 3 === 1) await page.keyboard.press("Control+Shift+Z");
    else await page.getByTestId("tool-redo").click();
    expect(await getProject(page)).toEqual(snapshots[index]);
  }
  await expect(page.getByTestId("tool-redo")).toBeDisabled();
});

test("selects by click, modifier-click and rubber band; arrow keys nudge; a group drag is one step", async ({
  page,
}) => {
  await placeByClick(page, "grid", 300, 100);
  await placeByClick(page, "syncGenerator", 420, 100);
  await placeByClick(page, "load", 540, 100);
  expect(await selectedNames(page)).toEqual(["LD1"]);

  await clickNode(page, "GRID1");
  expect(await selectedNames(page)).toEqual(["GRID1"]);
  await clickNode(page, "G1", ["Shift"]);
  expect(await selectedNames(page)).toEqual(["G1", "GRID1"]);
  await clickNode(page, "LD1", ["Control"]);
  expect(await selectedNames(page)).toEqual(["G1", "GRID1", "LD1"]);
  await clickNode(page, "G1", ["Control"]);
  expect(await selectedNames(page)).toEqual(["GRID1", "LD1"]);

  // Click on the empty canvas clears; Ctrl+A selects all; Escape clears.
  const empty = await toScreen(page, 700, 400);
  await page.mouse.click(empty.x, empty.y);
  expect(await selectedNames(page)).toEqual([]);
  await page.keyboard.press("Control+a");
  expect(await selectedNames(page)).toEqual(["G1", "GRID1", "LD1"]);
  await page.keyboard.press("Escape");
  expect(await selectedNames(page)).toEqual([]);

  // Rubber band around the first two.
  await drag(page, await toScreen(page, 240, 40), await toScreen(page, 470, 170));
  expect(await selectedNames(page)).toEqual(["G1", "GRID1"]);

  // Arrow keys move the selection by one grid step.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  expect((await nodeByName(page, "GRID1")).x).toBe(290);
  expect((await nodeByName(page, "G1")).y).toBe(90);
  expect((await nodeByName(page, "LD1")).x).toBe(530);

  // Dragging one of the selected components moves the group: one undo step.
  const before = await getProject(page);
  const from = await nodePoint(page, "G1");
  await drag(page, from, { x: from.x + 40, y: from.y + 100 });
  const after = await getProject(page);
  const shift = (name: string) => {
    const was = before.nodes.find((node) => node.name === name)!;
    const now = after.nodes.find((node) => node.name === name)!;
    return [now.x - was.x, now.y - was.y];
  };
  expect(shift("G1")).toEqual([40, 100]);
  expect(shift("GRID1")).toEqual([40, 100]);
  expect(shift("LD1")).toEqual([0, 0]);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
});

test("deletes the selection together with the attached wires", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "load", 300, 320);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  await connectToBus(page, ["LD1", "t"], "BUS1", 100);
  expect(await wires(page)).toHaveLength(2);

  // A wire can be selected and deleted on its own.
  const project = await getProject(page);
  const loadWire = project.edges[1]!;
  const onWire = await wirePoint(page, loadWire.id);
  await page.mouse.click(onWire.x, onWire.y);
  await expect(page.getByTestId(`wire-${loadWire.id}`)).toHaveAttribute("data-selected", "true");
  await page.keyboard.press("Backspace");
  expect(await wires(page)).toEqual(["GRID1.t-BUS1.*"]);
  expect(await names(page)).toEqual(["BUS1", "GRID1", "LD1"]);

  // Deleting a component removes its wires. Toolbar button this time.
  await clickNode(page, "BUS1");
  await page.getByTestId("tool-delete").click();
  expect(await names(page)).toEqual(["GRID1", "LD1"]);
  expect(await wires(page)).toEqual([]);

  // Context menu.
  const point = await nodePoint(page, "LD1");
  await page.mouse.click(point.x, point.y, { button: "right" });
  await page.getByTestId("menu-delete").click();
  expect(await names(page)).toEqual(["GRID1"]);
});

test("copy, cut, paste and duplicate keep internal wires and give new names", async ({ page }) => {
  await placeByClick(page, "ct", 300, 200);
  await placeByClick(page, "relay", 140, 200);
  await placeByClick(page, "bus", 300, 100);
  await connectPorts(page, ["CT1", "s"], ["R1", "i"]);
  await connectToBus(page, ["CT1", "a"], "BUS1", 100);

  await clickNode(page, "CT1");
  await clickNode(page, "R1", ["Shift"]);
  await page.keyboard.press("Control+c");
  await page.keyboard.press("Control+v");
  expect(await names(page)).toEqual(["BUS1", "CT1", "CT2", "R1", "R2"]);
  // The wire between the copies came along; the wire to the bus (not copied) did not.
  expect(await wires(page)).toEqual(["CT1.a-BUS1.*", "CT1.s-R1.i", "CT2.s-R2.i"]);
  // The copies are selected and offset from the originals.
  expect(await selectedNames(page)).toEqual(["CT2", "R2"]);
  const original = await nodeByName(page, "CT1");
  const copy = await nodeByName(page, "CT2");
  expect(copy.id).not.toBe(original.id);
  expect([copy.x - original.x, copy.y - original.y]).toEqual([20, 20]);

  // One undo step for the paste.
  await page.keyboard.press("Control+z");
  expect(await names(page)).toEqual(["BUS1", "CT1", "R1"]);
  await page.keyboard.press("Control+y");

  // Duplicate the pasted pair.
  await clickNode(page, "CT2");
  await clickNode(page, "R2", ["Shift"]);
  await page.keyboard.press("Control+d");
  expect(await names(page)).toEqual(["BUS1", "CT1", "CT2", "CT3", "R1", "R2", "R3"]);
  expect(await wires(page)).toContain("CT3.s-R3.i");

  // Cut removes; paste brings the pair back with the next free names.
  await page.keyboard.press("Control+x");
  expect(await names(page)).toEqual(["BUS1", "CT1", "CT2", "R1", "R2"]);
  await page.keyboard.press("Control+v");
  expect(await names(page)).toEqual(["BUS1", "CT1", "CT2", "CT3", "R1", "R2", "R3"]);
  expect(await wires(page)).toEqual(["CT1.a-BUS1.*", "CT1.s-R1.i", "CT2.s-R2.i", "CT3.s-R3.i"]);

  // Paste from the canvas context menu lands at the pointer.
  const target = await toScreen(page, 600, 400);
  await page.mouse.click(target.x, target.y, { button: "right" });
  await page.getByTestId("menu-paste").click();
  expect(await names(page)).toContain("CT4");
  const pasted = await nodeByName(page, "R4");
  expect([pasted.x, pasted.y]).toEqual([600, 400]);

  // Every id in the document is unique.
  const project = await getProject(page);
  const ids = [...project.nodes.map((node) => node.id), ...project.edges.map((edge) => edge.id)];
  expect(new Set(ids).size).toBe(ids.length);
});

test("cut and paste keeps a name that is still free; a copy gets the next free name", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  const point = await nodePoint(page, "G1");
  await page.mouse.dblclick(point.x, point.y);
  await page.getByTestId("field-name").fill("GEN-A");
  await page.getByTestId("component-dialog-ok").click();
  expect(await names(page)).toEqual(["GEN-A"]);

  // Cut and paste is a move: the tag stays.
  await clickNode(page, "GEN-A");
  await page.keyboard.press("Control+x");
  expect(await names(page)).toEqual([]);
  await page.keyboard.press("Control+v");
  expect(await names(page)).toEqual(["GEN-A"]);
  // Pasted once more, the name is taken: the copy gets a number of its own.
  await page.keyboard.press("Control+v");
  expect(await names(page)).toEqual(["G1", "GEN-A"]);
  // Copy and paste likewise.
  await clickNode(page, "GEN-A");
  await page.keyboard.press("Control+c");
  await page.keyboard.press("Control+v");
  expect(await names(page)).toEqual(["G1", "G2", "GEN-A"]);
});

test("dropping a series component on a wire inserts it", async ({ page }) => {
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 300, 300);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const before = await getProject(page);
  expect(before.edges).toHaveLength(1);

  const breaker = await placeByDrag(page, "breaker", 302, 190);
  expect(await wires(page)).toEqual(["52-1.b-BUS1.*", "GRID1.t-52-1.a"]);
  // Centred on the wire, in line with it.
  expect(breaker.x).toBe(290);
  expect(breaker.rotation).toBe(0);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(2);

  // One undo step restores the single wire.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
  await page.keyboard.press("Control+y");
  expect(await wires(page)).toEqual(["52-1.b-BUS1.*", "GRID1.t-52-1.a"]);

  // Click-to-place inserts too (a CT into the lower half).
  const ct = await placeByClick(page, "ct", 300, 260);
  expect(ct.x).toBe(280);
  expect(await wires(page)).toEqual(["52-1.b-CT1.a", "CT1.b-BUS1.*", "GRID1.t-52-1.a"]);

  // A component that is not a two-terminal series device is simply placed.
  await placeByClick(page, "relay", 300, 110);
  expect(await wires(page)).toHaveLength(3);
});

test("a free power port dropped on a bus or on another free port is connected", async ({ page }) => {
  await placeByClick(page, "bus", 300, 200);

  // Placed with its terminal on the bar: connected, in the same undo step.
  const empty = await getProject(page);
  await placeByClick(page, "syncGenerator", 300, 220);
  expect(await wires(page)).toEqual(["G1.t-BUS1.*"]);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(empty);
  await page.keyboard.press("Control+y");

  // Moved onto the bar: connected together with the move.
  await placeByClick(page, "load", 500, 400);
  const placed = await getProject(page);
  const from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x - 150, y: from.y - 180 });
  const load = await nodeByName(page, "LD1");
  expect([load.x, load.y]).toEqual([340, 200]);
  expect(await wires(page)).toEqual(["G1.t-BUS1.*", "LD1.t-BUS1.*"]);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(placed);

  // Free port onto free port.
  await placeByClick(page, "breaker", 600, 300);
  await placeByClick(page, "line", 600, 250);
  expect(await wires(page)).toContain("L1.b-52-1.a");
});

test("a bus is resized by dragging either end", async ({ page }) => {
  const bus = await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "load", 380, 320);
  await connectToBus(page, ["LD1", "t"], "BUS1", 180);
  expect([bus.x, bus.size]).toEqual([200, 200]);

  const grip = async (end: "start" | "end") => {
    const box = await page.getByTestId(`bus-grip-${bus.id}-${end}`).boundingBox();
    return { x: box!.x + box!.width / 2, y: box!.y + box!.height / 2 };
  };
  let from = await grip("end");
  await drag(page, from, { x: from.x + 100, y: from.y + 4 });
  let resized = await nodeByName(page, "BUS1");
  expect([resized.x, resized.size]).toEqual([200, 300]);

  from = await grip("start");
  await drag(page, from, { x: from.x - 50, y: from.y });
  resized = await nodeByName(page, "BUS1");
  expect([resized.x, resized.size]).toEqual([150, 350]);

  // One undo step per resize.
  await page.keyboard.press("Control+z");
  resized = await nodeByName(page, "BUS1");
  expect([resized.x, resized.size]).toEqual([200, 300]);

  // Never shorter than the minimum; the wire end stays on the bar.
  from = await grip("end");
  await drag(page, from, { x: from.x - 600, y: from.y });
  resized = await nodeByName(page, "BUS1");
  expect([resized.x, resized.size]).toEqual([200, 40]);
  const edge = (await getProject(page)).edges[0]!;
  const end = await wirePoint(page, edge.id, 1);
  const barEnd = await toScreen(page, 240, 200);
  expect(end.x).toBeLessThanOrEqual(barEnd.x + 0.5);

  // A bus turns to vertical.
  await clickNode(page, "BUS1");
  await page.keyboard.press("r");
  await expect(page.getByTestId(`node-${bus.id}`)).toHaveAttribute("data-rotation", "90");
  const box = await page.getByTestId(`node-${bus.id}`).boundingBox();
  expect(box!.height).toBeGreaterThan(box!.width);
});

test("a wire meets a bus at the point nearest its other end and follows the component", async ({ page }) => {
  const bus = await placeByClick(page, "bus", 400, 200);
  expect([bus.x, bus.y, bus.size]).toEqual([300, 190, 200]);
  await placeByClick(page, "load", 360, 300);
  // Dropped near the left end of the bar, yet the wire runs straight up from the load.
  await connectToBus(page, ["LD1", "t"], "BUS1", 20);
  const edge = (await getProject(page)).edges[0]!;
  expect(await wirePoints(page, edge.id)).toEqual([
    [360, 280],
    [360, 200],
  ]);

  // The drop follows the load along the bar ...
  let from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x + 100, y: from.y + 20 });
  expect(await wirePoints(page, edge.id)).toEqual([
    [460, 300],
    [460, 200],
  ]);
  // ... and stops at the end of the bar when the load goes past it.
  from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x + 120, y: from.y });
  const past = await wirePoints(page, edge.id);
  expect(past[0]).toEqual([580, 300]);
  expect(past[past.length - 1]).toEqual([500, 200]);
  for (let index = 1; index < past.length; index++) {
    const [x0, y0] = past[index - 1]!;
    const [x1, y1] = past[index]!;
    expect(x0 === x1 || y0 === y1).toBe(true);
  }
  // The stored wire did not change: only where it is drawn.
  expect((await getProject(page)).edges).toEqual([edge]);

  // A vertical bus works the same way, sideways.
  await clickNode(page, "BUS1");
  await page.keyboard.press("r");
  const turned = await nodeByName(page, "BUS1");
  expect(turned.rotation).toBe(90);
  const side = await wirePoints(page, edge.id);
  const barX = turned.x + 10;
  expect(side[side.length - 1]![0]).toBe(barX);
  expect(side[side.length - 1]![1]).toBeGreaterThanOrEqual(turned.y);
  expect(side[side.length - 1]![1]).toBeLessThanOrEqual(turned.y + 200);

  // A generator turned on its side beside the bar gets a straight horizontal wire.
  await placeByClick(page, "syncGenerator", barX + 120, turned.y + 60);
  await page.keyboard.press("Shift+R");
  const generator = await nodeByName(page, "G1");
  expect(generator.rotation).toBe(270);
  const terminal = await portPoint(page, "G1", "t");
  const onBar = await toScreen(page, barX, turned.y + 150);
  await drag(page, terminal, onBar);
  const added = (await getProject(page)).edges.find((candidate) => candidate.id !== edge.id)!;
  const straight = await wirePoints(page, added.id);
  expect(straight).toHaveLength(2);
  expect(straight[0]![1]).toBe(straight[1]![1]);
  expect(straight[1]![0]).toBe(barX);
});

test("a wire end can be dragged to another port", async ({ page }) => {
  await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "bus", 600, 200);
  await placeByClick(page, "syncGenerator", 300, 400);
  await placeByClick(page, "load", 620, 400);
  await connectToBus(page, ["G1", "t"], "BUS1", 100);
  const edge = (await getProject(page)).edges[0]!;
  const before = await getProject(page);

  const onWire = await wirePoint(page, edge.id);
  await page.mouse.click(onWire.x, onWire.y);
  const gripBox = await page.getByTestId(`wire-end-${edge.id}-to`).boundingBox();
  const grip = { x: gripBox!.x + gripBox!.width / 2, y: gripBox!.y + gripBox!.height / 2 };

  // Onto the other bus.
  await drag(page, grip, await busPoint(page, "BUS2", 60));
  expect(await wires(page)).toEqual(["G1.t-BUS2.*"]);
  expect((await getProject(page)).edges[0]!.id).toBe(edge.id);

  // One undo step.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
  await page.keyboard.press("Control+y");

  // The other end, onto a component port.
  await page.mouse.click(...(Object.values(await wirePoint(page, edge.id)) as [number, number]));
  const fromBox = await page.getByTestId(`wire-end-${edge.id}-from`).boundingBox();
  await drag(
    page,
    { x: fromBox!.x + fromBox!.width / 2, y: fromBox!.y + fromBox!.height / 2 },
    await portPoint(page, "LD1", "t"),
  );
  expect(await wires(page)).toEqual(["LD1.t-BUS2.*"]);

  // Dropped on nothing: the wire stays as it was.
  await page.mouse.click(...(Object.values(await wirePoint(page, edge.id)) as [number, number]));
  const again = await page.getByTestId(`wire-end-${edge.id}-from`).boundingBox();
  await drag(page, { x: again!.x + again!.width / 2, y: again!.y + again!.height / 2 }, await toScreen(page, 900, 500));
  expect(await wires(page)).toEqual(["LD1.t-BUS2.*"]);
});

test("context menus for components, wires and the empty canvas", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const menu = page.getByTestId("context-menu");

  // Empty canvas: Paste (nothing to paste yet), Select all, Fit to window.
  const empty = await toScreen(page, 700, 400);
  await page.mouse.click(empty.x, empty.y, { button: "right" });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem")).toHaveText([/Paste/, /Select all/, /Fit to window/]);
  await expect(page.getByTestId("menu-paste")).toHaveAttribute("aria-disabled", "true");
  await page.getByTestId("menu-select-all").click();
  await expect(menu).toHaveCount(0);
  expect(await selectedNames(page)).toEqual(["BUS1", "GRID1"]);

  // Escape closes a menu without doing anything.
  await page.mouse.click(empty.x, empty.y, { button: "right" });
  await expect(menu).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  // Component: Properties, Rotate, Duplicate, Delete. Keyboard navigation works.
  await page.mouse.click(empty.x, empty.y);
  const point = await nodePoint(page, "GRID1");
  await page.mouse.click(point.x, point.y, { button: "right" });
  await expect(menu.getByRole("menuitem")).toHaveText([/Properties/, /Rotate/, /Duplicate/, /Delete/]);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  expect(await names(page)).toEqual(["BUS1", "GRID1", "GRID2"]);
  await page.mouse.click(point.x, point.y, { button: "right" });
  await page.getByTestId("menu-properties").click();
  await expect(page.getByTestId("component-dialog")).toBeVisible();
  await page.keyboard.press("Escape");

  // Wire: Delete.
  const edge = (await getProject(page)).edges[0]!;
  const onWire = await wirePoint(page, edge.id);
  await page.mouse.click(onWire.x, onWire.y, { button: "right" });
  await expect(menu.getByRole("menuitem")).toHaveText([/Delete/]);
  await page.getByTestId("menu-delete").click();
  expect(await wires(page)).toEqual([]);
  expect(await names(page)).toEqual(["BUS1", "GRID1", "GRID2"]);
});

test("zoom controls, fit to window and the overview map", async ({ page }) => {
  await placeByClick(page, "grid", 300, 80);
  await placeByClick(page, "bus", 900, 500);
  const zoom = page.getByTestId("tool-zoom-reset");
  await expect(zoom).toHaveText("100 %");

  await page.getByTestId("tool-zoom-in").click();
  await expect(zoom).not.toHaveText("100 %");
  const zoomedIn = Number.parseInt((await zoom.textContent()) ?? "", 10);
  expect(zoomedIn).toBeGreaterThan(100);
  await page.getByTestId("tool-zoom-out").click();
  await page.getByTestId("tool-zoom-out").click();
  expect(Number.parseInt((await zoom.textContent()) ?? "", 10)).toBeLessThan(100);
  await zoom.click();
  await expect(zoom).toHaveText("100 %");

  // Fit brings every component inside the canvas.
  await page.getByTestId("tool-fit").click();
  const canvas = (await page.getByTestId("canvas").boundingBox())!;
  for (const name of ["GRID1", "BUS1"]) {
    const point = await nodePoint(page, name);
    expect(point.x).toBeGreaterThan(canvas.x);
    expect(point.x).toBeLessThan(canvas.x + canvas.width);
    expect(point.y).toBeGreaterThan(canvas.y);
    expect(point.y).toBeLessThan(canvas.y + canvas.height);
  }

  // Placing still lands on the right diagram point when zoomed and panned.
  const placed = await placeByClick(page, "load", 600, 300);
  expect([placed.x, placed.y]).toEqual([590, 280]);

  const minimap = page.locator(".react-flow__minimap");
  await expect(minimap).toHaveCount(0);
  await page.getByTestId("tool-minimap").click();
  await expect(minimap).toBeVisible();
  await expect(page.getByTestId("tool-minimap")).toHaveAttribute("aria-pressed", "true");
  await page.getByTestId("tool-minimap").click();
  await expect(minimap).toHaveCount(0);
});
