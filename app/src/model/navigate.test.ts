import { describe, expect, it } from "vitest";
import { edge, node } from "../test/fixtures";
import { neighbourInDirection, readingOrder, wiresOf } from "./navigate";

// bus across the top, a breaker below its middle, a generator below the breaker, a load off to the right
const bus = node("bus", "bus", 0, 0, { size: 400 });
const cb = node("cb", "breaker", 190, 60);
const gen = node("g", "syncGenerator", 180, 160);
const load = node("ld", "load", 500, 70);
const all = [gen, load, cb, bus];

describe("moving the selection with the keyboard", () => {
  it("reads components from top to bottom, then left to right", () => {
    expect(readingOrder(all).map((n) => n.id)).toEqual(["bus", "cb", "ld", "g"]);
    expect(readingOrder([])).toEqual([]);
  });

  it("finds the next component in a direction, preferring the one straight ahead", () => {
    expect(neighbourInDirection(all, bus, "bottom")?.id).toBe("cb");
    expect(neighbourInDirection(all, cb, "bottom")?.id).toBe("g");
    expect(neighbourInDirection(all, gen, "top")?.id).toBe("cb");
    expect(neighbourInDirection(all, cb, "top")?.id).toBe("bus");
    expect(neighbourInDirection(all, cb, "right")?.id).toBe("ld");
    expect(neighbourInDirection(all, load, "left")?.id).toBe("cb");
  });

  it("counts a long bus by its nearest part, so it is reached from anywhere below it", () => {
    const underTheEnd = node("x", "load", 10, 100);
    expect(neighbourInDirection([bus, underTheEnd, load], underTheEnd, "top")?.id).toBe("bus");
  });

  it("returns nothing when nothing lies that way", () => {
    expect(neighbourInDirection(all, bus, "top")).toBeNull();
    expect(neighbourInDirection(all, gen, "bottom")).toBeNull();
    expect(neighbourInDirection([cb], cb, "left")).toBeNull();
  });

  it("lists the wires of a component in stored order", () => {
    const edges = [edge("a", ["cb", "a"], ["bus", "p0"]), edge("b", ["g", "t"], ["cb", "b"]), edge("c", ["ld", "t"], ["bus", "p1"])];
    expect(wiresOf(edges, "cb").map((e) => e.id)).toEqual(["a", "b"]);
    expect(wiresOf(edges, "g").map((e) => e.id)).toEqual(["b"]);
    expect(wiresOf(edges, "nobody")).toEqual([]);
  });
});
