// Helpers of the tests of the component dialogs. A test fills a dialog as a
// user does (clicks, typing, lists), saves the project, reads the file
// through the engine's loader and looks for every entered value at the path
// of its field.
//
// `Form.fillRest` enters something into every field the dialog shows and has
// not been given yet, so a field added to a dialog is tested without a line
// here; `uncovered` then names every value of the stored component that no
// field of the screen entered.
import { expect, type Locator, type Page } from "@playwright/test";
import type { FieldSpec, Node, Project, ProtectionElement } from "../src/engine/bindings";
import { nodeEngine, nodePoint, saveVia } from "./helpers";

export async function fieldSpecs(): Promise<FieldSpec[]> {
  const data = (await nodeEngine()).engineData() as { catalog: { fields: FieldSpec[] } };
  return data.catalog.fields;
}

/** A path with the positions of its lists left open, as the engine's catalogue writes it. */
export const generic = (path: string) => path.replace(/\[\d+\]/g, "[]");

/** The engine's description of a numeric field, as the dialogs look it up. */
export function specFor(specs: readonly FieldSpec[], scope: string, kind: string, path: string): FieldSpec | null {
  const wanted = generic(path);
  return (
    specs.find((spec) => spec.scope === scope && spec.kind === kind && spec.path === wanted) ??
    specs.find((spec) => spec.scope === scope && spec.kind === "" && spec.path === wanted) ??
    null
  );
}

/** A number inside the usual range of a field (or its hard range), different from field to field. */
export function numberFor(spec: FieldSpec | null, index: number, integer: boolean): number {
  const low = spec?.usualMin ?? spec?.min ?? 1;
  const high = spec?.usualMax ?? spec?.max ?? low + 100;
  const fraction = 0.2 + ((index * 37) % 60) / 100;
  let value = Number((low + (high - low) * fraction).toPrecision(3));
  if (integer) value = Math.max(Math.ceil(low), Math.round(value));
  if (value <= low || value >= high) value = integer ? Math.ceil((low + high) / 2) : (low + high) / 2;
  return value;
}

/** The value at a field path such as `component.inputs[0].config.ctPrimaryA`. */
export function at(root: unknown, path: string): unknown {
  let value = root;
  for (const key of path.replace(/\[(\d+)\]/g, ".$1").split(".")) {
    if (value === null || typeof value !== "object") return undefined;
    value = (value as Record<string, unknown>)[key];
  }
  return value;
}

/** The path of every single value of a stored object (an empty list counts as one). */
export function leaves(value: unknown, path = "", out: string[] = []): string[] {
  if (Array.isArray(value)) {
    if (value.length === 0) out.push(path);
    value.forEach((item, index) => leaves(item, `${path}[${index}]`, out));
  } else if (value !== null && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) leaves(item, path === "" ? key : `${path}.${key}`, out);
  } else {
    out.push(path);
  }
  return out;
}

/**
 * The values of stored objects that no field entered: a value is entered
 * when a field of the screen has its path, holds it (a list, a part) or
 * lies inside it (a part that was not entered in one object and was in another).
 */
export function uncovered(stored: readonly unknown[], fields: Iterable<string>, apart: readonly string[] = []): string[] {
  const entered = [...new Set([...fields].map(generic)), ...apart];
  const within = (inner: string, outer: string) => inner === outer || inner.startsWith(`${outer}.`) || inner.startsWith(`${outer}[`);
  const all = new Set(stored.flatMap((object) => leaves(object).map(generic)));
  return [...all].filter((leaf) => !entered.some((field) => within(leaf, field) || within(field, leaf))).sort();
}

interface Found {
  path: string;
  tag: string;
  type: string;
  number: boolean;
  integer: boolean;
  checked: boolean;
  value: string;
  options: string[];
}

/** The fields of a dialog, or of the editor of one protective element. */
export class Form {
  /** What the file must hold at a path after OK. */
  readonly entered = new Map<string, unknown>();
  /** Every field that was given something. */
  readonly handled = new Set<string>();
  /** Lists that offered nothing to select. */
  readonly nothingToSelect: string[] = [];
  private count = 0;

  constructor(
    readonly page: Page,
    readonly root: Locator,
    private readonly scope: "node" | "element",
    private readonly kind: string,
    private readonly specs: readonly FieldSpec[],
    /** What the file holds for a selection, where it is not the text of the selection. */
    private readonly stored: Record<string, (selected: string) => unknown> = {},
  ) {}

  control(path: string): Locator {
    // The fields of an element stand inside the dialog of its device; they are not fields of the device.
    const apart = this.scope === "node" ? ":not([data-element] *)" : "";
    return this.root.locator(`:is(input, select, textarea)[data-field="${path}"]${apart}`);
  }

  /** Show the tab and the part a control stands on, as a user would before using it. */
  private async reveal(control: Locator): Promise<void> {
    await expect(control).toHaveCount(1);
    const tabs = await control.evaluate((element) => {
      const ids: string[] = [];
      for (let parent = element.parentElement; parent; parent = parent.parentElement) {
        if (parent.hidden && parent.getAttribute("role") === "tabpanel") ids.unshift(parent.getAttribute("aria-labelledby") ?? "");
      }
      return ids;
    });
    for (const id of tabs) await this.page.locator(`[id="${id}"]`).click();
  }

  /** Bring a field into view: its tab and its part. */
  async show(path: string): Promise<Locator> {
    const control = this.control(path);
    await this.reveal(control);
    return control;
  }

  private valueOf(path: string, selected: string): unknown {
    const special = this.stored[generic(path)];
    if (special) return special(selected);
    if (selected === "") return null;
    return specFor(this.specs, this.scope, this.kind, path) ? Number(selected) : selected;
  }

  /** Select an entry of a list. `expect` says what the file holds for it where that is not the entry at the path. */
  async select(path: string, value: string, expect?: Record<string, unknown>): Promise<void> {
    const control = this.control(path);
    await this.reveal(control);
    await control.selectOption(value);
    this.handled.add(path);
    if (expect === undefined) this.entered.set(path, this.valueOf(path, value));
    else for (const [at, stored] of Object.entries(expect)) this.expect(at, stored);
  }

  /** Leave a list as it is and expect its entry in the file. */
  async keep(path: string): Promise<string> {
    const control = this.control(path);
    await this.reveal(control);
    const value = await control.inputValue();
    this.handled.add(path);
    this.entered.set(path, this.valueOf(path, value));
    return value;
  }

  async type(path: string, text: string, stored: unknown = text): Promise<void> {
    const control = this.control(path);
    await this.reveal(control);
    await control.fill(text);
    this.handled.add(path);
    this.entered.set(path, stored);
  }

  /** Tick or clear a box that has no path of its own (a part that is entered, a member of a list). */
  async check(testId: string, on = true): Promise<void> {
    const box = this.root.getByTestId(testId);
    await this.reveal(box);
    await box.setChecked(on);
  }

  async click(testId: string, times = 1): Promise<void> {
    const button = this.root.getByTestId(testId);
    await this.reveal(button);
    for (let n = 0; n < times; n++) await button.click();
  }

  /** What the file must hold at a path that several controls enter together. */
  expect(path: string, stored: unknown): void {
    this.handled.add(path);
    this.entered.set(path, stored);
  }

  /** A control that enters a whole part; the fields of the part say what the file holds. */
  done(path: string): void {
    this.handled.add(path);
  }

  private find(): Promise<Found[]> {
    return this.root.evaluate(
      (root, nodeScope) =>
        Array.from(root.querySelectorAll<HTMLInputElement>("input[data-field], select[data-field], textarea[data-field]"))
          .filter((element) => !nodeScope || element.closest("[data-element]") === null)
          .map((element) => ({
            path: element.dataset.field ?? "",
            tag: element.tagName,
            type: element.type,
            number: element.classList.contains("input-number"),
            integer: element.inputMode === "numeric",
            checked: element.checked === true,
            value: element.value,
            options: element.tagName === "SELECT" ? Array.from((element as unknown as HTMLSelectElement).options).map((option) => option.value) : [],
          })),
      this.scope === "node",
    );
  }

  /**
   * Enter something into every field that has not been given anything:
   * lists and boxes first, one at a time, because a selection can bring
   * further fields; then every number and text.
   */
  async fillRest(): Promise<void> {
    for (let round = 0; round < 120; round++) {
      const todo = (await this.find()).filter((field) => !this.handled.has(field.path));
      if (todo.length === 0) return;
      const choices = todo.filter((field) => field.tag === "SELECT" || field.type === "checkbox");
      for (const field of choices.length > 0 ? choices.slice(0, 1) : todo) {
        const control = this.control(field.path);
        await this.reveal(control);
        this.handled.add(field.path);
        const index = this.count++;
        if (field.tag === "SELECT") {
          const others = field.options.filter((option) => option !== "" && option !== field.value);
          const pick = others[others.length - 1];
          if (pick === undefined) {
            if (field.value === "") this.nothingToSelect.push(field.path);
            else this.entered.set(field.path, this.valueOf(field.path, field.value));
            continue;
          }
          await control.selectOption(pick);
          this.entered.set(field.path, this.valueOf(field.path, pick));
        } else if (field.type === "checkbox") {
          await control.setChecked(!field.checked);
          this.entered.set(field.path, !field.checked);
        } else if (field.number) {
          const value = numberFor(specFor(this.specs, this.scope, this.kind, field.path), index, field.integer);
          await control.fill(String(value));
          this.entered.set(field.path, value);
        } else {
          const text = /date$/i.test(field.path) ? `2026-11-${10 + (index % 18)}` : `Text ${index} for ${field.path}`;
          await control.fill(text);
          this.entered.set(field.path, text);
        }
      }
    }
    throw new Error("The dialog keeps showing fields that have not been filled.");
  }

  /** Compare what was entered with a stored component or element. */
  verify(stored: unknown, what: string): void {
    expect(this.entered.size, `${what}: fields entered`).toBeGreaterThan(0);
    for (const [path, value] of this.entered) expect.soft(at(stored, path), `${what}: ${path}`).toEqual(value);
  }
}

export const dialog = (page: Page) => page.getByTestId("component-dialog");

/** Open the dialog of a component: with a double click on its symbol, or with Enter on the selected symbol. */
export async function openProperties(page: Page, node: Node, how: "doubleClick" | "keyboard"): Promise<void> {
  const point = await nodePoint(page, node.name);
  if (how === "doubleClick") {
    await page.mouse.dblclick(point.x, point.y);
  } else {
    await page.mouse.click(point.x, point.y);
    await page.keyboard.press("Enter");
  }
  await expect(dialog(page)).toBeVisible();
}

/** Close the dialog with OK; no entry may be refused. */
export async function confirm(page: Page): Promise<void> {
  await expect(page.getByTestId("component-dialog-invalid")).toHaveCount(0);
  await page.getByTestId("component-dialog-ok").click();
  await expect(dialog(page)).toHaveCount(0);
}

/** Save the project and read the file back through the engine's loader. */
export async function storedProject(page: Page): Promise<Project> {
  const saved = await saveVia(page, () => page.keyboard.press("Control+s"));
  const loaded = (await nodeEngine()).loadProject(saved.text);
  return loaded.project;
}

export function storedNode(project: Project, id: string): Node {
  const node = project.nodes.find((candidate) => candidate.id === id);
  if (!node) throw new Error(`The file has no component ${id}.`);
  return node;
}

export function storedElement(project: Project, nodeId: string, elementId: string): ProtectionElement {
  const component = storedNode(project, nodeId).component;
  const elements = component.type === "relay" ? component.elements : component.type === "breaker" ? (component.tripUnit?.elements ?? []) : [];
  const element = elements.find((candidate) => candidate.id === elementId);
  if (!element) throw new Error(`The file has no element ${elementId}.`);
  return element;
}

/** Add an element of a template of the engine to the open dialog; gives the editor of the new element and its id. */
export async function addElement(page: Page, templateId: string): Promise<{ editor: Locator; id: string }> {
  await page.getByTestId("component-dialog-tab-elements").click();
  await page.getByTestId("element-template").selectOption(templateId);
  await page.getByTestId("element-add").click();
  const editor = page.getByTestId("element-editor");
  await expect(editor).toBeVisible();
  const id = await editor.getAttribute("data-element");
  if (!id) throw new Error("The new element has no id.");
  return { editor, id };
}
