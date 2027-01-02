// A large diagram (300 components, 400 wires) stays responsive: it loads,
// fits, drags and takes edits without long pauses.
import { expect, test } from "@playwright/test";
import type { Edge, Node, Project } from "../src/engine/bindings";
import { getProject, nodePoint, openApp, placeByClick, toScreen, waitForEvaluation } from "./helpers";

const COLUMNS = 10;
const ROWS = 10;

/** 100 buses in a grid, joined vertically by 200 breakers (two wires each). */
function largeProject(base: Project, bus: Node, breaker: Node): Project {
  const nodes: Node[] = [];
  const edges: Edge[] = [];
  const busId = (column: number, row: number) => `n_bus_${column}_${row}`;
  const taps = new Map<string, number>();
  const tap = (id: string) => {
    const next = taps.get(id) ?? 0;
    taps.set(id, next + 1);
    return `p${next}`;
  };
  for (let column = 0; column < COLUMNS; column++) {
    for (let row = 0; row < ROWS; row++) {
      nodes.push({ ...bus, id: busId(column, row), name: `B${column}-${row}`, x: column * 260, y: row * 140, size: 200 });
    }
  }
  let count = 0;
  const link = (column: number, row: number, offset: number) => {
    const id = `n_brk_${count}`;
    count += 1;
    nodes.push({ ...breaker, id, name: `52-${count}`, x: column * 260 + offset - 10, y: row * 140 + 50 });
    const upper = busId(column, row);
    const lower = busId(column, row + 1);
    edges.push(
      { id: `e_${id}_a`, kind: "power", from: { node: id, port: "a" }, to: { node: upper, port: tap(upper) }, waypoints: [] },
      { id: `e_${id}_b`, kind: "power", from: { node: id, port: "b" }, to: { node: lower, port: tap(lower) }, waypoints: [] },
    );
  };
  for (let column = 0; column < COLUMNS; column++) {
    for (let row = 0; row < ROWS - 1; row++) {
      link(column, row, 40);
      link(column, row, 100);
    }
    link(column, 0, 160);
    link(column, 1, 160);
  }
  return { ...base, nodes, edges };
}

test("a diagram with 300 components and 400 wires stays responsive", async ({ page }) => {
  await openApp(page);
  const templateBus = await placeByClick(page, "bus", 300, 100);
  const templateBreaker = await placeByClick(page, "breaker", 600, 300);
  const large = largeProject(await getProject(page), templateBus, templateBreaker);
  expect(large.nodes).toHaveLength(300);
  expect(large.edges).toHaveLength(400);

  // Load and draw everything.
  const loadStart = Date.now();
  await page.evaluate((project) => window.__prc025!.loadProject(project), large);
  await expect(page.getByTestId("status-counts")).toHaveText("300 components, 400 wires");
  await page.getByTestId("tool-fit").click();
  await expect(page.locator('[data-testid^="node-"]')).toHaveCount(300);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(400);
  expect(Date.now() - loadStart).toBeLessThan(5000);
  await waitForEvaluation(page);
  await expect(page.getByTestId("engine-error")).toHaveCount(0);

  // Drag one bus (20 wires end on it) and count the frames the page gets meanwhile.
  await page.evaluate(() => {
    const counter = window as unknown as { __frames: number; __longest: number };
    counter.__frames = 0;
    counter.__longest = 0;
    let last = performance.now();
    const tick = (now: number) => {
      counter.__frames += 1;
      counter.__longest = Math.max(counter.__longest, now - last);
      last = now;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  const from = await nodePoint(page, "B4-4");
  const before = (await getProject(page)).nodes.find((node) => node.name === "B4-4")!;
  const dragStart = Date.now();
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  const STEPS = 60;
  for (let step = 1; step <= STEPS; step++) {
    await page.mouse.move(from.x + step * 2, from.y + step);
  }
  await page.mouse.up();
  const dragTime = Date.now() - dragStart;
  const frames = await page.evaluate(() => {
    const counter = window as unknown as { __frames: number; __longest: number };
    return { frames: counter.__frames, longest: counter.__longest };
  });
  const after = (await getProject(page)).nodes.find((node) => node.name === "B4-4")!;
  expect(after.x).toBeGreaterThan(before.x);
  expect(after.y).toBeGreaterThan(before.y);
  test.info().annotations.push({
    type: "timing",
    description: `drag of ${STEPS} steps ${dragTime} ms, ${frames.frames} frames, longest frame ${Math.round(frames.longest)} ms`,
  });
  // 60 pointer moves well inside three seconds, and no frame held for long.
  expect(dragTime, `drag took ${dragTime} ms`).toBeLessThan(3000);
  expect(frames.longest, `longest frame ${Math.round(frames.longest)} ms`).toBeLessThan(250);

  // One undo step for the whole drag; undo and redo are quick too.
  const undoStart = Date.now();
  await page.keyboard.press("Control+z");
  expect((await getProject(page)).nodes.find((node) => node.name === "B4-4")).toEqual(before);
  await page.keyboard.press("Control+y");
  expect(Date.now() - undoStart).toBeLessThan(1500);

  // Zooming, selecting everything and nudging stay quick.
  const editStart = Date.now();
  await page.getByTestId("tool-zoom-in").click();
  await page.getByTestId("tool-zoom-out").click();
  await page.keyboard.press("Control+a");
  await expect(page.locator('[data-testid^="node-"][data-selected="true"]')).toHaveCount(300);
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Escape");
  await expect(page.locator('[data-testid^="node-"][data-selected="true"]')).toHaveCount(0);
  expect(Date.now() - editStart).toBeLessThan(4000);

  // A new component still drops in at once.
  const point = await toScreen(page, 230, 70);
  await page.getByTestId("palette-load").click();
  await page.mouse.click(point.x, point.y);
  await expect(page.getByTestId("status-counts")).toHaveText("301 components, 400 wires");
});
