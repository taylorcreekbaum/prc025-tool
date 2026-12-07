import { describe, expect, it } from "vitest";
import type { Node } from "../engine/bindings";
import { edge, node } from "../test/fixtures";
import { nodePorts, routeWire, wireAnchors, type Point } from "./geometry";
import {
  avoidFor,
  edgeRoute,
  findPowerWireAt,
  labelRect,
  LABEL_MAX_WIDTH,
  nodesNear,
  routeAround,
  routeBounds,
  routeHits,
  segmentHits,
  symbolRect,
  SYMBOL_CLEARANCE,
  wirePolyline,
} from "./routing";

const orthogonal = (points: readonly Point[]) =>
  points.every((point, index) => {
    const next = points[index + 1];
    return !next || point.x === next.x || point.y === next.y;
  });

/** Number of segments of a wire that run through the symbol of a component. */
function crossings(points: readonly Point[], through: Node): number {
  const rect = symbolRect(through);
  let count = 0;
  for (let index = 0; index + 1 < points.length; index++) {
    if (segmentHits(points[index] as Point, points[index + 1] as Point, rect, 0)) count++;
  }
  return count;
}

const port = (of: Node, id: string): Point => {
  const found = nodePorts(of).find((candidate) => candidate.id === id);
  if (!found) throw new Error(`no port ${id}`);
  return { x: of.x + found.x, y: of.y + found.y };
};

describe("what counts as in the way", () => {
  it("takes the box of a symbol, and the bar of a bus", () => {
    expect(symbolRect(node("cb", "breaker", 90, 100))).toEqual({ x: 90, y: 100, w: 20, h: 40 });
    const bar = symbolRect(node("bus", "bus", 0, 0));
    expect(bar).toMatchObject({ x: 0, y: 10, w: 200, h: 0 });
  });

  it("measures clearance exactly: a segment at the clearance distance is clear", () => {
    const rect = { x: 100, y: 100, w: 20, h: 40 };
    expect(segmentHits({ x: 95, y: 0 }, { x: 95, y: 300 }, rect, 5)).toBe(false);
    expect(segmentHits({ x: 96, y: 0 }, { x: 96, y: 300 }, rect, 5)).toBe(true);
    expect(segmentHits({ x: 110, y: 0 }, { x: 110, y: 90 }, rect, 5)).toBe(false);
    expect(segmentHits({ x: 110, y: 0 }, { x: 110, y: 96 }, rect, 5)).toBe(true);
  });

  it("estimates where a name tag stands and never wider than the tag is drawn", () => {
    const gen = node("g", "syncGenerator", 100, 100, { name: "G1" });
    const tag = labelRect(gen)!;
    expect(tag.w).toBeGreaterThan(0);
    // Beside or above the symbol, never on it.
    const box = symbolRect(gen);
    const apart = tag.x >= box.x + box.w || tag.x + tag.w <= box.x || tag.y >= box.y + box.h || tag.y + tag.h <= box.y;
    expect(apart).toBe(true);
    const long = node("g2", "syncGenerator", 100, 100, { name: "A very long name for a generator that goes on and on" });
    expect(labelRect(long)!.w).toBe(LABEL_MAX_WIDTH);
  });
});

describe("routing a wire round what is in the way", () => {
  it("is the plain shortest route when nothing is in the way", () => {
    const cb = node("cb", "breaker", 90, 0);
    const gen = node("g", "syncGenerator", 80, 200);
    const wire = edge("w", ["cb", "b"], ["g", "t"]);
    const anchors = wireAnchors(cb, "b", gen, "t")!;
    expect(wirePolyline([cb, gen], wire)).toEqual(routeWire(anchors.from, anchors.to));
    expect(wirePolyline([cb, gen], wire)).toEqual([
      { x: 100, y: 40 },
      { x: 100, y: 200 },
    ]);
  });

  it("goes round a symbol that stands on the straight line between the two ends", () => {
    const cb = node("cb", "breaker", 90, 0);
    const gen = node("g", "syncGenerator", 80, 300);
    const inTheWay = node("t", "transformer2W", 80, 120); // right on the line x = 100
    const wire = edge("w", ["cb", "b"], ["g", "t"]);
    const nodes = [cb, gen, inTheWay];
    const points = wirePolyline(nodes, wire)!;
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual(port(cb, "b"));
    expect(points.at(-1)).toEqual(port(gen, "t"));
    expect(crossings(points, inTheWay)).toBe(0);
    // And keeps its distance, not just misses by a hair.
    const avoid = avoidFor(cb, gen, nodesNear(nodes, routeBounds(points[0]!, points.at(-1)!)));
    expect(routeHits(points, avoid)).toEqual({ hard: 0, soft: 0 });
    expect(SYMBOL_CLEARANCE).toBeGreaterThan(0);
    // The straight route would have gone through it.
    const anchors = wireAnchors(cb, "b", gen, "t")!;
    expect(crossings(routeWire(anchors.from, anchors.to), inTheWay)).toBeGreaterThan(0);
  });

  it("does not run back through the symbol it starts from or the one it ends at", () => {
    // The generator's terminal points up; the relay it is wired to stands below it.
    const vt = node("vt", "vt", 600, 600);
    const relay = node("r", "relay", 300, 480);
    const gen = node("g", "syncGenerator", 420, 560); // between the two, in the way of the simple route
    const wire = edge("s", ["vt", "s"], ["r", "v"], "signal");
    const nodes = [vt, relay, gen];
    const points = wirePolyline(nodes, wire)!;
    expect(orthogonal(points)).toBe(true);
    expect(crossings(points, gen)).toBe(0);
    // Own symbols: only the first and last lead may touch them.
    const inner = points.slice(1, -1);
    expect(crossings(inner, vt)).toBe(0);
    expect(crossings(inner, relay)).toBe(0);
  });

  it("crosses a symbol only when there is no way round within reach", () => {
    // A ring of buses closes the target in completely.
    const cb = node("cb", "breaker", 90, 0);
    const gen = node("g", "syncGenerator", 80, 300);
    const avoid = {
      hard: [{ x: -2000, y: 150, w: 4000, h: 20 }], // a wall across the whole reachable area
      soft: [],
    };
    const anchors = wireAnchors(cb, "b", gen, "t")!;
    const points = routeAround(anchors.from, anchors.to, avoid);
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual(port(cb, "b"));
    expect(points.at(-1)).toEqual(port(gen, "t"));
    expect(routeHits(points, avoid).hard).toBeGreaterThan(0);
  });

  it("keeps clear of everything else when something stands right in front of a port", () => {
    // The wire has to arrive at a terminal that points up, 10 below the foot of another symbol:
    // it cannot get there without touching that one. A third symbol lies beside the straight way.
    const from = { x: 130, y: 660, side: "bottom" as const };
    const to = { x: 130, y: 200, side: "top" as const };
    const inFront = { x: 120, y: 130, w: 20, h: 60 };
    const beside = { x: 110, y: 520, w: 40, h: 20 };
    const avoid = {
      hard: [inFront, beside],
      soft: [],
      fromOwn: { x: 120, y: 620, w: 20, h: 40 },
      toOwn: { x: 120, y: 200, w: 20, h: 60 },
    };
    const points = routeAround(from, to, avoid);
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual({ x: 130, y: 660 });
    expect(points.at(-1)).toEqual({ x: 130, y: 200 });
    const hits = (rect: typeof beside, clearance: number) =>
      points.filter((point, index) => index + 1 < points.length && segmentHits(point, points[index + 1] as Point, rect, clearance)).length;
    // Not through, and not along the edge of, the symbol that could be avoided.
    expect(hits(beside, SYMBOL_CLEARANCE)).toBe(0);
    // Not through the one in front either: it is only touched where the wire comes in.
    expect(hits(inFront, 0)).toBe(0);
    // Its own two symbols are touched by the first and the last lead only.
    expect(routeHits(points, { hard: [], soft: [], fromOwn: avoid.fromOwn, toOwn: avoid.toOwn }).hard).toBe(0);
  });

  it("passes along the edge of a symbol that stands in front of a port rather than through it", () => {
    // Straight up from the port the way is through the symbol, whose foot is where the lead of the port ends.
    const from = { x: 100, y: 300, side: "top" as const };
    const to = { x: 100, y: 100, side: "bottom" as const };
    const inFront = { x: 80, y: 250, w: 40, h: 40 };
    const avoid = { hard: [inFront], soft: [] };
    const points = routeAround(from, to, avoid);
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual({ x: 100, y: 300 });
    expect(points.at(-1)).toEqual({ x: 100, y: 100 });
    const through = points.filter(
      (point, index) => index + 1 < points.length && segmentHits(point, points[index + 1] as Point, inFront, 0),
    );
    expect(through).toEqual([]);
    // The straight way would have been shorter.
    expect(routeHits(routeWire(from, to), avoid).hard).toBeGreaterThan(0);
  });

  it("crosses a bus bar that reaches too far to go round once, at right angles, and never runs along it", () => {
    // A CT above a long bar, the relay it is wired to below the bar.
    const ct = node("ct", "ct", 480, 130);
    const relay = node("r", "relay", 410, 430);
    const bar = node("bus", "bus", 100, 290, { size: 900 });
    const wire = edge("s", ["ct", "s"], ["r", "i"], "signal");
    const points = wirePolyline([bar, ct, relay], wire)!;
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual(port(ct, "s"));
    expect(points.at(-1)).toEqual(port(relay, "i"));
    const line = symbolRect(bar);
    // No corner of the wire lies on the bar, and exactly one leg passes it: an upright one.
    expect(points.filter((point) => point.y === line.y)).toEqual([]);
    const across = points.flatMap((point, index) => {
      const next = points[index + 1];
      return next && Math.min(point.y, next.y) < line.y && Math.max(point.y, next.y) > line.y ? [[point, next] as const] : [];
    });
    expect(across).toHaveLength(1);
    expect(across[0]![0].x).toBe(across[0]![1].x);
  });

  it("still keeps clear of the other symbols when it has to cross a bar", () => {
    const ct = node("ct", "ct", 480, 130);
    const relay = node("r", "relay", 410, 430);
    const bar = node("bus", "bus", 100, 290, { size: 900 });
    // Stands where the plain route comes down from the CT.
    const inTheWay = node("ld", "load", 460, 200);
    const wire = edge("s", ["ct", "s"], ["r", "i"], "signal");
    const nodes = [bar, ct, relay, inTheWay];
    const points = wirePolyline(nodes, wire)!;
    expect(orthogonal(points)).toBe(true);
    const avoid = avoidFor(ct, relay, [inTheWay]);
    expect(routeHits(points, avoid).hard).toBe(0);
    // The bar is crossed once.
    const line = symbolRect(bar);
    const legs = points.filter((point, index) => {
      const next = points[index + 1];
      return next !== undefined && Math.min(point.y, next.y) <= line.y && Math.max(point.y, next.y) >= line.y;
    });
    expect(legs).toHaveLength(1);
  });

  it("goes round the end of a bar that is short enough rather than across it", () => {
    const ct = node("ct", "ct", 480, 130);
    const relay = node("r", "relay", 410, 430);
    const bar = node("bus", "bus", 420, 290); // 200 long: its left end is within reach
    const wire = edge("s", ["ct", "s"], ["r", "i"], "signal");
    const points = wirePolyline([bar, ct, relay], wire)!;
    expect(crossings(points, bar)).toBe(0);
    const avoid = avoidFor(ct, relay, [bar]);
    expect(routeHits(points, avoid).hard).toBe(0);
  });

  it("passes a name tag on the side where the tag is not, when that costs no more", () => {
    // Bus port to bus port with a detour either left or right; the tag of the breaker stands to the right.
    const upper = node("u", "breaker", 400, 40, { name: "CB-UPPER-FEEDER" });
    const lower = node("l", "breaker", 400, 200);
    const wire = edge("w", ["u", "a"], ["l", "a"]); // both upper terminals: the wire must go round the upper breaker
    const nodes = [upper, lower];
    const points = wirePolyline(nodes, wire)!;
    expect(orthogonal(points)).toBe(true);
    const tag = labelRect(upper)!;
    const overTag = points.some(
      (point, index) => index + 1 < points.length && segmentHits(point, points[index + 1] as Point, tag, 0),
    );
    expect(overTag).toBe(false);
    expect(crossings(points.slice(1, -1), upper)).toBe(0);
  });

  it("stays quick and falls back to the plain route when the area to search is very large", () => {
    const a = node("a", "breaker", 0, 0);
    const b = node("b", "breaker", 40_000, 30_000);
    const crowd: Node[] = [];
    for (let index = 0; index < 400; index++) crowd.push(node(`n${index}`, "load", 100 + (index % 40) * 900, 200 + Math.floor(index / 40) * 2500));
    const nodes = [a, b, ...crowd];
    const started = performance.now();
    const points = wirePolyline(nodes, edge("w", ["a", "b"], ["b", "a"]))!;
    expect(performance.now() - started).toBeLessThan(1500);
    expect(orthogonal(points)).toBe(true);
    expect(points[0]).toEqual(port(a, "b"));
    expect(points.at(-1)).toEqual(port(b, "a"));
  });
});

describe("the route of a wire is worked out once", () => {
  const cb = node("cb", "breaker", 90, 0);
  const gen = node("g", "syncGenerator", 80, 300);
  const far = node("far", "load", 2000, 2000);
  const wire = edge("w", ["cb", "b"], ["g", "t"]);

  it("returns the same object while nothing near the wire changes", () => {
    const nodes = [cb, gen, far];
    const first = edgeRoute(nodes, wire);
    expect(edgeRoute(nodes, wire)).toBe(first);
    // A component far away moves: a new node list, the same route object.
    const moved = [cb, gen, { ...far, x: 2100 }];
    expect(edgeRoute(moved, wire)).toBe(first);
    // A component moves near the wire without touching its route: still the same object.
    const beside = [cb, gen, { ...far, x: 300, y: 100 }];
    expect(edgeRoute(beside, wire)).toBe(first);
  });

  it("follows the components it joins and what moves into its way", () => {
    const nodes = [cb, gen, far];
    const first = edgeRoute(nodes, wire)!;
    const dragged = [cb, { ...gen, x: 200 }, far];
    const second = edgeRoute(dragged, wire)!;
    expect(second).not.toBe(first);
    expect(second.points.at(-1)).toEqual({ x: 220, y: 300 });
    // Something is dropped onto the straight run.
    const blocker = { ...far, x: 80, y: 140 };
    const blocked = edgeRoute([cb, gen, blocker], wire)!;
    expect(crossings(blocked.points, blocker)).toBe(0);
    expect(blocked.points.length).toBeGreaterThan(2);
  });

  it("is null for a wire whose component is missing", () => {
    expect(edgeRoute([cb], wire)).toBeNull();
    expect(wirePolyline([cb], wire)).toBeNull();
  });

  it("is what the hit test of the store uses", () => {
    const inTheWay = node("t", "transformer2W", 80, 120);
    const nodes = [cb, gen, inTheWay];
    const points = wirePolyline(nodes, wire)!;
    const middle = points[Math.floor(points.length / 2)]!;
    const project = { nodes, edges: [wire] } as unknown as Parameters<typeof findPowerWireAt>[0];
    expect(findPowerWireAt(project, middle, 2)?.edge).toBe(wire);
    // Where the straight line would have been (inside the transformer) there is no wire now.
    expect(findPowerWireAt(project, { x: 100, y: 150 }, 2)).toBeNull();
  });
});
