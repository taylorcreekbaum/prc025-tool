// The dialog of every kind of component: every field is filled through the
// screen, the project is saved, the file is read back through the engine's
// loader and every value is found at the path of its field. A value outside
// the hard range is refused with the engine's text; one outside the usual
// range is cautioned and stored.
import { expect, test, type Page } from "@playwright/test";
import type { DiagnosticInfo, FieldSpec, Node } from "../src/engine/bindings";
import type { ComponentType } from "../src/model/catalog";
import { confirm, dialog, fieldSpecs, Form, openProperties, specFor, storedNode, storedProject, uncovered } from "./dialog-helpers";
import { nodeEngine, openApp, placeByClick } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

interface Scenario {
  name: string;
  /** What is selected before the rest is filled; `unit` is a generating unit of the project. */
  steps?(form: Form, unit: Node): Promise<void>;
}

const all: Scenario[] = [{ name: "every field" }];

/** The impedance of a transformer entered in one of its three forms. */
const impedance = (form: Form, path: string, entry: string, resistance?: string) =>
  (async () => {
    await form.select(`${path}.entry.type`, entry);
    if (resistance !== undefined) {
      await form.select(`${path}.entry.resistance`, resistance, { [`${path}.entry.resistance.type`]: resistance });
    }
  })();

const SCENARIOS: Record<ComponentType, Scenario[]> = {
  bus: all,
  grid: all,
  syncGenerator: [{ name: "with a field-forcing result", steps: (form) => form.check("field-forcing-entered") }],
  asyncResource: [
    {
      name: "with a capability curve",
      steps: async (form) => {
        await form.check("capability-curve-entered");
        await form.click("points-component.capabilityCurve.points-add", 2);
      },
    },
  ],
  reactiveDevice: all,
  load: all,
  transformer2W: [
    {
      name: "R and X, both tap changers",
      steps: async (form) => {
        await form.select("component.detc.type", "hv", { "component.detc.type": "fitted", "component.detc.winding": "hv" });
        await form.select("component.ltc.winding", "lv");
        await impedance(form, "component.impedance", "rAndX");
      },
    },
    {
      name: "Z and X/R, no DETC",
      steps: async (form) => {
        await form.select("component.detc.type", "notFitted", { "component.detc.type": "notFitted" });
        await impedance(form, "component.impedance", "zAndXOverR");
      },
    },
    {
      name: "Z only with the typical X/R, a unit auxiliary transformer",
      steps: async (form, unit) => {
        await form.select("component.role", "uat");
        await impedance(form, "component.impedance", "zOnly", "typicalXOverR");
        await form.check(`associated-unit-${unit.id}`);
        form.expect("component.associatedUnits", [unit.id]);
        await form.check("uat-measurement-entered");
      },
    },
    { name: "Z only as a pure reactance", steps: (form) => impedance(form, "component.impedance", "zOnly", "pureReactance") },
  ],
  transformer3W: [
    {
      name: "the three impedances in the three forms",
      steps: async (form) => {
        await form.select("component.detc.type", "w1", { "component.detc.type": "fitted", "component.detc.winding": "w1" });
        await form.select("component.ltc.winding", "w2");
        await impedance(form, "component.z12", "rAndX");
        await impedance(form, "component.z13", "zAndXOverR");
        await impedance(form, "component.z23", "zOnly", "typicalXOverR");
      },
    },
    {
      name: "a unit auxiliary transformer",
      steps: async (form, unit) => {
        await form.select("component.role", "uat");
        await form.check(`associated-unit-${unit.id}`);
        form.expect("component.associatedUnits", [unit.id]);
        await form.check("uat-measurement-entered");
        await impedance(form, "component.z12", "zOnly", "pureReactance");
        await impedance(form, "component.z13", "zOnly", "pureReactance");
        await impedance(form, "component.z23", "zOnly", "pureReactance");
      },
    },
  ],
  line: all,
  breaker: [{ name: "with a trip unit", steps: (form) => form.check("trip-unit-entered") }],
  ct: all,
  vt: all,
  relay: [
    {
      name: "with two inputs added",
      steps: async (form) => {
        await form.click("input-add-current");
        await form.click("input-add-voltage");
      },
    },
  ],
};

/** Values no field of a component dialog enters: what the diagram holds, and what has a test of its own. */
const APART = [
  "id",
  "x",
  "y",
  "size",
  "component.type",
  // The terminals of a relay are named when they are added; the kind of an input is fixed.
  "component.inputs[].id",
  "component.inputs[].config.type",
  // The protective elements: element-dialogs.spec.ts.
  "component.elements",
  "component.tripUnit.elements",
];

/** The file holds the angle of the symbol as a number. */
const STORED = {
  rotation: (selected: string) => Number(selected),
  // One list says whether a DETC is fitted and on which winding.
  "component.detc.type": (selected: string) => (selected === "notFitted" ? "notFitted" : "fitted"),
};

/**
 * On the first number of the dialog that has a hard range and a usual
 * range: a value outside the hard range is refused with the engine's text
 * and blocks OK; one outside the usual range only is cautioned with the
 * engine's text and does not block.
 */
async function checkRanges(page: Page, form: Form, kind: ComponentType, specs: readonly FieldSpec[], texts: readonly DiagnosticInfo[]): Promise<boolean> {
  const text = (code: string) => texts.find((entry) => entry.code === code)?.when ?? `no text for ${code}`;
  const paths = await dialog(page)
    .locator("input.input-number[data-field]")
    .evaluateAll((inputs) => inputs.filter((input) => input.closest("[data-element]") === null).map((input) => (input as HTMLElement).dataset.field ?? ""));
  for (const path of paths) {
    const spec = specFor(specs, "node", kind, path);
    if (!spec || spec.min === null || spec.usualMin === null || spec.usualMin <= spec.min) continue;
    const input = await form.show(path);
    const row = input.locator("xpath=ancestor::*[contains(@class, 'field-row')][1]");
    const ok = page.getByTestId("component-dialog-ok");

    // Below the hard limit (or on it, where the limit itself is not allowed).
    await input.fill(String(spec.minInclusive ? spec.min - Math.abs(spec.min) - 1 : spec.min));
    await expect(row.locator(".field-error")).toContainText(text("value-out-of-range"));
    await expect(input).toHaveAttribute("aria-invalid", "true");
    await expect(ok).toBeDisabled();

    // Between the hard limit and the usual range.
    await input.fill(String((spec.min + spec.usualMin) / 2));
    await expect(row.locator(".field-error")).toHaveCount(0);
    await expect(row.locator(".field-warning")).toContainText(text("value-unusual"));
    await expect(ok).toBeEnabled();
    return true;
  }
  return false;
}

for (const kind of Object.keys(SCENARIOS) as ComponentType[]) {
  test(`${kind}: every field is stored at its path; ranges are the engine's`, async ({ page }) => {
    test.setTimeout(90_000);
    const specs = await fieldSpecs();
    const texts = ((await nodeEngine()).engineData() as { catalog: { diagnostics: DiagnosticInfo[] } }).catalog.diagnostics;
    const unit = await placeByClick(page, "syncGenerator", 160, 420);
    const forms: Array<{ form: Form; id: string; name: string }> = [];
    let rangesChecked = false;

    for (const [index, scenario] of SCENARIOS[kind].entries()) {
      await test.step(scenario.name, async () => {
        const node = await placeByClick(page, kind, 180 + index * 200, 160);
        await page.keyboard.press("Escape");
        await openProperties(page, node, index % 2 === 0 ? "doubleClick" : "keyboard");
        const form = new Form(page, dialog(page), "node", kind, specs, STORED);
        await form.type("name", `${node.name}-${index}`);
        rangesChecked ||= await checkRanges(page, form, kind, specs, texts);
        await scenario.steps?.(form, unit);
        await form.fillRest();
        await confirm(page);
        forms.push({ form, id: node.id, name: scenario.name });
      });
    }

    const project = await storedProject(page);
    const stored = forms.map(({ form, id, name }) => {
      const node = storedNode(project, id);
      form.verify(node, name);
      return node;
    });
    // Every value the file holds for the component was entered through a field of its dialog.
    expect(
      uncovered(
        stored,
        forms.flatMap(({ form }) => [...form.handled]),
        APART,
      ),
    ).toEqual([]);
    // Only a list whose entries come from a result of the engine may have had nothing to select.
    expect(forms.flatMap(({ form }) => form.nothingToSelect).filter((path) => !path.endsWith(".configurationId"))).toEqual([]);
    // A kind whose fields have a hard range and a usual range has had them tried.
    const ranged = specs.some((spec) => spec.scope === "node" && spec.kind === kind && spec.min !== null && spec.usualMin !== null && spec.usualMin > spec.min);
    expect(rangesChecked).toBe(ranged);
  });
}
