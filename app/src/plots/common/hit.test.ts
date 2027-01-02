import { describe, expect, it } from "vitest";
import { HIT_RADIUS, nearestTarget, type HitTarget } from "./hit";

const targets: HitTarget<string>[] = [
  { x: 10, y: 10, ref: "a" },
  { x: 30, y: 10, ref: "b" },
  { x: 30, y: 40, ref: "c" },
  { x: Number.NaN, y: 0, ref: "no place" },
];

describe("the point under the pointer", () => {
  it("is the nearest one", () => {
    expect(nearestTarget(targets, 12, 11)?.target.ref).toBe("a");
    expect(nearestTarget(targets, 24, 12)?.target.ref).toBe("b");
    expect(nearestTarget(targets, 29, 30)?.target.ref).toBe("c");
    const hit = nearestTarget(targets, 33, 14);
    expect(hit?.index).toBe(1);
    expect(hit?.distance).toBe(5);
  });

  it("is none when the nearest is out of reach", () => {
    expect(nearestTarget(targets, 10 - HIT_RADIUS - 0.5, 10)).toBeNull();
    expect(nearestTarget(targets, 10 - HIT_RADIUS, 10)?.target.ref).toBe("a");
    expect(nearestTarget(targets, 300, 300)).toBeNull();
    expect(nearestTarget(targets, 12, 11, 1)).toBeNull();
  });

  it("is the first in the list of several at the same distance", () => {
    expect(nearestTarget(targets, 20, 10)?.target.ref).toBe("a");
    const twice: HitTarget<string>[] = [{ x: 5, y: 5, ref: "first" }, { x: 5, y: 5, ref: "second" }];
    expect(nearestTarget(twice, 6, 6)?.target.ref).toBe("first");
  });

  it("agrees with a search through all targets, for many places of the pointer", () => {
    // A fixed sequence of numbers, so that the test is the same on every run.
    let seed = 12345;
    const next = () => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed / 2147483648;
    };
    const many: HitTarget<number>[] = Array.from({ length: 400 }, (_, index) => ({ x: next() * 600, y: next() * 400, ref: index }));
    for (let round = 0; round < 500; round += 1) {
      const x = next() * 700 - 50;
      const y = next() * 500 - 50;
      let best = -1;
      let bestDistance = Infinity;
      many.forEach((target, index) => {
        const distance = Math.hypot(target.x - x, target.y - y);
        if (distance < bestDistance) {
          best = index;
          bestDistance = distance;
        }
      });
      const hit = nearestTarget(many, x, y);
      if (bestDistance > HIT_RADIUS) expect(hit).toBeNull();
      else expect(hit?.index).toBe(best);
    }
  });

  it("is none for no targets and for a pointer without a place", () => {
    expect(nearestTarget([], 0, 0)).toBeNull();
    expect(nearestTarget(targets, Number.NaN, 0)).toBeNull();
  });
});
