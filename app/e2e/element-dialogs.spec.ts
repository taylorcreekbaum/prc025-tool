// The editor of every type of protective element: every field is filled
// through the screen inside the dialog of the relay (or of the breaker with
// a trip unit), the project is saved, the file is read back through the
// engine's loader and every value is found at the path of its field.
import { expect, test, type Page } from "@playwright/test";
import type { ElementFunction, Node, OverrideKind } from "../src/engine/bindings";
import { addElement, confirm, dialog, fieldSpecs, Form, openProperties, storedElement, storedProject, uncovered } from "./dialog-helpers";
import { openApp, placeByClick } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

interface Scenario {
  name: string;
  /** The template of the engine the element is added from. */
  template: string;
  /** In the open dialog, before the element is added. */
  before?(page: Page): Promise<void>;
  steps(form: Form, unit: Node): Promise<void>;
}

/** The parts every element can carry beside its settings. */
async function parts(
  form: Form,
  unit: Node,
  options: { relay: boolean; override: OverrideKind; exclusion: string; tolerance?: "percent" | "band" },
): Promise<void> {
  if (options.relay) await form.check("delta-conversion-entered");
  await form.click("simulation-add");
  await form.select("exclusion.exclusion", options.exclusion);
  await form.select("elementOverride.kind", options.override);
  if (options.override === "calculation") {
    await form.check("override-units-entered");
    await form.check(`override-unit-${unit.id}`);
    form.expect("elementOverride.unitsBehind", [unit.id]);
    await form.check("override-load-entered");
    form.done("elementOverride.load");
  }
  if (options.tolerance) await form.select("pickupTolerance.type", options.tolerance);
}

/** An overcurrent element keeps the kind of its template. */
const overcurrent = async (form: Form, family: string) => {
  await form.keep("function.kind");
  await form.select("function.curve.family", family);
};

interface Group {
  device: "relay" | "breaker";
  kind: ElementFunction["type"];
  /** Values of the element that its editor does not enter on this device. */
  apart: string[];
  scenarios: Scenario[];
}

const GROUPS: Record<string, Group> = {
  "distance element of a relay": {
    device: "relay",
    kind: "distance",
    // The tolerances are read with a time curve (rules, section 14.2); a distance element has none.
    apart: ["pickupTolerance", "timeTolerance"],
    scenarios: [
      {
        name: "mho with blinders and a load encroachment arc, a second current input",
        template: "distance",
        before: async (page) => {
          await page.getByTestId("component-dialog-tab-inputs").click();
          await page.getByTestId("input-add-current").click();
        },
        steps: async (form, unit) => {
          await form.select("function.shape", "mho");
          await form.check("blinders-entered");
          await form.select("function.loadEncroachment.type", "impedanceArc");
          await form.check("current-input-i2");
          form.expect("currentInputs", ["i", "i2"]);
          await parts(form, unit, { relay: true, override: "calculation", exclusion: "e1" });
        },
      },
      {
        name: "lens with a resistive load encroachment, stated as not subject",
        template: "distance",
        steps: async (form, unit) => {
          await form.select("function.shape", "lens");
          await form.select("function.loadEncroachment.type", "resistiveReach");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "notSubject", exclusion: "e2" });
        },
      },
      {
        name: "quadrilateral, evaluated by the user",
        template: "distance",
        steps: async (form, unit) => {
          await form.select("function.shape", "quadrilateral");
          form.expect("currentInputs", ["i"]);
          // Exclusion 3 names the distance element that is supervised: one of the two entered before.
          await parts(form, unit, { relay: true, override: "ownEvaluation", exclusion: "e3" });
        },
      },
      {
        name: "polygon",
        template: "distance",
        steps: async (form) => {
          await form.select("function.shape", "polygon");
          await form.click("points-function.polygon-add", 3);
          form.expect("currentInputs", ["i"]);
        },
      },
    ],
  },
  "overcurrent element of a relay": {
    device: "relay",
    kind: "overcurrent",
    apart: [],
    scenarios: [
      {
        name: "50 with a definite time, supervising a distance element",
        template: "instantaneous",
        before: async (page) => {
          await addElement(page, "distance");
        },
        steps: async (form, unit) => {
          await overcurrent(form, "definiteTime");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "calculation", exclusion: "e3", tolerance: "percent" });
        },
      },
      {
        name: "51 on a standard inverse curve",
        template: "timeOvercurrent",
        steps: async (form, unit) => {
          await overcurrent(form, "ieeeVeryInverse");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "notSubject", exclusion: "e5", tolerance: "band" });
        },
      },
      {
        name: "51 on an I²t curve",
        template: "timeOvercurrent",
        steps: async (form) => {
          await overcurrent(form, "i2t");
          form.expect("currentInputs", ["i"]);
        },
      },
      {
        name: "51 on an equation",
        template: "timeOvercurrent",
        steps: async (form) => {
          await overcurrent(form, "parametric");
          form.expect("currentInputs", ["i"]);
        },
      },
      {
        name: "51 on points of the published curve",
        template: "timeOvercurrent",
        steps: async (form) => {
          await overcurrent(form, "custom");
          await form.click("points-function.curve.points-add", 3);
          await form.click("points-function.curve.pointsLower-add", 2);
          form.expect("currentInputs", ["i"]);
        },
      },
    ],
  },
  "voltage-restrained element of a relay": {
    device: "relay",
    kind: "voltageRestrained",
    apart: [],
    scenarios: [
      {
        name: "51V-R with a restraint characteristic",
        template: "voltageRestrained",
        steps: async (form, unit) => {
          await form.check("restraint-entered");
          await form.click("points-function.restraint.points-add", 2);
          await form.select("function.curve.family", "iecStandardInverse");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "calculation", exclusion: "e6", tolerance: "percent" });
        },
      },
      {
        name: "51V-R on an I²t curve, supervising a distance element, stated as not subject",
        template: "voltageRestrained",
        before: async (page) => {
          await addElement(page, "distance");
        },
        steps: async (form, unit) => {
          await form.select("function.curve.family", "i2t");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "notSubject", exclusion: "e3", tolerance: "band" });
        },
      },
      {
        name: "51V-R on an equation, evaluated by the user",
        template: "voltageRestrained",
        steps: async (form, unit) => {
          await form.select("function.curve.family", "parametric");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "ownEvaluation", exclusion: "e7", tolerance: "band" });
        },
      },
      {
        name: "51V-R on points",
        template: "voltageRestrained",
        steps: async (form) => {
          await form.select("function.curve.family", "custom");
          await form.click("points-function.curve.points-add", 2);
          await form.click("points-function.curve.pointsLower-add", 2);
          form.expect("currentInputs", ["i"]);
        },
      },
    ],
  },
  "voltage-controlled element of a relay": {
    device: "relay",
    kind: "voltageControlled",
    apart: [],
    scenarios: [
      {
        name: "51V-C on an I²t curve",
        template: "voltageControlled",
        steps: async (form, unit) => {
          await form.select("function.curve.family", "i2t");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "calculation", exclusion: "e1", tolerance: "percent" });
        },
      },
      {
        name: "51V-C on an equation, with a band",
        template: "voltageControlled",
        steps: async (form, unit) => {
          await form.select("function.curve.family", "parametric");
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "notSubject", exclusion: "e2", tolerance: "band" });
        },
      },
      {
        name: "51V-C on points, supervising a distance element, evaluated by the user",
        template: "voltageControlled",
        before: async (page) => {
          await addElement(page, "distance");
        },
        steps: async (form, unit) => {
          await form.select("function.curve.family", "custom");
          await form.click("points-function.curve.points-add", 2);
          await form.click("points-function.curve.pointsLower-add", 2);
          form.expect("currentInputs", ["i"]);
          await parts(form, unit, { relay: true, override: "ownEvaluation", exclusion: "e3" });
        },
      },
    ],
  },
  "element of a trip unit": {
    device: "breaker",
    kind: "overcurrent",
    // A trip unit has no relay inputs: it measures the current of its own breaker.
    // The supervised element of Exclusion 3 is a distance element of a relay; this project has none.
    apart: ["currentInputs", "voltageInput", "deltaCtConversion", "exclusion.supervisedElement"],
    scenarios: [
      {
        name: "long time on an I²t curve",
        template: "tripUnitLongTime",
        before: async (page) => {
          await page.getByTestId("component-dialog-tab-tripUnit").click();
          await page.getByTestId("trip-unit-entered").check();
        },
        steps: async (form, unit) => {
          await overcurrent(form, "i2t");
          await parts(form, unit, { relay: false, override: "calculation", exclusion: "e1", tolerance: "band" });
        },
      },
      {
        name: "short time on a definite time",
        template: "tripUnitShortTime",
        steps: async (form, unit) => {
          await overcurrent(form, "definiteTime");
          await parts(form, unit, { relay: false, override: "notSubject", exclusion: "e2", tolerance: "percent" });
        },
      },
      {
        name: "instantaneous on points",
        template: "tripUnitInstantaneous",
        steps: async (form, unit) => {
          await overcurrent(form, "custom");
          await form.click("points-function.curve.points-add", 2);
          await form.click("points-function.curve.pointsLower-add", 2);
          await parts(form, unit, { relay: false, override: "ownEvaluation", exclusion: "e4", tolerance: "percent" });
        },
      },
      {
        name: "long time on an equation",
        template: "tripUnitLongTime",
        steps: (form) => overcurrent(form, "parametric"),
      },
    ],
  },
};

for (const [title, group] of Object.entries(GROUPS)) {
  test(`${title}: every field is stored at its path`, async ({ page }) => {
    test.setTimeout(120_000);
    const specs = await fieldSpecs();
    const unit = await placeByClick(page, "syncGenerator", 160, 420);
    const device = await placeByClick(page, group.device, 400, 160);
    await page.keyboard.press("Escape");
    const forms: Array<{ form: Form; id: string; name: string }> = [];

    for (const [index, scenario] of group.scenarios.entries()) {
      await test.step(scenario.name, async () => {
        await openProperties(page, device, index % 2 === 0 ? "doubleClick" : "keyboard");
        await scenario.before?.(page);
        const { editor, id } = await addElement(page, scenario.template);
        const form = new Form(page, editor, "element", group.kind, specs);
        await scenario.steps(form, unit);
        await form.fillRest();
        await confirm(page);
        forms.push({ form, id, name: scenario.name });
      });
    }

    const project = await storedProject(page);
    const stored = forms.map(({ form, id, name }) => {
      const element = storedElement(project, device.id, id);
      expect(element.function.type, name).toBe(group.kind);
      form.verify(element, name);
      return element;
    });
    // Every value the file holds for the element was entered through a field of its editor.
    expect(
      uncovered(
        stored,
        forms.flatMap(({ form }) => [...form.handled]),
        ["id", "function.type", ...group.apart],
      ),
    ).toEqual([]);
    // Only the list of the configurations the engine evaluated may have had nothing to select.
    expect(forms.flatMap(({ form }) => form.nothingToSelect).filter((path) => !path.endsWith(".configurationId"))).toEqual([]);
    await expect(dialog(page)).toHaveCount(0);
  });
}
