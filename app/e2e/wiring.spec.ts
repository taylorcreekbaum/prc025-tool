// Wires on the canvas: how they are routed, where they can be started, what
// a drop connects, and what a selected wire must not get in the way of.
import { expect, test, type Page } from "@playwright/test";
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

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Points along a drawn wire, on screen, close enough together to miss nothing as large as a symbol. */
async function wireSamples(page: Page, edgeId: string): Promise<Array<{ x: number; y: number }>> {
  const samples: Array<{ x: number; y: number }> = [];
  for (let step = 0; step <= 200; step++) samples.push(await wirePoint(page, edgeId, step / 200));
  return samples;
}

/** Number of sample points strictly inside a box (its edge does not count). */
function inside(samples: ReadonlyArray<{ x: number; y: number }>, box: Box): number {
  return samples.filter(
    (point) => point.x > box.x + 1 && point.x < box.x + box.width - 1 && point.y > box.y + 1 && point.y < box.y + box.height - 1,
  ).length;
}

async function symbolBox(page: Page, name: string): Promise<Box> {
  const node = await nodeByName(page, name);
  return (await page.getByTestId(`node-${node.id}`).boundingBox())!;
}

/** Every leg of a wire is horizontal or vertical. */
function isOrthogonal(points: ReadonlyArray<[number, number]>): boolean {
  return points.every((point, index) => {
    const previous = points[index - 1];
    return !previous || previous[0] === point[0] || previous[1] === point[1];
  });
}

test("a wire goes round a symbol that lies between its ends, and stays clear when the symbol moves", async ({ page }) => {
  await placeByClick(page, "transformer2W", 300, 250);
  await placeByClick(page, "syncGenerator", 450, 250);
  await placeByClick(page, "load", 600, 250);
  await connectPorts(page, ["T1", "lv"], ["LD1", "t"]);
  expect(await wires(page)).toEqual(["T1.lv-LD1.t"]);
  const [wire] = (await getProject(page)).edges;

  // Not through the generator, which is not part of this circuit.
  expect(inside(await wireSamples(page, wire!.id), await symbolBox(page, "G1"))).toBe(0);
  expect(isOrthogonal(await wirePoints(page, wire!.id))).toBe(true);
  // So a click on the generator selects the generator, and a click on the wire the wire.
  await clickNode(page, "G1");
  expect(await selectedNames(page)).toEqual(["G1"]);

  // Drag the generator onto the wire: the wire gives way again.
  const middle = await wirePoint(page, wire!.id, 0.5);
  await drag(page, await nodePoint(page, "G1"), middle);
  expect(inside(await wireSamples(page, wire!.id), await symbolBox(page, "G1"))).toBe(0);
  expect(inside(await wireSamples(page, wire!.id), await symbolBox(page, "T1"))).toBe(0);
  expect(inside(await wireSamples(page, wire!.id), await symbolBox(page, "LD1"))).toBe(0);
  expect(isOrthogonal(await wirePoints(page, wire!.id))).toBe(true);
  // The wire itself is still the same connection.
  expect(await wires(page)).toEqual(["T1.lv-LD1.t"]);
});

test("a wire that has to turn back round its own symbol keeps off the name tag", async ({ page }) => {
  // The breaker's upper terminal is connected to a bus below it.
  await placeByClick(page, "breaker", 410, 100);
  await placeByClick(page, "bus", 400, 220);
  await connectToBus(page, ["52-1", "a"], "BUS1", 100);
  expect(await wires(page)).toEqual(["52-1.a-BUS1.*"]);
  const [wire] = (await getProject(page)).edges;
  const breaker = await nodeByName(page, "52-1");

  const samples = await wireSamples(page, wire!.id);
  const tag = (await page.getByTestId(`node-${breaker.id}`).locator(".cnode-name").boundingBox())!;
  expect(inside(samples, tag)).toBe(0);
  expect(inside(samples, await symbolBox(page, "52-1"))).toBe(0);
});

test("a wire starts anywhere beside a bus bar; on the bar itself the bus is moved", async ({ page }) => {
  await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "load", 500, 330);
  const bus = await nodeByName(page, "BUS1");

  // Just beside the bar (9 units from its centre line), where the band lights up under the pointer.
  const beside = await toScreen(page, bus.x + 60, bus.y + 10 + 9);
  await page.mouse.move(beside.x, beside.y);
  await expect(page.getByTestId(`handle-${bus.id}-bus`)).toHaveCSS("cursor", "crosshair");
  await expect(page.getByTestId(`handle-${bus.id}-bus`)).toHaveAttribute("title", /draw a wire/);
  await drag(page, beside, await portPoint(page, "LD1", "t"));
  expect(await wires(page)).toEqual(["BUS1.*-LD1.t"]);
  const after = await nodeByName(page, "BUS1");
  expect([after.x, after.y]).toEqual([bus.x, bus.y]);

  // On the bar: the bus is dragged, and nothing new is connected.
  const on = await busPoint(page, "BUS1", 60);
  await drag(page, on, { x: on.x, y: on.y - 40 });
  const moved = await nodeByName(page, "BUS1");
  expect([moved.x, moved.y]).toEqual([bus.x, bus.y - 40]);
  expect(await wires(page)).toEqual(["BUS1.*-LD1.t"]);
});

test("rings show, before the drop, where a dragged component will be connected", async ({ page }) => {
  await placeByClick(page, "bus", 300, 200);
  await placeByClick(page, "load", 500, 400);
  const rings = page.getByTestId("snap-ring");
  await expect(rings).toHaveCount(0);

  // The terminal of the load is brought onto the bar: one ring, there.
  const from = await nodePoint(page, "LD1");
  await drag(page, from, { x: from.x - 150, y: from.y - 180 }, async () => {
    await expect(rings).toHaveCount(1);
    const ring = (await rings.boundingBox())!;
    const terminal = await portPoint(page, "LD1", "t");
    expect(Math.abs(ring.x + ring.width / 2 - terminal.x)).toBeLessThan(2);
    expect(Math.abs(ring.y + ring.height / 2 - terminal.y)).toBeLessThan(2);
    expect(await wires(page)).toEqual([]);
  });
  await expect(rings).toHaveCount(0);
  expect(await wires(page)).toEqual(["LD1.t-BUS1.*"]);

  // Away from everything: no ring, and nothing is connected by the drop.
  await placeByClick(page, "syncGenerator", 600, 400);
  const generator = await nodePoint(page, "G1");
  await drag(page, generator, { x: generator.x + 60, y: generator.y + 40 }, async () => {
    await expect(rings).toHaveCount(0);
  });
  expect(await wires(page)).toEqual(["LD1.t-BUS1.*"]);

  // The other way round: a bus dragged by its bar onto a free terminal shows
  // the ring there before it is let go, and one undo takes back move and wire.
  await placeByClick(page, "bus", 800, 100);
  await placeByClick(page, "vt", 1000, 400);
  const before = await getProject(page);
  const bar = await busPoint(page, "BUS2", 100);
  const terminal = await portPoint(page, "VT1", "p");
  await drag(page, bar, terminal, async () => {
    await expect(rings).toHaveCount(1);
    const ring = (await rings.boundingBox())!;
    expect(Math.abs(ring.x + ring.width / 2 - terminal.x)).toBeLessThan(2);
    expect(Math.abs(ring.y + ring.height / 2 - terminal.y)).toBeLessThan(2);
  });
  await expect(rings).toHaveCount(0);
  expect(await wires(page)).toEqual(["LD1.t-BUS1.*", "VT1.p-BUS2.*"]);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
});

test("selected wires do not get in the way of dragging what they are attached to", async ({ page }) => {
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 300, 200);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const before = await getProject(page);
  const [wire] = before.edges;

  // One wire selected: its two ends can be taken hold of.
  const grips = page.locator('[data-testid^="wire-end-"]');
  const onWire = await wirePoint(page, wire!.id, 0.5);
  await page.mouse.click(onWire.x, onWire.y);
  await expect(grips).toHaveCount(2);

  // Everything selected: no grips, and the wire lies below the symbols.
  await page.keyboard.press("Control+a");
  await expect(page.getByTestId(`wire-${wire!.id}`)).toHaveAttribute("data-selected", "true");
  await expect(grips).toHaveCount(0);
  const layers = await page.evaluate(() => {
    const layer = (element: Element | null) => (element ? Number(getComputedStyle(element).zIndex) || 0 : 0);
    return {
      wires: [...document.querySelectorAll(".react-flow__edge")].map((edge) => Math.max(layer(edge), layer(edge.closest("svg")))),
      symbols: [...document.querySelectorAll(".react-flow__node")].map(layer),
    };
  });
  expect(layers.wires).toHaveLength(1);
  expect(layers.symbols).toHaveLength(2);
  expect(Math.max(...layers.wires)).toBeLessThan(Math.min(...layers.symbols));

  // Press exactly where the selected wire meets the bar and drag: the whole selection moves.
  const meets = await wirePoint(page, wire!.id, 1);
  await drag(page, meets, { x: meets.x + 60, y: meets.y + 40 });
  const after = await getProject(page);
  for (const node of before.nodes) {
    const moved = after.nodes.find((candidate) => candidate.id === node.id)!;
    expect([moved.name, moved.x, moved.y]).toEqual([node.name, node.x + 60, node.y + 40]);
  }
  expect(after.edges).toEqual(before.edges);
  // One undo step.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
});

test("a wire that has to pass a long bus crosses the bar once, and the bar stays on top of it", async ({ page }) => {
  // A bus that reaches too far to go round, a current transformer above it and a relay below.
  await placeByClick(page, "bus", 500, 300);
  await page.evaluate(() => {
    const hook = window.__prc025!;
    const project = hook.getProject();
    hook.loadProject({ ...project, nodes: project.nodes.map((node) => ({ ...node, x: 100, size: 900 })) });
  });
  await placeByClick(page, "ct", 500, 150);
  await placeByClick(page, "relay", 430, 450);
  await connectPorts(page, ["CT1", "s"], ["R1", "i"]);
  expect(await wires(page)).toEqual(["CT1.s-R1.i"]);
  const before = await getProject(page);
  const [wire] = before.edges;
  const bus = await nodeByName(page, "BUS1");
  const barY = bus.y + 10;

  // No corner on the bar and no leg along it: one leg passes it, at right angles.
  const points = await wirePoints(page, wire!.id);
  expect(isOrthogonal(points)).toBe(true);
  expect(points.filter((point) => point[1] === barY)).toEqual([]);
  const passing = points.flatMap((point, index) => {
    const previous = points[index - 1];
    return previous && (previous[1] - barY) * (point[1] - barY) < 0 ? [[previous, point] as const] : [];
  });
  expect(passing).toHaveLength(1);
  const [above, below] = passing[0]!;
  expect(above[0]).toBe(below[0]);
  expect(above[0]).toBeGreaterThan(bus.x);
  expect(above[0]).toBeLessThan(bus.x + (bus.size ?? 0));
  // And it still keeps off the two symbols.
  const samples = await wireSamples(page, wire!.id);
  expect(inside(samples, await symbolBox(page, "CT1"))).toBe(0);
  expect(inside(samples, await symbolBox(page, "R1"))).toBe(0);

  // Where they cross, the bar is on top: with everything selected, a press there drags the selection.
  const crossing = await toScreen(page, above[0], barY);
  await page.keyboard.press("Control+a");
  await expect(page.getByTestId(`wire-${wire!.id}`)).toHaveAttribute("data-selected", "true");
  const onTop = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x!, y!)?.closest("[data-testid]")?.getAttribute("data-testid") ?? "",
    [crossing.x, crossing.y],
  );
  expect(onTop).toBe(`bus-body-${bus.id}`);
  await drag(page, crossing, { x: crossing.x + 60, y: crossing.y + 40 });
  const after = await getProject(page);
  for (const node of before.nodes) {
    const moved = after.nodes.find((candidate) => candidate.id === node.id)!;
    expect([moved.name, moved.x, moved.y]).toEqual([node.name, node.x + 60, node.y + 40]);
  }
  expect(after.edges).toEqual(before.edges);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
});

test("a series component dropped on a wire that is too short for it is placed beside the wire", async ({ page }) => {
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 300, 130);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const before = await getProject(page);
  const [wire] = before.edges;
  const points = await wirePoints(page, wire!.id);
  const length = points.reduce((sum, point, index) => {
    const previous = points[index - 1];
    return previous ? sum + Math.abs(point[0] - previous[0]) + Math.abs(point[1] - previous[1]) : sum;
  }, 0);
  expect(length).toBeLessThan(60); // a line symbol is 60 long

  const middle = points.length >= 2 ? [(points[0]![0] + points.at(-1)![0]) / 2, (points[0]![1] + points.at(-1)![1]) / 2] : [300, 110];
  const line = await placeByDrag(page, "line", middle[0]!, middle[1]!);
  // Placed, but the wire was not cut: no folded or zero-length wires.
  expect(await wires(page)).toEqual(["GRID1.t-BUS1.*"]);
  expect((await getProject(page)).edges).toEqual(before.edges);
  await expect(page.getByTestId("notice")).toContainText("This wire is too short to take the component");
  await expect(page.getByTestId("notice")).toHaveAttribute("data-tone", "error");
  // Beside the wire, not on top of the symbols it joins.
  const samples = await wireSamples(page, wire!.id);
  expect(inside(samples, await symbolBox(page, line.name))).toBe(0);

  // One undo step takes the component away again.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);

  // With room, the same drop inserts the component.
  await drag(page, await busPoint(page, "BUS1", 20), await toScreen(page, 220, 300));
  const roomy = (await getProject(page)).edges[0]!;
  const half = await wirePoint(page, roomy.id, 0.5);
  await page.getByTestId("palette-breaker").click();
  await page.mouse.click(half.x, half.y);
  await expect.poll(() => wires(page)).toEqual(["52-1.b-BUS1.*", "GRID1.t-52-1.a"]);
});

test("a click on a terminal selects the wire that ends there, however short the wire is", async ({ page }) => {
  // A breaker in a gap of 60: the two wires that are left are one grid step
  // long and lie wholly under the terminals they join.
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 300, 140);
  await connectToBus(page, ["GRID1", "t"], "BUS1", 100);
  const whole = (await getProject(page)).edges[0]!;
  const half = await wirePoint(page, whole.id, 0.5);
  await page.getByTestId("palette-breaker").click();
  await page.mouse.click(half.x, half.y);
  await expect.poll(() => wires(page)).toEqual(["52-1.b-BUS1.*", "GRID1.t-52-1.a"]);
  const project = await getProject(page);
  for (const edge of project.edges) {
    const [from, to] = await wirePoints(page, edge.id);
    expect(Math.abs(from![0] - to![0]) + Math.abs(from![1] - to![1])).toBe(10);
  }
  const breaker = await nodeByName(page, "52-1");
  const upper = project.edges.find((edge) => edge.to.node === breaker.id)!;
  const lower = project.edges.find((edge) => edge.from.node === breaker.id)!;
  const selectedWires = () =>
    page
      .locator('[data-testid^="wire-"][data-selected="true"]')
      .evaluateAll((elements) => elements.map((element) => element.getAttribute("data-testid")).sort());

  // A click on the terminal: the wire on it, not the component.
  await page.keyboard.press("Escape");
  const a = await portPoint(page, "52-1", "a");
  await page.mouse.click(a.x, a.y);
  expect(await selectedWires()).toEqual([`wire-${upper.id}`]);
  expect(await selectedNames(page)).toEqual([]);
  // With Shift the wire on the other terminal is added.
  const b = await portPoint(page, "52-1", "b");
  await page.keyboard.down("Shift");
  await page.mouse.click(b.x, b.y);
  await page.keyboard.up("Shift");
  expect(await selectedWires()).toEqual([`wire-${upper.id}`, `wire-${lower.id}`].sort());

  // So such a wire can be deleted on its own.
  await page.mouse.click(a.x, a.y);
  await page.keyboard.press("Delete");
  expect(await wires(page)).toEqual(["52-1.b-BUS1.*"]);
  expect(await names(page)).toEqual(["52-1", "BUS1", "GRID1"]);

  // A terminal without a wire: the click selects the component, as before.
  await page.keyboard.press("Escape");
  await page.mouse.click(a.x, a.y);
  expect(await selectedNames(page)).toEqual(["52-1"]);
  // And a wire is still drawn from a terminal that already has one.
  await placeByClick(page, "load", 450, 250);
  await connectPorts(page, ["52-1", "b"], ["LD1", "t"]);
  expect(await wires(page)).toEqual(["52-1.b-BUS1.*", "52-1.b-LD1.t"]);
});

test("Escape abandons a wire that is being drawn or moved", async ({ page }) => {
  await placeByClick(page, "breaker", 300, 150);
  await placeByClick(page, "ct", 300, 300);
  await placeByClick(page, "load", 450, 300);
  const line = page.getByTestId("connection-line");

  // A new wire: Escape with the button still down, then release on the terminal.
  await drag(page, await portPoint(page, "52-1", "b"), await portPoint(page, "CT1", "a"), async () => {
    await expect(line).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(line).toHaveCount(0);
  });
  expect(await wires(page)).toEqual([]);
  await expect(page.getByTestId("notice")).toHaveCount(0);
  expect((await page.evaluate(() => window.__prc025!.history())).undo).toBe(3);

  // The next wire is drawn as usual.
  await connectPorts(page, ["52-1", "b"], ["CT1", "a"]);
  expect(await wires(page)).toEqual(["52-1.b-CT1.a"]);

  // Moving a wire end: Escape leaves the wire where it was.
  const [wire] = (await getProject(page)).edges;
  const onWire = await wirePoint(page, wire!.id, 0.5);
  await page.mouse.click(onWire.x, onWire.y);
  const grip = (await page.getByTestId(`wire-end-${wire!.id}-to`).boundingBox())!;
  await drag(page, { x: grip.x + grip.width / 2, y: grip.y + grip.height / 2 }, await portPoint(page, "LD1", "t"), async () => {
    await page.keyboard.press("Escape");
  });
  expect(await wires(page)).toEqual(["52-1.b-CT1.a"]);
  expect((await getProject(page)).edges).toEqual([wire]);
  await expect(page.getByTestId("notice")).toHaveCount(0);
  expect(await names(page)).toEqual(["52-1", "CT1", "LD1"]);
});
