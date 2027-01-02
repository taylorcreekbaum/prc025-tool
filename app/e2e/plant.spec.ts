// A small plant one-line built the way a user builds it:
//
//   grid - line - HV bus - breaker - CT - GSU transformer - CT - generator bus - generator
//
// with a VT on the generator bus and a relay wired to a CT and the VT. The
// saved file must come back unchanged from the engine and evaluate.
import { expect, test } from "@playwright/test";
import {
  chooseFile,
  collapseResults,
  connectPorts,
  connectToBus,
  getEvaluation,
  getProject,
  nodeEngine,
  openApp,
  placeByClick,
  placeByDrag,
  saveVia,
  toScreen,
  waitForEvaluation,
  wirePoints,
  wireTrace,
  wires,
} from "./helpers";

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

test("builds a small plant one-line, saves it and the engine accepts it unchanged", async ({ page }) => {
  await openApp(page);
  await collapseResults(page);

  // The HV side, top to bottom.
  await placeByClick(page, "grid", 500, 50);
  await placeByClick(page, "line", 500, 120);
  await placeByClick(page, "bus", 500, 190);
  await placeByDrag(page, "ct", 500, 310);
  await placeByClick(page, "transformer2W", 500, 390);
  // The generator side.
  await placeByClick(page, "ct", 500, 470);
  await placeByClick(page, "bus", 500, 530);
  await placeByClick(page, "syncGenerator", 500, 600);
  await placeByClick(page, "vt", 580, 580);
  await placeByClick(page, "relay", 340, 470);
  expect(await wires(page)).toEqual([]);

  // Power wiring.
  await connectPorts(page, ["GRID1", "t"], ["L1", "a"]);
  await connectToBus(page, ["L1", "b"], "BUS1", 100);
  await connectToBus(page, ["CT1", "a"], "BUS1", 100);
  await connectPorts(page, ["CT1", "b"], ["T1", "hv"]);
  await connectPorts(page, ["T1", "lv"], ["CT2", "a"]);
  await connectToBus(page, ["CT2", "b"], "BUS2", 100);
  await connectToBus(page, ["G1", "t"], "BUS2", 100);
  await connectToBus(page, ["VT1", "p"], "BUS2", 180);

  // The breaker goes into the wire between the HV bus and the CT.
  const breaker = await placeByClick(page, "breaker", 500, 240);
  expect(breaker.name).toBe("52-1");

  // Relay inputs.
  await connectPorts(page, ["CT2", "s"], ["R1", "i"]);
  await connectPorts(page, ["VT1", "s"], ["R1", "v"]);

  expect(await wires(page)).toEqual(
    [
      "GRID1.t-L1.a",
      "L1.b-BUS1.*",
      "CT1.a-52-1.b",
      "CT1.b-T1.hv",
      "T1.lv-CT2.a",
      "CT2.b-BUS2.*",
      "G1.t-BUS2.*",
      "VT1.p-BUS2.*",
      "CT2.s-R1.i",
      "VT1.s-R1.v",
      "52-1.a-BUS1.*",
    ].sort(),
  );
  const project = await getProject(page);
  expect(project.nodes.map((node) => node.name).sort()).toEqual(
    ["GRID1", "L1", "BUS1", "52-1", "CT1", "T1", "CT2", "BUS2", "G1", "VT1", "R1"].sort(),
  );
  expect(project.edges.filter((edge) => edge.kind === "signal")).toHaveLength(2);
  expect(project.edges.filter((edge) => edge.kind === "power")).toHaveLength(9);
  await expect(page.getByTestId("status-counts")).toHaveText("11 components, 11 wires");

  // Every wire is drawn, with square corners only.
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(11);
  for (const edge of project.edges) {
    const points = await wirePoints(page, edge.id);
    expect(points.length, edge.id).toBeGreaterThanOrEqual(2);
    for (let index = 1; index < points.length; index++) {
      const [x0, y0] = points[index - 1]!;
      const [x1, y1] = points[index]!;
      expect(x0 === x1 || y0 === y1, `diagonal segment in wire ${edge.id}`).toBe(true);
    }
  }
  // No wire passes through, or along the edge of, a symbol it is not connected
  // to, or through the name of another component: the drawing shows the
  // connections that exist and no others.
  const zoom = ((await toScreen(page, 100, 0)).x - (await toScreen(page, 0, 0)).x) / 100;
  const reach = 3 * zoom;
  const drawn = new Map<string, { symbol: Box; name: Box | null }>();
  for (const node of project.nodes) {
    const element = page.getByTestId(`node-${node.id}`);
    drawn.set(node.id, { symbol: (await element.boundingBox())!, name: await element.locator(".cnode-name").boundingBox() });
  }
  const within = (point: { x: number; y: number }, box: Box, margin: number) =>
    point.x > box.x - margin &&
    point.x < box.x + box.width + margin &&
    point.y > box.y - margin &&
    point.y < box.y + box.height + margin;
  for (const edge of project.edges) {
    const trace = await wireTrace(page, edge.id);
    const ends = [edge.from.node, edge.to.node].map((id) => project.nodes.find((node) => node.id === id)!.name).join("-");
    for (const node of project.nodes) {
      if (node.id === edge.from.node || node.id === edge.to.node) continue;
      const { symbol, name } = drawn.get(node.id)!;
      expect(trace.filter((point) => within(point, symbol, reach)), `wire ${ends} at the symbol of ${node.name}`).toEqual([]);
      if (name) expect(trace.filter((point) => within(point, name, 0)), `wire ${ends} at the name of ${node.name}`).toEqual([]);
    }
  }
  // The main circuit is one straight vertical line.
  const main = project.edges.filter((edge) => edge.kind === "power");
  for (const edge of main) {
    const from = project.nodes.find((node) => node.id === edge.from.node)!;
    if (from.name === "VT1") continue;
    const points = await wirePoints(page, edge.id);
    expect(points.map(([x]) => x), `${from.name} wire`).toEqual(points.map(() => 500));
  }

  // The engine evaluates it without an error.
  await waitForEvaluation(page);
  await expect(page.getByTestId("engine-error")).toHaveCount(0);
  const evaluation = await getEvaluation(page);
  expect(evaluation).not.toBeNull();
  expect(evaluation!.diagnostics.filter((diagnostic) => diagnostic.severity === "error")).toEqual([]);

  // The drawing for the report: every component, every wire where the canvas
  // has it, every name, and nothing that needs the application to be shown.
  const svg = await page.evaluate(() => window.__prc025!.diagramSvg());
  expect((svg.match(/class="sym"/g) ?? []).length).toBe(project.nodes.length);
  expect((svg.match(/class="wire( wire-signal)?"/g) ?? []).length).toBe(project.edges.length);
  for (const edge of project.edges) {
    const points = await wirePoints(page, edge.id);
    expect(svg, `wire ${edge.id}`).toContain(`d="M${points.map(([x, y]) => `${x} ${y}`).join(" L")}"`);
  }
  for (const node of project.nodes) expect(svg, node.name).toContain(`>${node.name}<`);
  // As an image it can load nothing but itself; it decodes, at the size it states.
  const stated = /<svg[^>]* width="(\d+)" height="(\d+)"/.exec(svg)!;
  const image = await page.evaluate(async (text) => {
    const picture = new Image();
    picture.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
    await picture.decode();
    // Painted: black ink on white paper, and both are there.
    const canvas = document.createElement("canvas");
    canvas.width = picture.naturalWidth;
    canvas.height = picture.naturalHeight;
    const context = canvas.getContext("2d")!;
    context.drawImage(picture, 0, 0);
    const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
    let dark = 0;
    let light = 0;
    for (let index = 0; index < data.length; index += 4) {
      const level = data[index]! + data[index + 1]! + data[index + 2]!;
      if (level < 150) dark++;
      else if (level > 700) light++;
    }
    return { width: picture.naturalWidth, height: picture.naturalHeight, dark, light, pixels: data.length / 4 };
  }, svg);
  expect([image.width, image.height]).toEqual([Number(stated[1]), Number(stated[2])]);
  expect(image.dark).toBeGreaterThan(1500);
  expect(image.light).toBeGreaterThan(image.pixels * 0.8);

  // Save. The file is the document, and the engine returns it unchanged.
  const saved = await saveVia(page, () => page.getByTestId("tool-save").click());
  expect(saved.name).toBe("Untitled.prc025.json");
  // The file is the document, with the application that wrote it named in it.
  const written = JSON.parse(saved.text) as typeof project;
  expect(written.savedBy?.application).toBe("PRC-025 Loadability Studio");
  expect({ ...written, savedBy: null }).toEqual(project);
  const engine = await nodeEngine();
  const normalized = engine.normalizeProject(saved.text);
  expect(normalized).toEqual(written);
  expect(`${JSON.stringify(normalized, null, 2)}\n`).toBe(saved.text);
  expect(() => engine.evaluate(normalized)).not.toThrow();
  expect(engine.evaluate(normalized).summary).toEqual(evaluation!.summary);

  // Open it again in the application: the same document and the same picture.
  await page.getByTestId("tool-new").click();
  await expect(page.getByTestId("status-counts")).toHaveText("0 components, 0 wires");
  await chooseFile(page, () => page.getByTestId("tool-open").click(), { name: "plant.prc025.json", text: saved.text });
  await expect(page.getByTestId("status-counts")).toHaveText("11 components, 11 wires");
  expect(await getProject(page)).toEqual(written);
  await expect(page.locator('[data-testid^="node-"]')).toHaveCount(11);
  await expect(page.locator('[data-testid^="wire-"]')).toHaveCount(11);
  await expect(page.getByTestId("status-modified")).toHaveCount(0);
  await waitForEvaluation(page);
  await expect(page.getByTestId("engine-error")).toHaveCount(0);
  const resaved = await saveVia(page, () => page.keyboard.press("Control+s"));
  expect(resaved.text).toBe(saved.text);
});
