import { describe, expect, it } from "vitest";
import { findField, pathAncestors } from "./focus";

/** A stand-in for a DOM element: attributes, children and parent, and the selectors the search uses. */
class Part {
  parent: Part | null = null;

  constructor(
    readonly name: string,
    readonly attributes: Record<string, string> = {},
    readonly children: Part[] = [],
  ) {
    for (const child of children) child.parent = this;
  }

  private matches(selector: string): boolean {
    if (selector === FOCUSABLE) return this.attributes.control === "yes";
    const present = /^\[([\w-]+)\]$/.exec(selector);
    if (present) return (present[1] as string) in this.attributes;
    const attribute = /^\[([\w-]+)="((?:[^"\\]|\\.)*)"\]$/.exec(selector);
    if (!attribute) throw new Error(`Unexpected selector ${selector}`);
    return this.attributes[attribute[1] as string] === (attribute[2] as string).replace(/\\(.)/g, "$1");
  }

  querySelectorAll(selector: string): Part[] {
    return this.children.flatMap((child) => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]);
  }

  querySelector(selector: string): Part | null {
    return this.querySelectorAll(selector)[0] ?? null;
  }

  closest(selector: string): Part | null {
    return this.matches(selector) ? this : (this.parent?.closest(selector) ?? null);
  }
}

const FOCUSABLE = "input, button";
const input = (name: string, field: string) => new Part(name, { "data-field": field, control: "yes" });

/** A relay dialog: fields of the node, a list anchored as a whole, then one part per protective element. */
function relayDialog(): Part {
  return new Part("dialog", {}, [
    input("name", "name"),
    input("notes", "notes"),
    input("base", "component.baseMva"),
    new Part("inputs", { "data-field": "component.inputs" }, [
      input("first CT ratio", "component.inputs[0].config.ctPrimaryA"),
      new Part("second input", { "data-field": "component.inputs[1]" }),
    ]),
    new Part("element 51-1", { "data-element": "e1" }, [
      new Part("remove 51-1", { control: "yes" }),
      input("51-1 pickup", "function.pickup"),
      input("51-1 notes", "notes"),
      new Part("51-1 curve", { "data-field": "function.curve" }),
    ]),
    new Part("element 51-2", { "data-element": "e2" }, [input("51-2 pickup", "function.pickup")]),
  ]);
}

const find = (request: { field?: string; elementId?: string }) => findField(relayDialog(), request, FOCUSABLE)?.name ?? null;

describe("a field path and the paths it lies within", () => {
  it("goes from the path itself outward, one step at a time", () => {
    expect(pathAncestors("component.nominalKv")).toEqual(["component.nominalKv", "component"]);
    expect(pathAncestors("operatingConfigurations.changes[2].realPower[0].mw")).toEqual([
      "operatingConfigurations.changes[2].realPower[0].mw",
      "operatingConfigurations.changes[2].realPower[0]",
      "operatingConfigurations.changes[2].realPower",
      "operatingConfigurations.changes[2]",
      "operatingConfigurations.changes",
      "operatingConfigurations",
    ]);
    expect(pathAncestors("name")).toEqual(["name"]);
    expect(pathAncestors("")).toEqual([]);
  });

  it("reads a key in brackets whole, whatever it holds", () => {
    expect(pathAncestors("basisNotes[choice:capability.sum].text")).toEqual([
      "basisNotes[choice:capability.sum].text",
      "basisNotes[choice:capability.sum]",
      "basisNotes",
    ]);
    expect(pathAncestors("assumptions[ua-1]")).toEqual(["assumptions[ua-1]", "assumptions"]);
  });
});

describe("finding the input a finding points at", () => {
  it("finds a field of the component by its path", () => {
    expect(find({ field: "component.baseMva" })).toBe("base");
    expect(find({ field: "name" })).toBe("name");
    expect(find({ field: "noSuchField" })).toBeNull();
    expect(find({})).toBeNull();
  });

  it("lands on the nearest anchor the path lies within when the field itself has none", () => {
    expect(find({ field: "component.inputs[0].config.ctPrimaryA" })).toBe("first CT ratio");
    expect(find({ field: "component.inputs[1].config.vtRatio" })).toBe("second input");
    expect(find({ field: "component.inputs[7].config.vtRatio" })).toBe("inputs");
    // Nothing is anchored to `component` as a whole in this dialog.
    expect(find({ field: "component.model" })).toBeNull();
  });

  it("looks in the part of the element: two elements have a field of the same path", () => {
    expect(find({ field: "function.pickup", elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "function.pickup", elementId: "e1" })).toBe("51-1 pickup");
    expect(find({ field: "function.curve.points[3].current", elementId: "e1" })).toBe("51-1 curve");
  });

  it("keeps the fields of the node and those of an element apart", () => {
    // `notes` of the node is not the `notes` of an element, and the other way round.
    expect(find({ field: "notes" })).toBe("notes");
    expect(find({ field: "notes", elementId: "e1" })).toBe("51-1 notes");
    // A path of an element means nothing without the element.
    expect(find({ field: "function.pickup" })).toBeNull();
  });

  it("falls back to the first control of the element, and to nothing for an element the dialog does not show", () => {
    expect(find({ field: "noSuchField", elementId: "e1" })).toBe("remove 51-1");
    expect(find({ elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "function.pickup", elementId: "gone" })).toBeNull();
  });

  it("is not thrown by quotes in an id or a path", () => {
    const dialog = new Part("dialog", {}, [new Part("odd", { "data-element": 'a"b\\c' }, [input("field", 'x"y')])]);
    expect(findField(dialog, { elementId: 'a"b\\c', field: 'x"y' }, FOCUSABLE)?.name).toBe("field");
  });
});
