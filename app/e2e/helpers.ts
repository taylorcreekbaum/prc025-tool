// Shared helpers of the end-to-end tests. The tests drive the real interface
// (mouse and keyboard) and read the document back through `window.__prc025`.
import { readFile } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { expect, type Page } from "@playwright/test";
import type { Edge, Evaluation, ExampleProject, LoadedProject, Node, Project } from "../src/engine/bindings";
import type { ComponentType } from "../src/model/catalog";

export interface Point {
  x: number;
  y: number;
}

/**
 * Open the application. The File System Access API is removed so files go
 * through the download / file-input path, which the tests can observe.
 */
export async function openApp(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const pickers = window as unknown as Record<string, unknown>;
    delete pickers.showOpenFilePicker;
    delete pickers.showSaveFilePicker;
  });
  // File choosers are handed to the tests from the start. (Playwright switches
  // this on when the first listener is added; doing it only at the moment a
  // shortcut is pressed can lose the race against the key press.)
  page.on("filechooser", () => undefined);
  await page.goto("/");
  await expect(page.getByTestId("app-root")).toBeVisible();
  await expect(page.getByTestId("status-engine")).toContainText(/Engine \d/);
}

export function getProject(page: Page): Promise<Project> {
  return page.evaluate(() => window.__prc025!.getProject());
}

export function getEvaluation(page: Page): Promise<Evaluation | null> {
  return page.evaluate(() => window.__prc025!.getEvaluation());
}

export async function nodeByName(page: Page, name: string): Promise<Node> {
  const project = await getProject(page);
  const node = project.nodes.find((candidate) => candidate.name === name);
  if (!node) throw new Error(`No component named ${name}; have ${project.nodes.map((n) => n.name).join(", ")}`);
  return node;
}

export async function names(page: Page): Promise<string[]> {
  return (await getProject(page)).nodes.map((node) => node.name).sort();
}

/** Describe every wire as "NAME.port-NAME.port" (bus ports as "*"), sorted. */
export async function wires(page: Page): Promise<string[]> {
  const project = await getProject(page);
  const byId = new Map(project.nodes.map((node) => [node.id, node]));
  const end = (ref: Edge["from"]) => {
    const node = byId.get(ref.node);
    return `${node?.name ?? "?"}.${node?.component.type === "bus" ? "*" : ref.port}`;
  };
  return project.edges.map((edge) => `${end(edge.from)}-${end(edge.to)}`).sort();
}

/** Screen position of a diagram point, whatever the pan and zoom. */
export async function toScreen(page: Page, x: number, y: number): Promise<Point> {
  const box = await page.getByTestId("canvas").boundingBox();
  if (!box) throw new Error("The canvas is not visible.");
  const view = await page.locator(".react-flow__viewport").evaluate((element) => {
    const matrix = new DOMMatrixReadOnly(getComputedStyle(element).transform);
    return { x: matrix.e, y: matrix.f, zoom: matrix.a };
  });
  return { x: box.x + view.x + x * view.zoom, y: box.y + view.y + y * view.zoom };
}

/** Click a palette item, then click the diagram at (x, y). Returns the new node. */
export async function placeByClick(page: Page, type: ComponentType, x: number, y: number): Promise<Node> {
  const before = new Set((await getProject(page)).nodes.map((node) => node.id));
  await page.getByTestId(`palette-${type}`).click();
  await expect(page.getByTestId(`palette-${type}`)).toHaveAttribute("aria-pressed", "true");
  const point = await toScreen(page, x, y);
  await page.mouse.move(point.x, point.y);
  await page.mouse.click(point.x, point.y);
  return newNode(page, before);
}

/** Drag a palette item onto the diagram at (x, y). Returns the new node. */
export async function placeByDrag(page: Page, type: ComponentType, x: number, y: number): Promise<Node> {
  const before = new Set((await getProject(page)).nodes.map((node) => node.id));
  const canvas = page.getByTestId("canvas");
  const box = await canvas.boundingBox();
  const point = await toScreen(page, x, y);
  if (!box) throw new Error("The canvas is not visible.");
  await page
    .getByTestId(`palette-${type}`)
    .dragTo(canvas, { targetPosition: { x: point.x - box.x, y: point.y - box.y } });
  return newNode(page, before);
}

async function newNode(page: Page, before: Set<string>): Promise<Node> {
  await expect
    .poll(async () => (await getProject(page)).nodes.filter((node) => !before.has(node.id)).length)
    .toBe(1);
  const created = (await getProject(page)).nodes.find((node) => !before.has(node.id));
  if (!created) throw new Error("No component was placed.");
  return created;
}

/** Centre of a connection handle on screen. */
export async function portPoint(page: Page, nodeName: string, port: string): Promise<Point> {
  const node = await nodeByName(page, nodeName);
  const box = await page.getByTestId(`handle-${node.id}-${port}`).boundingBox();
  if (!box) throw new Error(`Handle ${nodeName}.${port} is not visible.`);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** A point on a bus bar, `along` diagram units from its first end. */
export async function busPoint(page: Page, busName: string, along: number): Promise<Point> {
  const node = await nodeByName(page, busName);
  const vertical = node.rotation === 90 || node.rotation === 270;
  return vertical ? toScreen(page, node.x + 10, node.y + along) : toScreen(page, node.x + along, node.y + 10);
}

/** Centre of a component symbol on screen. */
export async function nodePoint(page: Page, nodeName: string): Promise<Point> {
  const node = await nodeByName(page, nodeName);
  const box = await page.getByTestId(`node-${node.id}`).boundingBox();
  if (!box) throw new Error(`Component ${nodeName} is not visible.`);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/** Press, move in steps and release. `hold` runs while the button is still down. */
export async function drag(page: Page, from: Point, to: Point, hold?: () => Promise<void>): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  // A drag begins once the pointer has moved a little, as a hand does. (Mouse
  // events carry whole pixels, so the first step is three of them.)
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  await page.mouse.move(
    Math.round(from.x + ((to.x - from.x) / length) * 3),
    Math.round(from.y + ((to.y - from.y) / length) * 3),
  );
  await page.mouse.move(from.x + (to.x - from.x) / 3, from.y + (to.y - from.y) / 3, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 6 });
  if (hold) await hold();
  await page.mouse.up();
  // The canvas discards a click that arrives in the same instant as the end
  // of a drag (the drag library lifts that guard with a zero-delay timer). A
  // hand cannot click that soon, but a test can when the page is busy: wait
  // until the page has run its pending timers, so the next click counts.
  await page.evaluate(() => new Promise<void>((resolve) => window.setTimeout(resolve, 0)));
}

/** Draw a wire between two ports. */
export async function connectPorts(
  page: Page,
  from: [name: string, port: string],
  to: [name: string, port: string],
): Promise<void> {
  await drag(page, await portPoint(page, from[0], from[1]), await portPoint(page, to[0], to[1]));
}

/** Draw a wire from a port to a point of a bus bar. */
export async function connectToBus(
  page: Page,
  from: [name: string, port: string],
  busName: string,
  along: number,
): Promise<void> {
  await drag(page, await portPoint(page, from[0], from[1]), await busPoint(page, busName, along));
}

/** A point on a drawn wire, `fraction` of the way along it. */
export async function wirePoint(page: Page, edgeId: string, fraction = 0.5): Promise<Point> {
  return page
    .getByTestId(`wire-${edgeId}`)
    .locator("path.wire-path")
    .evaluate((element, at) => {
      const path = element as SVGPathElement;
      const point = path.getPointAtLength(path.getTotalLength() * at);
      const matrix = path.getScreenCTM();
      if (!matrix) throw new Error("The wire is not drawn.");
      return { x: point.x * matrix.a + matrix.e, y: point.y * matrix.d + matrix.f };
    }, fraction);
}

/** The whole of a drawn wire as points on screen, at most `spacing` screen pixels apart (one round trip). */
export async function wireTrace(page: Page, edgeId: string, spacing = 2): Promise<Point[]> {
  return page
    .getByTestId(`wire-${edgeId}`)
    .locator("path.wire-path")
    .evaluate((element, apart) => {
      const path = element as SVGPathElement;
      const matrix = path.getScreenCTM();
      if (!matrix) throw new Error("The wire is not drawn.");
      const total = path.getTotalLength();
      const count = Math.max(1, Math.ceil((total * matrix.a) / apart));
      const points: Array<{ x: number; y: number }> = [];
      for (let index = 0; index <= count; index++) {
        const point = path.getPointAtLength((total * index) / count);
        points.push({ x: point.x * matrix.a + matrix.e, y: point.y * matrix.d + matrix.f });
      }
      return points;
    }, spacing);
}

/** Corner points of a drawn wire, in diagram coordinates, from its first end to its second. */
export async function wirePoints(page: Page, edgeId: string): Promise<Array<[number, number]>> {
  const d = (await page.getByTestId(`wire-${edgeId}`).locator("path.wire-path").getAttribute("d")) ?? "";
  return [...d.matchAll(/(-?\d+(?:\.\d+)?)[ ,](-?\d+(?:\.\d+)?)/g)].map((match) => [Number(match[1]), Number(match[2])]);
}

export async function clickNode(page: Page, nodeName: string, modifiers?: Array<"Shift" | "Control">): Promise<void> {
  const point = await nodePoint(page, nodeName);
  for (const key of modifiers ?? []) await page.keyboard.down(key);
  await page.mouse.click(point.x, point.y);
  for (const key of modifiers ?? []) await page.keyboard.up(key);
}

export async function selectedNames(page: Page): Promise<string[]> {
  return page
    .locator('[data-testid^="node-"][data-selected="true"]')
    .evaluateAll((elements) => elements.map((element) => element.getAttribute("data-name") ?? "").sort());
}

/** Save with the given control and return the downloaded file. */
export async function saveVia(page: Page, trigger: () => Promise<void>): Promise<{ name: string; text: string }> {
  const [download] = await Promise.all([page.waitForEvent("download"), trigger()]);
  const path = await download.path();
  return { name: download.suggestedFilename(), text: await readFile(path, "utf8") };
}

/** Run an action that opens the file chooser and give it a file. */
export async function chooseFile(
  page: Page,
  trigger: () => Promise<void>,
  file: { name: string; text: string },
): Promise<void> {
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), trigger()]);
  await chooser.setFiles({ name: file.name, mimeType: "application/json", buffer: Buffer.from(file.text, "utf8") });
}

/** Wait until the engine has evaluated the current document. */
export async function waitForEvaluation(page: Page): Promise<void> {
  await expect(page.getByTestId("status-evaluating")).toHaveAttribute("data-active", "false");
  await expect.poll(async () => (await getEvaluation(page)) !== null).toBe(true);
}

/** The results panel takes canvas height; collapse it for tall diagrams. */
export async function collapseResults(page: Page): Promise<void> {
  const toggle = page.getByTestId("results-toggle");
  if ((await toggle.getAttribute("aria-expanded")) === "true") await toggle.click();
  await expect(page.getByTestId("results-body")).toHaveCount(0);
}

/** Answer the browser's own "leave this page?" prompt, which a modified document raises. */
export function acceptLeavePrompt(page: Page): void {
  page.on("dialog", (dialog) => void dialog.accept());
}

/** The calculation engine itself (the WebAssembly build the page uses), run in Node. */
export interface NodeEngine {
  /** Check and complete project file text; throws the engine message on a bad file. */
  normalizeProject(text: string): Project;
  /** Read project file text as the loader does: the project, the version it was migrated from, the warnings. */
  loadProject(text: string): LoadedProject;
  evaluate(project: Project): Evaluation;
  exampleProjects(): ExampleProject[];
  /** What the engine hands the interface at start, as `npm run engine-data` writes it for the unit tests. */
  engineData(): Record<string, unknown>;
}

interface WasmModule {
  initSync(input: { module: BufferSource }): unknown;
  normalize_project_json(text: string): string;
  load_project_json(text: string): string;
  evaluate_json(text: string): string;
  example_projects_json(): string;
  engine_version(): string;
  default_components_json(): string;
  new_project_json(): string;
  catalog_json(): string;
}

let nodeEnginePromise: Promise<NodeEngine> | null = null;

export function nodeEngine(): Promise<NodeEngine> {
  nodeEnginePromise ??= (async () => {
    const directory = fileURLToPath(new URL("../src/engine/wasm-pkg/", import.meta.url));
    const wasm = (await import(pathToFileURL(`${directory}prc025_wasm.js`).href)) as WasmModule;
    wasm.initSync({ module: await readFile(`${directory}prc025_wasm_bg.wasm`) });
    return {
      normalizeProject: (text) => JSON.parse(wasm.normalize_project_json(text)) as Project,
      loadProject: (text) => JSON.parse(wasm.load_project_json(text)) as LoadedProject,
      evaluate: (project) => JSON.parse(wasm.evaluate_json(JSON.stringify(project))) as Evaluation,
      exampleProjects: () => JSON.parse(wasm.example_projects_json()) as ExampleProject[],
      // The same keys, in the same order, as scripts/gen-engine-data.mjs writes.
      engineData: () => ({
        engineVersion: wasm.engine_version(),
        defaultComponents: JSON.parse(wasm.default_components_json()) as unknown,
        newProject: JSON.parse(wasm.new_project_json()) as unknown,
        emptyEvaluation: JSON.parse(wasm.evaluate_json(wasm.new_project_json())) as unknown,
        catalog: JSON.parse(wasm.catalog_json()) as unknown,
      }),
    };
  })();
  return nodeEnginePromise;
}
