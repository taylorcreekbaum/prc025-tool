// The pieces the component dialogs are built from: fields described by the
// engine, the unit selector, tables of points, the parts of a long form and
// what the editor of an element takes from the engine's catalogue.
import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it, vi } from "vitest";

vi.mock("../engine/api", () => ({ engine: {} }));

import type { ElementOverride, ElementResult, ProtectionElement, RxShape } from "../engine/bindings";
import { fieldSpec, setEngineCatalog } from "../model/reference";
import { CATALOG, DEFAULTS, edge, element, node, project } from "../test/fixtures";
import { feedersOf, nextInputId } from "./components/devices";
import { familyOptionsOf, isElection, overrideOfKind } from "./components/elements/claims";
import type { ElementContext } from "./components/elements/context";
import { elementName } from "./components/elements/context";
import { familyOptions } from "./components/elements/curve";
import { elementFromTemplate } from "./components/elements/ElementsPane";
import { EngineNumber, FieldScopeProvider, rangeText, refusalText, specRules, usualCaution, usualRangeText } from "./engineField";
import { CURRENT_UNIT_TEXTS, IMPEDANCE_UNIT_TEXTS, VOLTAGE_UNIT_TEXTS } from "./labels";
import { parseNumberInput } from "./number";
import { partOfPath } from "./parts";
import { parsePastedTable } from "./points";
import { sketchExtent, tickStep } from "./RxSketch";
import { unitChangeQuestion, unitOptions } from "./units";

beforeAll(() => setEngineCatalog(CATALOG));

const when = (code: string) => CATALOG.diagnostics.find((entry) => entry.code === code)!.when;

describe("a number described by the engine", () => {
  it("takes its range from the engine's description of the field", () => {
    const spec = fieldSpec("node", "bus", "component.nominalKv")!;
    expect(rangeText(spec)).toBe(`${spec.min} to ${spec.max} kV`);
    expect(usualRangeText(spec)).toBe(`${spec.usualMin} to ${spec.usualMax} kV`);
    const rules = specRules(spec);
    expect(rules).toMatchObject({ min: spec.min, max: spec.max, minExclusive: false, maxExclusive: false });
    // A value outside the hard range is refused with the engine's sentence and the range.
    const refused = parseNumberInput("0", rules);
    expect(refused).toEqual({ kind: "invalid", message: `${when("value-out-of-range")} This field takes ${spec.min} to ${spec.max} kV.` });
    expect(refusalText(spec)).toBe(refused.kind === "invalid" ? refused.message : "");
    // The limits themselves are allowed where the engine says so.
    expect(parseNumberInput(String(spec.min), rules)).toEqual({ kind: "value", value: spec.min });
    expect(parseNumberInput(String(spec.max), rules)).toEqual({ kind: "value", value: spec.max });
  });

  it("cautions outside the usual range without refusing", () => {
    const spec = fieldSpec("node", "bus", "component.nominalKv")!;
    const low = (spec.min! + spec.usualMin!) / 2;
    expect(parseNumberInput(String(low), specRules(spec))).toEqual({ kind: "value", value: low });
    expect(usualCaution(spec, low)).toBe(`${when("value-unusual")} Usual for this field: ${spec.usualMin} to ${spec.usualMax} kV.`);
    expect(usualCaution(spec, spec.usualMin)).toBeNull();
    expect(usualCaution(spec, spec.usualMax)).toBeNull();
    expect(usualCaution(spec, null)).toBeNull();
    expect(usualCaution(null, 5)).toBeNull();
  });

  it("offers the listed values of a field that has them", () => {
    const spec = fieldSpec("node", "ct", "component.secondaryA")!;
    expect(spec.allowed.length).toBeGreaterThan(0);
    expect(rangeText(spec)).toBe(`${spec.allowed.join(" or ")} A`);
    expect(specRules(spec).allowed).toEqual(spec.allowed);
  });

  it("finds the description of a value inside a list", () => {
    expect(fieldSpec("node", "relay", "component.inputs[3].config.ctPrimaryA")).not.toBeNull();
    expect(fieldSpec("element", "overcurrent", "simulations[2].maxMvar")).not.toBeNull();
    expect(fieldSpec("element", "distance", "function.reach")).not.toBeNull();
  });

  it("shows the engine's label, the unit, and an empty box that is not zero", () => {
    const spec = fieldSpec("node", "syncGenerator", "component.nameplateMva")!;
    const empty = renderToStaticMarkup(
      <FieldScopeProvider scope="node" kind="syncGenerator">
        <EngineNumber path="component.nameplateMva" value={null} onChange={() => undefined} />
      </FieldScopeProvider>,
    );
    expect(empty).toContain(spec.label);
    expect(empty).toContain(`>${spec.unit}<`);
    expect(empty).toContain('placeholder="not entered"');
    expect(empty).toContain('data-empty=""');
    expect(empty).toContain('value=""');
    const zero = renderToStaticMarkup(
      <FieldScopeProvider scope="element" kind="distance">
        <EngineNumber path="function.offset" value={0} onChange={() => undefined} />
      </FieldScopeProvider>,
    );
    expect(zero).toContain('value="0"');
    expect(zero).not.toContain("data-empty");
  });

  it("shows the caution under a stored value outside the usual range", () => {
    const spec = fieldSpec("node", "bus", "component.nominalKv")!;
    const markup = renderToStaticMarkup(
      <FieldScopeProvider scope="node" kind="bus">
        <EngineNumber path="component.nominalKv" value={(spec.min! + spec.usualMin!) / 2} onChange={() => undefined} />
      </FieldScopeProvider>,
    );
    expect(markup).toContain("field-warning");
    expect(markup).toContain(when("value-unusual"));
    expect(markup).not.toContain("field-error");
  });
});

describe("the unit of a setting", () => {
  it("lists every unit with its symbol", () => {
    const options = unitOptions(CURRENT_UNIT_TEXTS);
    expect(options.map((option) => option.value)).toEqual(Object.keys(CURRENT_UNIT_TEXTS));
    for (const option of options) expect(option.label).toContain(`(${CURRENT_UNIT_TEXTS[option.value].symbol})`);
    expect(unitOptions(IMPEDANCE_UNIT_TEXTS).length).toBeGreaterThan(1);
    expect(unitOptions(VOLTAGE_UNIT_TEXTS).length).toBeGreaterThan(1);
  });

  it("asks nothing while no number is entered in the unit", () => {
    const change = { setting: "the pickup", from: CURRENT_UNIT_TEXTS.secondaryAmps, to: CURRENT_UNIT_TEXTS.primaryAmps };
    expect(unitChangeQuestion({ ...change, numbers: [] })).toBeNull();
  });

  it("asks before a number would be read in another unit, and converts nothing", () => {
    const from = CURRENT_UNIT_TEXTS.secondaryAmps;
    const to = CURRENT_UNIT_TEXTS.primaryAmps;
    const question = unitChangeQuestion({ setting: "the pickup", from, to, numbers: [5] })!;
    expect(question.testId).toBe("unit-change");
    expect(question.message).toContain(`from "${from.label}" to "${to.label}"`);
    expect(question.message).toContain(`5 ${from.symbol} would be read as 5 ${to.symbol}`);
    expect(question.message).toContain("not converted");
    expect(question.buttons.map((button) => button.id)).toEqual(["keep", "cancel"]);
    // Leaving the question (Escape) leaves the unit as it is.
    expect(question.cancelId).toBe("cancel");
    const several = unitChangeQuestion({ setting: "the reach and the offset", from: IMPEDANCE_UNIT_TEXTS.secondaryOhms, to: IMPEDANCE_UNIT_TEXTS.primaryOhms, numbers: [10, 2.5] })!;
    expect(several.message).toContain("10, 2.5");
    expect(several.buttons[0]!.label).toContain("numbers");
  });
});

describe("a table pasted from a spreadsheet", () => {
  it("reads rows of two numbers, with or without a heading", () => {
    expect(parsePastedTable("2\t10\n5\t2.5\n", 2)).toEqual({ kind: "rows", rows: [[2, 10], [5, 2.5]] });
    expect(parsePastedTable("Multiple\tTime (s)\r\n2\t10\r\n5\t2,5\r\n", 2)).toEqual({ kind: "rows", rows: [[2, 10], [5, 2.5]] });
    expect(parsePastedTable("2;10\n5;2,5", 2)).toEqual({ kind: "rows", rows: [[2, 10], [5, 2.5]] });
    expect(parsePastedTable("2 10\n5 2.5", 2)).toEqual({ kind: "rows", rows: [[2, 10], [5, 2.5]] });
  });

  it("takes one column as one column", () => {
    expect(parsePastedTable("1\n2\n3", 2)).toEqual({ kind: "rows", rows: [[1], [2], [3]] });
  });

  it("leaves a single value to the box it is pasted into", () => {
    expect(parsePastedTable("12.5", 2)).toEqual({ kind: "single" });
    expect(parsePastedTable("", 2)).toEqual({ kind: "single" });
  });

  it("pastes nothing when a row is not numbers", () => {
    const wrong = parsePastedTable("2\t10\nfive\t2", 2);
    expect(wrong.kind).toBe("error");
    if (wrong.kind === "error") expect(wrong.message).toContain("Row 2");
    expect(parsePastedTable("1\t2\t3\n4\t5\t6", 2).kind).toBe("error");
    expect(parsePastedTable("1\t2\n3", 2).kind).toBe("error");
  });
});

describe("the parts of a long form", () => {
  const parts = [
    { id: "settings", paths: ["label", "function"] },
    { id: "curve", paths: ["function.curve", "pickupTolerance"] },
    { id: "simulations", paths: ["simulations"] },
  ];

  it("finds the part that holds a field path: the closest one", () => {
    expect(partOfPath(parts, "function.reach")).toBe("settings");
    expect(partOfPath(parts, "function.curve.points[2].timeS")).toBe("curve");
    expect(partOfPath(parts, "pickupTolerance.minusPercent")).toBe("curve");
    expect(partOfPath(parts, "simulations[1].maxMvar")).toBe("simulations");
    expect(partOfPath(parts, "label")).toBe("settings");
  });

  it("gives nothing for a path no part holds", () => {
    expect(partOfPath(parts, "notes")).toBeNull();
    expect(partOfPath(parts, undefined)).toBeNull();
  });
});

describe("the sketch of a distance characteristic", () => {
  it("picks round steps for the axes", () => {
    expect(tickStep(10)).toBe(2);
    expect(tickStep(25)).toBe(5);
    expect(tickStep(0.8)).toBe(0.2);
    expect(tickStep(400)).toBe(100);
    expect(tickStep(0)).toBe(1);
    expect(tickStep(Number.NaN)).toBe(1);
  });

  it("is scaled to the closed outlines, not to lines that run out of the picture", () => {
    const shapes: RxShape[] = [
      { id: "characteristic-0", role: "characteristic", closed: true, openEnded: false, points: [{ r: -2, x: 0 }, { r: 3, x: 8 }] } as RxShape,
      { id: "blinder-0", role: "blinder", closed: false, openEnded: true, points: [{ r: 500, x: -900 }, { r: 600, x: 900 }] } as RxShape,
    ];
    expect(sketchExtent(shapes)).toBe(10);
    expect(sketchExtent([])).toBe(1);
  });
});

describe("what the editor of an element takes from the engine", () => {
  const relay = node("r1", "relay", 0, 0);
  const inputs = relay.component.type === "relay" ? relay.component.inputs : [];
  const templates = CATALOG.elementTemplates;
  const template = (id: string) => templates.find((entry) => entry.id === id)!;

  it("adds an element as the engine's template, with its own id", () => {
    const added = elementFromTemplate(template("distance"), "el_new", inputs, null);
    expect(added).toEqual({ ...template("distance").element, id: "el_new" });
    // The template itself is not shared with the project.
    expect(added.function).not.toBe(template("distance").element.function);
  });

  it("names only the inputs the relay has", () => {
    const added = elementFromTemplate(template("distance"), "el_new", [], null);
    expect(added.currentInputs).toEqual([]);
    expect(added.voltageInput).toBeNull();
  });

  it("fills in the units, the form of the offset and the restraint of the relay's preset", () => {
    for (const preset of CATALOG.presets) {
      const distance = elementFromTemplate(template("distance"), "a", inputs, preset).function;
      expect(distance).toMatchObject({ unit: preset.impedanceUnit, offsetForm: preset.offsetForm });
      const restrained = elementFromTemplate(template("voltageRestrained"), "b", inputs, preset).function;
      expect(restrained).toMatchObject({ unit: preset.currentUnit, voltageUnit: preset.voltageUnit });
      if (preset.restraint !== null) expect(restrained).toMatchObject({ restraint: preset.restraint });
      // No setting is filled in: a preset holds no pickup, reach or time.
      expect(distance).toMatchObject({ reach: null, offset: null, mtaDeg: null });
      expect(restrained).toMatchObject({ pickup: null, fullRestraintVoltage: null });
    }
  });

  it("lists the curve families of the preset first, and every family once", () => {
    const plain = familyOptions(null);
    expect(plain[0]).toEqual({ value: "", label: "No curve entered" });
    const preset = CATALOG.presets.find((entry) => entry.curveFamilies.length > 0)!;
    const grouped = familyOptions(preset);
    expect(grouped.map((option) => option.value).sort()).toEqual(plain.map((option) => option.value).sort());
    const own = grouped.filter((option) => option.value !== "").slice(0, preset.curveFamilies.length);
    expect(own.map((option) => option.value).sort()).toEqual([...preset.curveFamilies].sort());
  });

  it("offers for an override the options of the element's family in the engine's catalogue", () => {
    const impedance = CATALOG.families.find((family) => family.elementTypes.some((type) => type === "distance"))!;
    expect(familyOptionsOf(element("a", {}, "distance")).sort()).toEqual([...impedance.options].sort());
    const offered = familyOptionsOf(element("b", {}, "timeOvercurrent"));
    expect(offered.length).toBeGreaterThan(0);
    for (const option of offered) expect(impedance.options.includes(option) && !offered.includes(option)).toBe(false);
    // An option restricted to some types of element is offered to those only.
    for (const family of CATALOG.families) {
      for (const restricted of family.restrictedOptions) {
        for (const candidate of templates.filter((entry) => family.elementTypes.some((type) => type === entry.id))) {
          const has = familyOptionsOf(element("c", {}, candidate.id)).includes(restricted.option);
          const may = family.options.includes(restricted.option) || restricted.elementTypes.some((type) => type === candidate.id);
          expect(has, `${candidate.id} option ${restricted.option}`).toBe(may);
        }
      }
    }
  });

  const emptyOverride: ElementOverride = {
    kind: "calculation",
    application: null,
    option: null,
    unitsBehind: null,
    load: null,
    voltageKv: null,
    statementType: null,
    reason: "",
    reference: "",
    by: "",
    date: "",
  };
  const info = { preparedBy: { name: "A. Reviewer" }, studyDate: "2026-11-30" };

  it("starts a determination with who and when from the project information", () => {
    expect(overrideOfKind(emptyOverride, "notSubject", null, info)).toEqual({ ...emptyOverride, kind: "notSubject", by: "A. Reviewer", date: "2026-11-30" });
  });

  it("keeps the texts on a change of kind and empties the fields of the other kind", () => {
    const before: ElementOverride = { ...emptyOverride, option: "1a", voltageKv: 20, reason: "As found.", reference: "Study 12", by: "B. Checker", date: "2026-10-01" };
    expect(overrideOfKind(emptyOverride, "notSubject", before, info)).toEqual({
      ...emptyOverride,
      kind: "notSubject",
      reason: "As found.",
      reference: "Study 12",
      by: "B. Checker",
      date: "2026-10-01",
    });
  });

  it("takes a record for an election only when the engine treated it as one", () => {
    const record: ElementOverride = { ...emptyOverride, option: "1b" };
    const context = (result: Partial<ElementResult> | null) => ({ resultOf: () => result as ElementResult | null }) as unknown as ElementContext;
    expect(isElection(record, context({ electedOption: "1b", overrideResult: null }), "a")).toBe(true);
    // No result yet, another option in the result, or an override result: the notice is shown.
    expect(isElection(record, context(null), "a")).toBe(false);
    expect(isElection(record, context({ electedOption: "1a", overrideResult: null }), "a")).toBe(false);
    expect(isElection(record, context({ electedOption: "1b", overrideResult: {} as ElementResult["overrideResult"] }), "a")).toBe(false);
    // Anything entered beside the option is more than an election.
    expect(isElection({ ...record, voltageKv: 20 }, context({ electedOption: "1b", overrideResult: null }), "a")).toBe(false);
    expect(isElection({ ...record, kind: "notSubject" }, context({ electedOption: "1b", overrideResult: null }), "a")).toBe(false);
  });

  it("names an element by its label and its setting group", () => {
    const base: ProtectionElement = element("a");
    expect(elementName({ ...base, label: "51-1", settingGroup: "" })).toBe("51-1");
    expect(elementName({ ...base, label: "51-1", settingGroup: "2" })).toBe("51-1 (group 2)");
    expect(elementName({ ...base, label: " ", settingGroup: "" })).toBe("Element without a label");
  });
});

describe("the inputs of a relay", () => {
  it("finds the instrument transformers the diagram wires to an input", () => {
    const drawing = project(
      [node("ct1", "ct", 0, 0), node("ct2", "ct", 0, 50), node("vt1", "vt", 0, 100), node("r1", "relay", 200, 0), node("r2", "relay", 200, 100)],
      [edge("e1", ["ct1", "s"], ["r1", "i"], "signal"), edge("e2", ["r1", "i"], ["ct2", "s"], "signal"), edge("e3", ["vt1", "s"], ["r1", "v"], "signal"), edge("e4", ["vt1", "s"], ["r2", "v"], "signal")],
    );
    expect(feedersOf(drawing, "r1", "i").map((feeder) => feeder.id)).toEqual(["ct1", "ct2"]);
    expect(feedersOf(drawing, "r1", "v").map((feeder) => feeder.id)).toEqual(["vt1"]);
    expect(feedersOf(drawing, "r2", "i")).toEqual([]);
  });

  it("names a new input after those the relay has", () => {
    const relay = DEFAULTS.find((component) => component.type === "relay");
    const inputs = relay?.type === "relay" ? relay.inputs : [];
    expect(nextInputId(inputs, "current")).toBe("i2");
    expect(nextInputId(inputs, "voltage")).toBe("v2");
    expect(nextInputId([], "current")).toBe("i");
    expect(nextInputId([...inputs, { ...inputs[0]!, id: "i2" }], "current")).toBe("i3");
  });
});
