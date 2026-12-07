import { describe, expect, it } from "vitest";
import { fieldSpellings, findField } from "./focus";

/** A stand-in for a DOM element: attributes and children, and the two kinds of selector the search uses. */
class Part {
  constructor(
    readonly name: string,
    readonly attributes: Record<string, string> = {},
    readonly children: Part[] = [],
  ) {}

  private matches(selector: string): boolean {
    if (selector === FOCUSABLE) return this.attributes.control === "yes";
    const attribute = /^\[([\w-]+)="((?:[^"\\]|\\.)*)"\]$/.exec(selector);
    if (!attribute) throw new Error(`Unexpected selector ${selector}`);
    return this.attributes[attribute[1] as string] === (attribute[2] as string).replace(/\\(.)/g, "$1");
  }

  querySelector(selector: string): Part | null {
    for (const child of this.children) {
      if (child.matches(selector)) return child;
      const deeper = child.querySelector(selector);
      if (deeper) return deeper;
    }
    return null;
  }
}

const FOCUSABLE = "input, button";
const input = (name: string, field: string) => new Part(name, { "data-field": field, control: "yes" });

/** A relay dialog: general fields, then one part per protection element. */
function relayDialog(): Part {
  return new Part("dialog", {}, [
    input("name", "name"),
    input("ctRatio", "ctRatio"),
    new Part("element 51-1", { "data-element": "e1" }, [
      new Part("remove 51-1", { control: "yes" }),
      input("51-1 pickup", "pickup"),
      input("51-1 delay", "timeDial"),
    ]),
    new Part("element 51-2", { "data-element": "e2" }, [
      input("51-2 pickup", "pickup"),
      input("51-2 curve", "elements.1.curve"),
    ]),
  ]);
}

const find = (request: { field?: string; elementId?: string }) => findField(relayDialog(), request, FOCUSABLE)?.name ?? null;

describe("the spellings of a field path", () => {
  it("keeps a plain path as it is", () => {
    expect(fieldSpellings("zPercent")).toEqual({ whole: ["zPercent"], withinElement: null });
    expect(fieldSpellings("tapChanger.stepPercent")).toEqual({ whole: ["tapChanger.stepPercent"], withinElement: null });
  });

  it("reads an index in brackets as a dotted step, and knows the path within a protection element", () => {
    expect(fieldSpellings("elements.2.pickup")).toEqual({ whole: ["elements.2.pickup"], withinElement: "pickup" });
    expect(fieldSpellings("elements[2].settings.pickup")).toEqual({
      whole: ["elements[2].settings.pickup", "elements.2.settings.pickup"],
      withinElement: "settings.pickup",
    });
    // "elements" alone, or its length, is not a field of one element.
    expect(fieldSpellings("elements")).toEqual({ whole: ["elements"], withinElement: null });
    expect(fieldSpellings("elements.2")).toEqual({ whole: ["elements.2"], withinElement: null });
  });
});

describe("finding the input a finding points at", () => {
  it("finds a field of the component by its path", () => {
    expect(find({ field: "ctRatio" })).toBe("ctRatio");
    expect(find({ field: "noSuchField" })).toBeNull();
    expect(find({})).toBeNull();
  });

  it("looks in the part of the element first: two elements have a field of the same name", () => {
    expect(find({ field: "pickup", elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "pickup", elementId: "e1" })).toBe("51-1 pickup");
    // Without the element the first one in the dialog is all that can be found.
    expect(find({ field: "pickup" })).toBe("51-1 pickup");
  });

  it("finds a field marked within its element when the finding gives the whole path, and the other way round", () => {
    expect(find({ field: "elements.1.pickup", elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "elements[1].pickup", elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "elements.1.curve", elementId: "e2" })).toBe("51-2 curve");
    expect(find({ field: "elements[1].curve" })).toBe("51-2 curve");
    // The path within an element means nothing without the element.
    expect(find({ field: "elements.1.pickup" })).toBeNull();
  });

  it("falls back to the component's field, then to the first control of the element", () => {
    expect(find({ field: "ctRatio", elementId: "e2" })).toBe("ctRatio");
    expect(find({ field: "noSuchField", elementId: "e1" })).toBe("remove 51-1");
    expect(find({ elementId: "e2" })).toBe("51-2 pickup");
    expect(find({ field: "pickup", elementId: "gone" })).toBe("51-1 pickup");
    expect(find({ field: "noSuchField", elementId: "gone" })).toBeNull();
  });

  it("is not thrown by quotes in an id or a path", () => {
    const dialog = new Part("dialog", {}, [new Part("odd", { "data-element": 'a"b\\c' }, [input("field", 'x"y')])]);
    expect(findField(dialog, { elementId: 'a"b\\c', field: 'x"y' }, FOCUSABLE)?.name).toBe("field");
  });
});
