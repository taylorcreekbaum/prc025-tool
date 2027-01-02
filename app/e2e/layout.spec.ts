// Small windows and exact zoom: what must stay visible, and what must stay sharp.
import { expect, test, type Page } from "@playwright/test";
import type { Node, ProtectionElement } from "../src/engine/bindings";
import { nodeByName, nodePoint, openApp, placeByClick, getProject, names } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

const viewport = (page: Page) =>
  page.locator(".react-flow__viewport").evaluate((element) => {
    const matrix = new DOMMatrixReadOnly(getComputedStyle(element).transform);
    return { x: matrix.e, y: matrix.f, zoom: matrix.a };
  });

for (const size of [
  { width: 1280, height: 720 },
  { width: 1024, height: 640 },
]) {
  test(`at ${size.width}x${size.height} the whole palette is on screen and the results leave room for the diagram`, async ({ page }) => {
    await page.setViewportSize(size);
    await expect(page.getByTestId("results-body")).toBeVisible();

    // Every palette item, down to the relay, without scrolling.
    const items = page.locator('[data-testid^="palette-"]');
    await expect(items).toHaveCount(13);
    for (const item of await items.all()) await expect(item).toBeInViewport({ ratio: 1 });
    const scrolls = await page
      .getByTestId("palette")
      .evaluate((palette) =>
        [palette, ...palette.querySelectorAll("*")].some((element) => element.scrollHeight > element.clientHeight + 1 && getComputedStyle(element).overflowY !== "visible"),
      );
    expect(scrolls).toBe(false);

    // The results panel dragged as far up as it goes takes at most half of the window.
    const grip = (await page.getByTestId("results-resizer").boundingBox())!;
    await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
    await page.mouse.down();
    await page.mouse.move(grip.x + grip.width / 2, 0, { steps: 6 });
    await page.mouse.up();
    const panel = (await page.getByTestId("results-panel").boundingBox())!;
    expect(panel.height).toBeLessThanOrEqual(size.height / 2 + 1);
    expect(panel.height).toBeGreaterThan(size.height / 2 - 60);
    const canvas = (await page.getByTestId("canvas").boundingBox())!;
    expect(canvas.height).toBeGreaterThan(size.height * 0.3);
    // The keyboard does not take it further either.
    await page.getByTestId("results-resizer").focus();
    for (let step = 0; step < 30; step++) await page.keyboard.press("ArrowUp");
    expect((await page.getByTestId("results-panel").boundingBox())!.height).toBeLessThanOrEqual(size.height / 2 + 1);
    // The palette is still complete next to the tall panel.
    for (const item of await items.all()) await expect(item).toBeInViewport({ ratio: 1 });
  });
}

test("at 100 % the diagram sits on whole pixels", async ({ page }) => {
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 310, 200);
  await placeByClick(page, "transformer2W", 530, 330);

  // Fit leaves an arbitrary zoom and offset; back to 100 % from there.
  await page.getByTestId("tool-fit").click();
  await expect.poll(async () => (await viewport(page)).zoom).not.toBe(1);
  await page.getByTestId("tool-zoom-reset").click();
  await expect.poll(async () => (await viewport(page)).zoom).toBe(1);
  let view = await viewport(page);
  expect([view.x, view.y]).toEqual([Math.round(view.x), Math.round(view.y)]);

  // After zooming with the wheel about an arbitrary point, too.
  const point = await nodePoint(page, "BUS1");
  await page.mouse.move(point.x + 37.5, point.y + 21.5);
  await page.mouse.wheel(0, -240);
  await expect.poll(async () => (await viewport(page)).zoom).not.toBe(1);
  await page.getByTestId("tool-zoom-reset").click();
  await expect.poll(async () => (await viewport(page)).zoom).toBe(1);
  view = await viewport(page);
  expect([view.x, view.y]).toEqual([Math.round(view.x), Math.round(view.y)]);
  // Nothing in the document changed.
  expect((await nodeByName(page, "BUS1")).x).toBe((await getProject(page)).nodes[1]!.x);
  expect(await names(page)).toEqual(["BUS1", "GRID1", "T1"]);
});

test("symbol text reads at 100 %: relay numbers, a long maker name and the reactive devices", async ({ page }) => {
  await page.getByTestId("results-toggle").click();
  const relay = await placeByClick(page, "relay", 300, 200);
  const device = await placeByClick(page, "reactiveDevice", 300, 400);
  if (relay.component.type !== "relay" || device.component.type !== "reactiveDevice") throw new Error("unexpected kinds");
  const relayComponent = relay.component;
  const deviceComponent = device.component;
  const base = await getProject(page);

  // New elements as the engine makes them: its templates, with ids of their own.
  const templates = (await page.evaluate(() => window.__prc025!.catalog()))!.elementTemplates;
  const made = (id: string, template: string): ProtectionElement => ({
    ...templates.find((candidate) => candidate.id === template)!.element,
    id,
  });
  const kinds = ["instantaneous", "timeOvercurrent", "voltageRestrained"] as const;
  const relays: Node[] = [1, 2, 3].map((count) => ({
    ...relay,
    id: `n_relay_${count}`,
    name: `R${count}`,
    x: 200 + count * 260,
    y: 100,
    component: {
      ...relayComponent,
      manufacturer: count === 3 ? "Schweitzer Engineering Laboratories" : "SEL",
      model: count === 3 ? "SEL-700G1+" : "300G",
      elements: kinds.slice(0, count).map((kind, index) => made(`el_${count}_${index}`, kind)),
    },
  }));
  // A label of more than three characters alone in the circle.
  const long: Node = {
    ...relay,
    id: "n_relay_long",
    name: "R4",
    x: 200,
    y: 100,
    component: { ...relayComponent, elements: [made("el_long", "voltageRestrained")] },
  };
  const devices: Node[] = (["svc", "statcom"] as const).flatMap((kind, column) =>
    ([0, 90, 180, 270] as const).map((rotation, row) => ({
      ...device,
      id: `n_device_${kind}_${rotation}`,
      name: `C-${kind}-${rotation}`,
      x: 300 + column * 300,
      y: 240 + row * 120,
      rotation,
      component: { ...deviceComponent, kind },
    })),
  );
  await page.evaluate((project) => window.__prc025!.loadProject(project), { ...base, nodes: [...relays, long, ...devices] });
  await page.getByTestId("tool-zoom-reset").click();
  await page.mouse.move(5, 5);

  const symbolText = (id: string) =>
    page.getByTestId(`node-${id}`).evaluate((node) => {
      const texts = [...node.querySelectorAll("text.sym-text")] as SVGTextElement[];
      const outline = node.querySelector("svg circle, svg rect")!.getBoundingClientRect();
      return {
        lines: texts.map((text) => text.textContent ?? ""),
        sizes: texts.map((text) => Number.parseFloat(getComputedStyle(text).fontSize)),
        // How far the text stays inside the outline it is written in (negative: it sticks out).
        margin: Math.min(
          ...texts.flatMap((text) => {
            const box = text.getBoundingClientRect();
            return [box.left - outline.left, outline.right - box.right, box.top - outline.top, outline.bottom - box.bottom];
          }),
        ),
      };
    });
  const tagLines = (id: string) =>
    page.getByTestId(`node-${id}`).evaluate((node) =>
      [...node.querySelectorAll(".cnode-name, .cnode-summary")].map((line) => ({
        text: line.textContent ?? "",
        width: line.getBoundingClientRect().width,
      })),
    );

  // One or two device numbers are written in the circle, large enough to read.
  const one = await symbolText("n_relay_1");
  expect(one.lines).toEqual(["50"]);
  const two = await symbolText("n_relay_2");
  expect(two.lines).toEqual(["50", "51"]);
  expect(Math.min(...one.sizes, ...two.sizes)).toBeGreaterThanOrEqual(10);
  expect(Math.min(one.margin, two.margin)).toBeGreaterThanOrEqual(1);
  expect((await tagLines("n_relay_2")).map((line) => line.text)).toEqual(["R2", "SEL  300G", "2 elements"]);
  // A longer label is written smaller and still inside the circle.
  const longer = await symbolText("n_relay_long");
  expect(longer.lines).toEqual(["51V-R"]);
  expect(Math.min(...longer.sizes)).toBeGreaterThanOrEqual(9);
  expect(longer.margin).toBeGreaterThanOrEqual(1);

  // From three on the circle says "multifunction" and every number is listed beside it.
  const three = await symbolText("n_relay_3");
  expect(three.lines).toEqual(["11"]);
  expect(Math.min(...three.sizes)).toBeGreaterThanOrEqual(10);
  const tag = await tagLines("n_relay_3");
  expect(tag[1]!.text).toBe("50 51 51V-R");
  // The long maker line is cut at the limit, with the model still in view; the tooltip has it in full.
  expect(tag[2]!.text).toBe("SEL-700G1+  Schweitzer Engineering Laboratories");
  expect(Math.max(...tag.map((line) => line.width))).toBeLessThanOrEqual(180.5);
  await expect(page.getByTestId("node-n_relay_3")).toHaveAttribute("title", /SEL-700G1\+ {2}Schweitzer Engineering Laboratories/);

  // SVC and STATCOM: the text stays clear of its box however the symbol is turned.
  for (const node of devices) {
    const text = await symbolText(node.id);
    expect(text.lines.join(""), node.name).toBe(node.name.includes("svc") ? "SVC" : "STATCOM");
    expect(text.margin, node.name).toBeGreaterThanOrEqual(2);
  }

  // A name tag with more lines than its symbol is high (four beside a relay)
  // keeps every line at full height: none is squeezed and cut at the foot.
  const heights = await page
    .getByTestId("node-n_relay_3")
    .evaluate((node) => [...node.querySelectorAll(".cnode-name, .cnode-summary")].map((line) => line.getBoundingClientRect().height));
  expect(heights).toHaveLength(4);
  expect(Math.min(...heights)).toBeGreaterThanOrEqual(13);
});

test("name tags keep their line height beside a bus, and the trip unit mark keeps off the name tag", async ({ page }) => {
  await page.getByTestId("results-toggle").click();
  const bus = await placeByClick(page, "bus", 400, 100);
  const breaker = await placeByClick(page, "breaker", 300, 300);
  if (bus.component.type !== "bus" || breaker.component.type !== "breaker") throw new Error("unexpected kinds");
  const withTripUnit = await page.evaluate(
    (component) => window.__prc025!.completeComponent({ ...component, tripUnit: {} }),
    breaker.component,
  );
  const base = await getProject(page);
  const breakers: Node[] = ([0, 90, 180, 270] as const).map((rotation, index) => ({
    ...breaker,
    id: `n_breaker_${rotation}`,
    name: `52-${rotation}`,
    x: 300 + index * 200,
    y: 300,
    rotation,
    component: withTripUnit,
  }));
  const named: Node = { ...bus, name: "Switchyard bus", component: { ...bus.component, nominalKv: 345 } };
  await page.evaluate((project) => window.__prc025!.loadProject(project), { ...base, nodes: [named, ...breakers] });
  await page.getByTestId("tool-zoom-reset").click();
  await page.mouse.move(5, 5);

  // Two lines beside a bar that is lower than two lines: both at full height.
  const busLines = await page
    .getByTestId(`node-${bus.id}`)
    .evaluate((node) =>
      [...node.querySelectorAll(".cnode-name, .cnode-summary")].map((line) => ({
        text: line.textContent ?? "",
        height: line.getBoundingClientRect().height,
      })),
    );
  expect(busLines.map((line) => line.text)).toEqual(["Switchyard bus", "345 kV"]);
  expect(Math.min(...busLines.map((line) => line.height))).toBeGreaterThanOrEqual(13);

  // However the breaker is turned, "TU" is drawn clear of the text of its name tag.
  for (const node of breakers) {
    const overlaps = await page.getByTestId(`node-${node.id}`).evaluate((element) => {
      const mark = [...element.querySelectorAll("text.sym-text")].find((text) => text.textContent === "TU");
      if (!mark) return ["no TU mark"];
      const box = mark.getBoundingClientRect();
      return [...element.querySelectorAll(".cnode-name, .cnode-summary")]
        .filter((line) => {
          const range = document.createRange();
          range.selectNodeContents(line);
          const text = range.getBoundingClientRect();
          return box.left < text.right && box.right > text.left && box.top < text.bottom && box.bottom > text.top;
        })
        .map((line) => line.textContent ?? "");
    });
    expect(overlaps, node.name).toEqual([]);
  }
});
