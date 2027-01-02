import { describe, expect, it } from "vitest";
import { classNamesIn, elementsNamed, elementsOf, innerMarkup, parsePath, rotationOf, translationOf, verticesOf, xmlFault } from "./svg";

describe("reading markup back", () => {
  const markup = '<svg class="a b"><g data-x="1 &amp; 2"><path class="line" d="M0 0L1 1"/><text class="b">R &lt; X</text></g><svg class="inner"><path d="M2 2"/></svg></svg>';

  it("finds the elements with their attributes and their text", () => {
    expect(elementsOf(markup).map((element) => element.tag)).toEqual(["svg", "g", "path", "text", "svg", "path"]);
    expect(elementsNamed(markup, "g")[0]?.attributes["data-x"]).toBe("1 & 2");
    expect(elementsNamed(markup, "text")[0]?.text).toBe("R < X");
    expect(classNamesIn(markup)).toEqual(["a", "b", "inner", "line"]);
  });

  it("cuts out the inside of an element, nested elements of the same name included", () => {
    expect(innerMarkup(markup, "svg", 'class="inner"')).toBe('<path d="M2 2"/>');
    expect(innerMarkup(markup, "svg", 'class="a b"')).toContain('<svg class="inner">');
    expect(() => innerMarkup(markup, "svg", "absent")).toThrow();
  });
});

describe("reading path data back", () => {
  it("gives the vertices of every part and whether it is closed", () => {
    expect(parsePath("M0 0L10 5.25L-3 2ZM7 7L8 8")).toEqual([
      { vertices: [{ x: 0, y: 0 }, { x: 10, y: 5.25 }, { x: -3, y: 2 }], closed: true },
      { vertices: [{ x: 7, y: 7 }, { x: 8, y: 8 }], closed: false },
    ]);
    expect(verticesOf("M1 2L3 4")).toEqual([{ x: 1, y: 2 }, { x: 3, y: 4 }]);
    expect(parsePath("")).toEqual([]);
  });

  it("refuses anything that is not a straight line between points", () => {
    expect(() => parsePath("M0 0C1 1 2 2 3 3")).toThrow();
    expect(() => parsePath("M0 0A5 5 0 0 1 3 3")).toThrow();
    expect(() => parsePath("M0 0H5")).toThrow();
    expect(() => parsePath("L1 1")).toThrow();
    expect(() => parsePath("M0 NaN")).toThrow();
  });

  it("reads the place and the turn of a mark", () => {
    expect(translationOf("translate(12.5 -3)")).toEqual({ x: 12.5, y: -3 });
    expect(translationOf("translate(1 2) rotate(45)")).toEqual({ x: 1, y: 2 });
    expect(rotationOf("translate(1 2) rotate(-45.5)")).toBe(-45.5);
    expect(rotationOf("translate(1 2)")).toBe(0);
    expect(() => translationOf(undefined)).toThrow();
  });
});

describe("the check of a document", () => {
  it("passes a well-formed one and names the fault of one that is not", () => {
    expect(xmlFault('<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg"><g><path d="M0 0"/></g><text>a &amp; b</text></svg>\n')).toBeNull();
    expect(xmlFault("<svg><g></svg>")).toContain("closes");
    expect(xmlFault("<svg><g>")).toContain("not closed");
    expect(xmlFault("<svg><text>a & b</text></svg>")).toContain("stray &");
    expect(xmlFault("<svg><text>a < b</text></svg>")).toContain("stray <");
  });
});
