import { describe, expect, it } from "vitest";
import { node, project, edge } from "../test/fixtures";
import { COMPONENT_TYPES } from "./catalog";
import {
  busAnchor,
  labelSide,
  nearestOnPolyline,
  nodeCenter,
  nodePorts,
  nodeSize,
  normalizeRotation,
  pathData,
  pointOnBus,
  portAnchor,
  rotatedNode,
  rotateLocal,
  rotateSide,
  routeWire,
  simplifyPath,
  snap,
  wireAnchors,
  type Anchor,
  type Point,
} from "./geometry";
import { findPowerWireAt, wirePolyline } from "./routing";

const port = (n: ReturnType<typeof node>, id: string) => {
  const found = nodePorts(n).find((p) => p.id === id);
  if (!found) throw new Error(`no port ${id}`);
  return { x: found.x, y: found.y, side: found.side };
};

function isOrthogonal(points: Point[]): boolean {
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1] as Point;
    const b = points[i] as Point;
    if (a.x !== b.x && a.y !== b.y) return false;
  }
  return true;
}

describe("rotation", () => {
  it("normalises any angle to a quarter turn", () => {
    expect(normalizeRotation(0)).toBe(0);
    expect(normalizeRotation(90)).toBe(90);
    expect(normalizeRotation(360)).toBe(0);
    expect(normalizeRotation(450)).toBe(90);
    expect(normalizeRotation(-90)).toBe(270);
    expect(normalizeRotation(100)).toBe(90);
    expect(normalizeRotation(Number.NaN)).toBe(0);
  });

  it("turns sides clockwise", () => {
    expect(rotateSide("top", 90)).toBe("right");
    expect(rotateSide("right", 90)).toBe("bottom");
    expect(rotateSide("left", 180)).toBe("right");
    expect(rotateSide("top", 270)).toBe("left");
  });

  it("maps points of the unrotated symbol into the rotated box", () => {
    const base = { w: 40, h: 60 };
    expect(rotateLocal({ x: 20, y: 0 }, base, 0)).toEqual({ x: 20, y: 0 });
    expect(rotateLocal({ x: 20, y: 0 }, base, 90)).toEqual({ x: 60, y: 20 });
    expect(rotateLocal({ x: 20, y: 0 }, base, 180)).toEqual({ x: 20, y: 60 });
    expect(rotateLocal({ x: 20, y: 0 }, base, 270)).toEqual({ x: 0, y: 20 });
    // Four quarter turns bring every corner back.
    expect(rotateLocal({ x: 0, y: 0 }, base, 90)).toEqual({ x: 60, y: 0 });
    expect(rotateLocal({ x: 40, y: 60 }, base, 90)).toEqual({ x: 0, y: 40 });
  });

  it("rotates ports with the symbol: transformer", () => {
    const t = node("t1", "transformer2W", 100, 100);
    expect(nodeSize(t)).toEqual({ w: 40, h: 60 });
    expect(port(t, "hv")).toEqual({ x: 20, y: 0, side: "top" });
    expect(port(t, "lv")).toEqual({ x: 20, y: 60, side: "bottom" });

    const quarter = { ...t, rotation: 90 };
    expect(nodeSize(quarter)).toEqual({ w: 60, h: 40 });
    expect(port(quarter, "hv")).toEqual({ x: 60, y: 20, side: "right" });
    expect(port(quarter, "lv")).toEqual({ x: 0, y: 20, side: "left" });

    const half = { ...t, rotation: 180 };
    expect(port(half, "hv")).toEqual({ x: 20, y: 60, side: "bottom" });
    expect(port(half, "lv")).toEqual({ x: 20, y: 0, side: "top" });

    const threeQuarter = { ...t, rotation: 270 };
    expect(port(threeQuarter, "hv")).toEqual({ x: 0, y: 20, side: "left" });
    expect(port(threeQuarter, "lv")).toEqual({ x: 60, y: 20, side: "right" });
  });

  it("rotates ports with the symbol: CT with its signal port", () => {
    const ct = node("ct1", "ct", 0, 0);
    expect(port(ct, "s")).toEqual({ x: 0, y: 20, side: "left" });
    expect(port({ ...ct, rotation: 90 }, "s")).toEqual({ x: 20, y: 0, side: "top" });
    expect(port({ ...ct, rotation: 180 }, "s")).toEqual({ x: 40, y: 20, side: "right" });
    expect(port({ ...ct, rotation: 270 }, "s")).toEqual({ x: 20, y: 40, side: "bottom" });
    expect(port({ ...ct, rotation: 270 }, "a")).toEqual({ x: 0, y: 20, side: "left" });
  });

  it("keeps the centre and the grid when a node is turned", () => {
    for (const type of COMPONENT_TYPES) {
      if (type === "bus") continue;
      let current = node("n", type, 130, 270);
      const centre = nodeCenter(current);
      for (let turn = 1; turn <= 4; turn++) {
        current = rotatedNode(current);
        expect(current.rotation).toBe((turn * 90) % 360);
        expect(nodeCenter(current), `${type} turn ${turn}`).toEqual(centre);
        expect(current.x % 10).toBe(0);
        expect(current.y % 10).toBe(0);
        for (const p of nodePorts(current)) {
          expect((current.x + p.x) % 10).toBe(0);
          expect((current.y + p.y) % 10).toBe(0);
        }
      }
      expect(current).toEqual(node("n", type, 130, 270));
    }
  });

  it("turns a bus between horizontal and vertical about its centre", () => {
    const bus = node("b", "bus", 100, 200, { size: 200 });
    expect(nodeSize(bus)).toEqual({ w: 200, h: 20 });
    const turned = rotatedNode(bus);
    expect(turned.rotation).toBe(90);
    expect(nodeSize(turned)).toEqual({ w: 20, h: 200 });
    expect(nodeCenter(turned)).toEqual(nodeCenter(bus));
  });

  it("puts the name tag on a side without ports", () => {
    expect(labelSide(node("t", "transformer2W", 0, 0))).toBe("right");
    expect(labelSide(node("t", "transformer2W", 0, 0, { rotation: 90 }))).toBe("top");
    expect(labelSide(node("c", "ct", 0, 0))).toBe("right");
    expect(labelSide(node("r", "relay", 0, 0))).toBe("left");
    expect(labelSide(node("g", "syncGenerator", 0, 0))).toBe("right");
  });
});

describe("bus attachment point", () => {
  const bus = node("bus", "bus", 100, 200, { size: 200 }); // bar from x=100 to 300 on y=210

  it("drops straight down to a component below the bar", () => {
    expect(busAnchor(bus, { x: 150, y: 300 })).toEqual({ x: 150, y: 210, side: "bottom" });
    expect(busAnchor(bus, { x: 150, y: 100 })).toEqual({ x: 150, y: 210, side: "top" });
  });

  it("follows the component as it moves along the bar", () => {
    for (const x of [100, 120, 200, 290, 300]) {
      expect(busAnchor(bus, { x, y: 400 })).toEqual({ x, y: 210, side: "bottom" });
    }
  });

  it("clamps to the ends of the bar", () => {
    expect(busAnchor(bus, { x: 40, y: 400 })).toEqual({ x: 100, y: 210, side: "bottom" });
    expect(busAnchor(bus, { x: 500, y: 400 })).toEqual({ x: 300, y: 210, side: "bottom" });
    expect(busAnchor(bus, { x: 500, y: 0 })).toEqual({ x: 300, y: 210, side: "top" });
  });

  it("leaves from the end of the bar toward a point beside it", () => {
    expect(busAnchor(bus, { x: 400, y: 210 })).toEqual({ x: 300, y: 210, side: "right" });
    expect(busAnchor(bus, { x: 20, y: 212 })).toEqual({ x: 100, y: 210, side: "left" });
  });

  it("works the same for a vertical bus", () => {
    const vertical = node("v", "bus", 100, 100, { size: 200, rotation: 90 }); // bar x=110, y from 100 to 300
    expect(busAnchor(vertical, { x: 300, y: 150 })).toEqual({ x: 110, y: 150, side: "right" });
    expect(busAnchor(vertical, { x: 0, y: 150 })).toEqual({ x: 110, y: 150, side: "left" });
    expect(busAnchor(vertical, { x: 300, y: 20 })).toEqual({ x: 110, y: 100, side: "right" });
    expect(busAnchor(vertical, { x: 300, y: 900 })).toEqual({ x: 110, y: 300, side: "right" });
    expect(busAnchor(vertical, { x: 110, y: 400 })).toEqual({ x: 110, y: 300, side: "bottom" });
  });

  it("knows when a point lies on the bar", () => {
    expect(pointOnBus(bus, { x: 150, y: 210 })).toBe(true);
    expect(pointOnBus(bus, { x: 100, y: 200 })).toBe(true);
    expect(pointOnBus(bus, { x: 300, y: 220 })).toBe(true);
    expect(pointOnBus(bus, { x: 310, y: 210 })).toBe(false);
    expect(pointOnBus(bus, { x: 150, y: 230 })).toBe(false);
  });

  it("gives a component under the bus a straight vertical wire", () => {
    const breaker = node("cb", "breaker", 140, 260); // port a at (150, 260)
    const anchors = wireAnchors(breaker, "a", bus, "p0");
    expect(anchors).toEqual({ from: { x: 150, y: 260, side: "top" }, to: { x: 150, y: 210, side: "bottom" } });
    const nodes = [bus, breaker];
    expect(wirePolyline(nodes, edge("e", ["cb", "a"], ["bus", "p0"]))).toEqual([
      { x: 150, y: 260 },
      { x: 150, y: 210 },
    ]);
    // Stored the other way round, the wire is the same line.
    expect(wirePolyline(nodes, edge("e", ["bus", "p0"], ["cb", "a"]))).toEqual([
      { x: 150, y: 210 },
      { x: 150, y: 260 },
    ]);
  });

  it("joins two buses at their nearest points", () => {
    const lower = node("lower", "bus", 150, 400, { size: 100 }); // x 150..250, y 410
    const anchors = wireAnchors(bus, "p0", lower, "p0");
    expect(anchors?.from.y).toBe(210);
    expect(anchors?.to.y).toBe(410);
    expect(anchors?.from.x).toBe(anchors?.to.x);
    expect(anchors?.from.side).toBe("bottom");
    expect(anchors?.to.side).toBe("top");
  });

  it("returns the port position for ordinary components and null for unknown ports", () => {
    const g = node("g", "syncGenerator", 100, 100);
    expect(portAnchor(g, "t")).toEqual({ x: 120, y: 100, side: "top" });
    expect(portAnchor(g, "n")).toEqual({ x: 120, y: 140, side: "bottom" });
    expect(portAnchor(g, "nope")).toBeNull();
    // Every port name is a terminal of a bus: the engine reads a bus as one node whatever its ports are called.
    expect(portAnchor(bus, "t")).not.toBeNull();
    expect(portAnchor(bus, "p7")).not.toBeNull();
  });
});

describe("wire routing", () => {
  const route = (from: Anchor, to: Anchor) => routeWire(from, to);

  it("draws one straight segment between aligned ports that face each other", () => {
    expect(route({ x: 0, y: 0, side: "bottom" }, { x: 0, y: 100, side: "top" })).toEqual([
      { x: 0, y: 0 },
      { x: 0, y: 100 },
    ]);
    expect(route({ x: 0, y: 0, side: "right" }, { x: 15, y: 0, side: "left" })).toEqual([
      { x: 0, y: 0 },
      { x: 15, y: 0 },
    ]);
  });

  it("steps between offset ports that face each other", () => {
    const path = route({ x: 0, y: 0, side: "bottom" }, { x: 100, y: 100, side: "top" });
    expect(path).toEqual([
      { x: 0, y: 0 },
      { x: 0, y: 50 },
      { x: 100, y: 50 },
      { x: 100, y: 100 },
    ]);
  });

  it("shares a short gap between two facing ports", () => {
    const path = route({ x: 0, y: 0, side: "bottom" }, { x: 30, y: 10, side: "top" });
    expect(path).toEqual([
      { x: 0, y: 0 },
      { x: 0, y: 5 },
      { x: 30, y: 5 },
      { x: 30, y: 10 },
    ]);
  });

  it("is orthogonal, starts and ends on the ports and never doubles back", () => {
    const sides = ["top", "right", "bottom", "left"] as const;
    const targets: Point[] = [
      { x: 100, y: 100 },
      { x: -100, y: 100 },
      { x: 100, y: -100 },
      { x: -100, y: -100 },
      { x: 0, y: 100 },
      { x: 100, y: 0 },
      { x: 0, y: -100 },
      { x: -100, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ];
    for (const a of sides) {
      for (const b of sides) {
        for (const target of targets) {
          const from: Anchor = { x: 0, y: 0, side: a };
          const to: Anchor = { ...target, side: b };
          const path = route(from, to);
          const label = `${a} -> ${b} at ${target.x},${target.y}`;
          expect(path[0], label).toEqual({ x: 0, y: 0 });
          expect(path[path.length - 1], label).toEqual(target);
          expect(isOrthogonal(path), label).toBe(true);
          expect(simplifyPath(path), label).toEqual(path);
          expect(path.length, label).toBeLessThanOrEqual(6);
        }
      }
    }
  });

  it("leaves each port in the direction it faces", () => {
    const path = route({ x: 0, y: 0, side: "top" }, { x: 100, y: 100, side: "bottom" });
    expect(path[1]).toEqual({ x: 0, y: -10 });
    expect(path[path.length - 2]).toEqual({ x: 100, y: 110 });
  });

  it("returns a degenerate segment for coincident ports", () => {
    expect(route({ x: 5, y: 5, side: "top" }, { x: 5, y: 5, side: "bottom" })).toEqual([
      { x: 5, y: 5 },
      { x: 5, y: 5 },
    ]);
  });

  it("detects paths that double back", () => {
    expect(simplifyPath([{ x: 0, y: 0 }, { x: 0, y: 10 }, { x: 0, y: 5 }])).toBeNull();
    expect(simplifyPath([{ x: 0, y: 0 }, { x: 0, y: 10 }, { x: 0, y: 10 }, { x: 0, y: 20 }])).toEqual([
      { x: 0, y: 0 },
      { x: 0, y: 20 },
    ]);
  });

  it("writes SVG path data", () => {
    expect(pathData([{ x: 0, y: 0 }, { x: 0, y: 50 }, { x: 100, y: 50 }])).toBe("M0 0 L0 50 L100 50");
  });
});

describe("hit testing", () => {
  it("finds the nearest point of a polyline", () => {
    const points = [
      { x: 0, y: 0 },
      { x: 0, y: 100 },
      { x: 100, y: 100 },
    ];
    expect(nearestOnPolyline(points, { x: 4, y: 40 })).toEqual({
      distance: 4,
      index: 0,
      point: { x: 0, y: 40 },
      horizontal: false,
    });
    const second = nearestOnPolyline(points, { x: 60, y: 97 });
    expect(second?.index).toBe(1);
    expect(second?.horizontal).toBe(true);
    expect(second?.point).toEqual({ x: 60, y: 100 });
    expect(nearestOnPolyline([{ x: 0, y: 0 }], { x: 0, y: 0 })).toBeNull();
  });

  it("finds the power wire under a point and ignores signal wires", () => {
    const a = node("a", "breaker", 90, 0); // b at (100, 40)
    const b = node("b", "breaker", 90, 200); // a at (100, 200)
    const ct = node("ct", "ct", 200, 0);
    const relay = node("r", "relay", 100, 300);
    const p = project(
      [a, b, ct, relay],
      [edge("power", ["a", "b"], ["b", "a"]), edge("sig", ["ct", "s"], ["r", "i"], "signal")],
    );
    const hit = findPowerWireAt(p, { x: 103, y: 120 }, 8);
    expect(hit?.edge.id).toBe("power");
    expect(hit?.point).toEqual({ x: 100, y: 120 });
    expect(hit?.horizontal).toBe(false);
    expect(findPowerWireAt(p, { x: 120, y: 120 }, 8)).toBeNull();
    expect(findPowerWireAt({ ...p, edges: [p.edges[1]!] }, { x: 103, y: 120 }, 400)).toBeNull();
  });
});

describe("snap", () => {
  it("rounds to the grid without producing negative zero", () => {
    expect(snap(14)).toBe(10);
    expect(snap(15)).toBe(20);
    expect(snap(-14)).toBe(-10);
    expect(Object.is(snap(-4), 0)).toBe(true);
  });
});
