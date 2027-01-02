import { describe, expect, it } from "vitest";
import type { Component, ElementOverride, Project } from "../engine/bindings";
import { defaultComponent, DEFAULTS, edge, element, emptyProject, node, place, project } from "../test/fixtures";
import { nodePorts } from "./geometry";
import { wirePolyline } from "./routing";
import {
  autoConnect,
  connect,
  connectNearest,
  copyElements,
  createNode,
  deleteElements,
  elementIds,
  insertOnWire,
  moveNodes,
  newElementId,
  NO_ROOM_ON_WIRE,
  pasteClip,
  placeComponent,
  planAutoConnect,
  reconnect,
  replaceNode,
  resizeBus,
  rotateNodes,
  translateNodes,
} from "./ops";
import { labelRect, symbolRect } from "./routing";

const ids = (p: Project) => p.nodes.map((n) => n.id);

/** An override of the user with nothing entered but its kind. */
const OVERRIDE: ElementOverride = {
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
const result = (r: ReturnType<typeof connect>) => {
  if ("error" in r) throw new Error(r.error);
  return r;
};

describe("placing", () => {
  it("creates a node from the engine defaults, centred on the pointer and snapped", () => {
    const n = createNode(emptyProject(), DEFAULTS, "transformer2W", { x: 203, y: 298 });
    expect(n.name).toBe("T1");
    expect({ x: n.x, y: n.y }).toEqual({ x: 180, y: 270 });
    expect(n.rotation).toBe(0);
    expect(n.size).toBeNull();
    expect(n.notes).toBe("");
    expect(n.component).toEqual(defaultComponent("transformer2W"));
    expect(n.component).not.toBe(DEFAULTS.find((c) => c.type === "transformer2W"));
    expect(n.id).toMatch(/^n_[a-z0-9]{8}$/);
    // Key order follows the engine's file format.
    expect(Object.keys(n)).toEqual(["id", "name", "x", "y", "rotation", "size", "notes", "component"]);
  });

  it("gives a bus its default length", () => {
    expect(createNode(emptyProject(), DEFAULTS, "bus", { x: 0, y: 0 }).size).toBe(200);
  });

  it("fails loudly when the engine supplied no default for a kind", () => {
    expect(() => createNode(emptyProject(), [], "bus", { x: 0, y: 0 })).toThrow();
  });
});

describe("connecting", () => {
  const base = project([node("bus", "bus", 0, 0), node("g", "syncGenerator", 0, 100), node("cb", "breaker", 100, 100)]);

  it("adds a wire with a fresh id and the next free bus port", () => {
    const first = result(connect(base, { node: "cb", port: "a" }, { node: "bus", port: "bus" }));
    expect(first.project.edges).toHaveLength(1);
    expect(first.project.edges[0]).toMatchObject({
      kind: "power",
      from: { node: "cb", port: "a" },
      to: { node: "bus", port: "p0" },
    });
    expect(first.project.edges[0]?.id).toMatch(/^e_[a-z0-9]{8}$/);
    const second = result(connect(first.project, { node: "g", port: "t" }, { node: "bus", port: "bus" }));
    expect(second.project.edges[1]?.to).toEqual({ node: "bus", port: "p1" });
    // A new wire has no corners of its own: the editor routes it.
    expect(Object.keys(second.project.edges[1]!)).toEqual(["id", "kind", "from", "to", "waypoints"]);
    expect(second.project.edges[1]?.waypoints).toEqual([]);
  });

  it("refuses what the rules refuse and leaves the project alone", () => {
    const refused = connect(base, { node: "cb", port: "a" }, { node: "cb", port: "b" });
    expect("error" in refused).toBe(true);
    const once = result(connect(base, { node: "cb", port: "b" }, { node: "g", port: "t" })).project;
    expect("error" in connect(once, { node: "g", port: "t" }, { node: "cb", port: "b" })).toBe(true);
  });

  it("moves a wire end to another port", () => {
    const wired = project(base.nodes, [edge("e1", ["cb", "a"], ["bus", "p0"])]);
    const moved = result(reconnect(wired, "e1", "to", { node: "g", port: "t" }));
    expect(moved.project.edges).toEqual([edge("e1", ["cb", "a"], ["g", "t"])]);
    const movedFrom = result(reconnect(wired, "e1", "from", { node: "g", port: "t" }));
    expect(movedFrom.project.edges).toEqual([edge("e1", ["g", "t"], ["bus", "p0"])]);
    // Dropping it back where it was changes nothing.
    expect(result(reconnect(wired, "e1", "to", { node: "bus", port: "bus" })).project).toBe(wired);
    expect("error" in reconnect(wired, "e1", "to", { node: "cb", port: "b" })).toBe(true);
    expect("error" in reconnect(wired, "gone", "to", { node: "g", port: "t" })).toBe(true);
  });
});

describe("inserting a series component into a wire", () => {
  // bus at y=10 (bar from x=0..200), generator below with its terminal at (100, 300)
  const bus = node("bus", "bus", 0, 0);
  const gen = node("g", "syncGenerator", 80, 300);
  const base = project([bus, gen], [edge("w", ["bus", "p0"], ["g", "t"])]);

  it("splits the wire in two and puts the component on it", () => {
    const placed = placeComponent(base, DEFAULTS, "breaker", { x: 103, y: 152 });
    const cb = placed.project.nodes.find((n) => n.component.type === "breaker")!;
    expect(placed.select).toEqual({ nodes: [cb.id], edges: [] });
    expect(cb.rotation).toBe(0);
    // Centred on the wire (x = 100) and snapped along it.
    expect({ x: cb.x, y: cb.y }).toEqual({ x: 90, y: 130 });
    expect(placed.project.edges).toHaveLength(2);
    const [first, second] = placed.project.edges;
    expect(first).toEqual({
      id: "w",
      kind: "power",
      from: { node: "bus", port: "p0" },
      to: { node: cb.id, port: "a" },
      waypoints: [],
    });
    expect(second).toMatchObject({ kind: "power", from: { node: cb.id, port: "b" }, to: { node: "g", port: "t" } });
    expect(second?.id).not.toBe("w");
    // Both halves are straight vertical runs through the breaker terminals.
    const nodes = placed.project.nodes;
    expect(wirePolyline(nodes, first!)).toEqual([{ x: 100, y: 10 }, { x: 100, y: 130 }]);
    expect(wirePolyline(nodes, second!)).toEqual([{ x: 100, y: 170 }, { x: 100, y: 300 }]);
  });

  it("keeps the upper terminal toward the upper end when the wire is stored bottom-up", () => {
    const reversed = project([bus, gen], [edge("w", ["g", "t"], ["bus", "p0"])]);
    const placed = placeComponent(reversed, DEFAULTS, "transformer2W", { x: 100, y: 150 });
    const t = placed.project.nodes.find((n) => n.component.type === "transformer2W")!;
    expect(t.rotation).toBe(0);
    expect(placed.project.edges).toEqual([
      { id: "w", kind: "power", from: { node: "g", port: "t" }, to: { node: t.id, port: "lv" }, waypoints: [] },
      expect.objectContaining({ from: { node: t.id, port: "hv" }, to: { node: "bus", port: "p0" } }),
    ]);
  });

  it("turns the component to lie along a horizontal run", () => {
    const left = node("a", "breaker", 0, 0, { rotation: 90 }); // ports: a right (40,10), b left (0,10)
    const right = node("b", "breaker", 200, 0, { rotation: 90 }); // b left at (200, 10)
    const wired = project([left, right], [edge("w", ["a", "a"], ["b", "b"])]);
    const placed = placeComponent(wired, DEFAULTS, "ct", { x: 120, y: 12 });
    const ct = placed.project.nodes.find((n) => n.component.type === "ct")!;
    expect(ct.rotation).toBe(270);
    const ports = Object.fromEntries(nodePorts(ct).map((p) => [p.id, { x: ct.x + p.x, y: ct.y + p.y }]));
    expect(ports.a).toEqual({ x: 100, y: 10 });
    expect(ports.b).toEqual({ x: 140, y: 10 });
    expect(placed.project.edges[0]).toMatchObject({ from: { node: "a", port: "a" }, to: { node: ct.id, port: "a" } });
    expect(placed.project.edges[1]).toMatchObject({ from: { node: ct.id, port: "b" }, to: { node: "b", port: "b" } });
  });

  it("only inserts series devices, and only on power wires", () => {
    const generator = createNode(base, DEFAULTS, "syncGenerator", { x: 100, y: 150 });
    expect(insertOnWire(base, generator, { x: 100, y: 150 })).toBeNull();
    const breaker = createNode(base, DEFAULTS, "breaker", { x: 500, y: 150 });
    expect(insertOnWire(base, breaker, { x: 500, y: 150 })).toBeNull();

    const signalOnly = project(
      [node("ct", "ct", 100, 0), node("r", "relay", 0, 200)],
      [edge("s", ["ct", "s"], ["r", "i"], "signal")],
    );
    const dropped = placeComponent(signalOnly, DEFAULTS, "breaker", { x: 60, y: 20 });
    expect(dropped.project.edges).toEqual(signalOnly.edges);
  });

  it("keeps a lead of one grid step at each end of the run, however near the end it is dropped", () => {
    // The run goes from y=10 (bus) to y=300 (generator terminal); a breaker is 40 long.
    const top = placeComponent(base, DEFAULTS, "breaker", { x: 100, y: 14 });
    const cbTop = top.project.nodes.find((n) => n.component.type === "breaker")!;
    expect(cbTop.y).toBe(20); // 10 below the bar, not on it
    expect(top.notice).toBeUndefined();
    const bottom = placeComponent(base, DEFAULTS, "breaker", { x: 100, y: 298 });
    const cbBottom = bottom.project.nodes.find((n) => n.component.type === "breaker")!;
    expect(cbBottom.y + 40).toBe(290); // 10 above the generator terminal
    for (const placed of [top, bottom]) {
      for (const wire of placed.project.edges) {
        const line = wirePolyline(placed.project.nodes, wire)!;
        expect(Math.abs(line[0]!.y - line[line.length - 1]!.y)).toBeGreaterThanOrEqual(10);
      }
    }
  });

  it("does not squeeze a component into a run that is too short for it", () => {
    // Two breakers in line, 40 apart: a third (40 long) needs 60.
    const upper = node("u", "breaker", 90, 0);
    const lower = node("l", "breaker", 90, 80);
    const tight = project([upper, lower], [edge("w", ["u", "b"], ["l", "a"])]);
    const created = createNode(tight, DEFAULTS, "breaker", { x: 100, y: 60 });
    expect(insertOnWire(tight, created, { x: 100, y: 60 })).toBe("no-room");

    const placed = placeComponent(tight, DEFAULTS, "breaker", { x: 100, y: 60 });
    expect(placed.notice).toBe(NO_ROOM_ON_WIRE);
    // The wire is left whole and the new component is not wired into it.
    expect(placed.project.edges).toEqual(tight.edges);
    expect(placed.project.nodes).toHaveLength(3);
    expect(placed.select?.nodes).toHaveLength(1);

    // With exactly enough room (60) it goes in, with a 10 lead on each side.
    const roomy = project([upper, node("l", "breaker", 90, 100)], [edge("w", ["u", "b"], ["l", "a"])]);
    const fits = placeComponent(roomy, DEFAULTS, "breaker", { x: 100, y: 70 });
    const cb = fits.project.nodes[2]!;
    expect({ x: cb.x, y: cb.y }).toEqual({ x: 90, y: 50 });
    expect(fits.notice).toBeUndefined();
    expect(fits.project.edges).toHaveLength(2);
  });

  it("does not put the component on top of another symbol", () => {
    // A long run with a load standing right beside it: a breaker's box would cover the load.
    const beside = node("ld", "load", 105, 140);
    const crowded = project([bus, gen, beside], [edge("w", ["bus", "p0"], ["g", "t"])]);
    expect(symbolRect(beside).x).toBeLessThan(110); // the breaker would reach to x = 110
    const placed = placeComponent(crowded, DEFAULTS, "breaker", { x: 100, y: 160 });
    expect(placed.notice).toBe(NO_ROOM_ON_WIRE);
    expect(placed.project.edges).toEqual(crowded.edges);
  });

  it("puts a component that found no room beside the wire: clear of everything, connected to nothing", () => {
    // A grid 50 above a bus. A line (60 long) dropped on the wire between them
    // would, left where it was dropped, reach onto the bar and be wired to it.
    const grid = node("grid", "grid", 280, 40); // terminal at (300, 80)
    const bar = node("bus", "bus", 200, 120); // bar at y = 130, x = 200..400
    const short = project([grid, bar], [edge("w", ["grid", "t"], ["bus", "p0"])]);
    expect(wirePolyline(short.nodes, short.edges[0]!)).toEqual([{ x: 300, y: 80 }, { x: 300, y: 130 }]);

    const placed = placeComponent(short, DEFAULTS, "line", { x: 300, y: 105 });
    expect(placed.notice).toBe(NO_ROOM_ON_WIRE);
    expect(placed.project.edges).toEqual(short.edges);
    const line = placed.project.nodes[2]!;
    expect(placed.select).toEqual({ nodes: [line.id], edges: [] });
    // Turned as it would lie on the wire, on the grid, near the drop.
    expect(line.rotation).toBe(0);
    expect([line.x % 10, line.y % 10]).toEqual([0, 0]);
    expect(Math.hypot(line.x + 10 - 300, line.y + 30 - 105)).toBeLessThanOrEqual(80);
    // Off the wire, off the grid symbol, and no terminal on the bar.
    const box = symbolRect(line);
    expect(box.x >= 305 || box.x + box.w <= 295).toBe(true);
    const gridBox = symbolRect(grid);
    const apart = (a: typeof box, b: typeof box) => a.x >= b.x + b.w || b.x >= a.x + a.w || a.y >= b.y + b.h || b.y >= a.y + a.h;
    expect(apart(box, gridBox)).toBe(true);
    expect(box.y + box.h < 120 || box.y > 140).toBe(true);
    // Not on the name of the grid or of the bus, and its own name not over theirs.
    const tag = labelRect(line)!;
    for (const other of [grid, bar]) {
      const name = labelRect(other)!;
      expect(apart(box, name), `on the name of ${other.name}`).toBe(true);
      expect(apart(tag, name), `name over the name of ${other.name}`).toBe(true);
      expect(apart(tag, symbolRect(other)), `name over ${other.name}`).toBe(true);
    }
    // Dropping it there by hand would not connect it either.
    expect(planAutoConnect(placed.project, new Set([line.id])).connections).toEqual([]);
    // The wire it was aimed at is drawn as before.
    expect(wirePolyline(placed.project.nodes, short.edges[0]!)).toEqual([{ x: 300, y: 80 }, { x: 300, y: 130 }]);

    // The same along a horizontal run.
    const left = node("a", "breaker", 0, 0, { rotation: 90 }); // terminal a at (40, 10)
    const right = node("b", "breaker", 80, 0, { rotation: 90 }); // terminal b at (80, 10)
    const tight = project([left, right], [edge("w", ["a", "a"], ["b", "b"])]);
    const beside = placeComponent(tight, DEFAULTS, "ct", { x: 60, y: 10 });
    expect(beside.notice).toBe(NO_ROOM_ON_WIRE);
    expect(beside.project.edges).toEqual(tight.edges);
    const ct = beside.project.nodes[2]!;
    expect(ct.rotation).toBe(270);
    const ctBox = symbolRect(ct);
    for (const other of [left, right]) expect(apart(ctBox, symbolRect(other))).toBe(true);
    expect(ctBox.y >= 15 || ctBox.y + ctBox.h <= 5).toBe(true);
  });

  it("preserves everything else in the project", () => {
    const placed = placeComponent(base, DEFAULTS, "line", { x: 100, y: 150 });
    expect(placed.project.info).toBe(base.info);
    expect(placed.project.nodes.slice(0, 2)).toEqual(base.nodes);
  });
});

describe("connecting on drop or move", () => {
  const bus = node("bus", "bus", 0, 100); // bar y=110, x 0..200

  it("connects a free power port that lands on a bus bar", () => {
    const base = project([bus]);
    // Generator dropped so its terminal (top centre) is on the bar.
    const placed = placeComponent(base, DEFAULTS, "syncGenerator", { x: 100, y: 130 });
    const g = placed.project.nodes[1]!;
    expect({ x: g.x + 20, y: g.y }).toEqual({ x: 100, y: 110 });
    expect(placed.project.edges).toEqual([
      expect.objectContaining({ kind: "power", from: { node: g.id, port: "t" }, to: { node: "bus", port: "p0" } }),
    ]);
  });

  it("connects two free power ports within the snap radius", () => {
    const cb = node("cb", "breaker", 90, 200); // b at (100, 240)
    const base = project([cb]);
    const placed = placeComponent(base, DEFAULTS, "syncGenerator", { x: 100, y: 270 }); // terminal at (100, 250)
    expect(placed.project.edges).toEqual([
      expect.objectContaining({ from: { node: placed.project.nodes[1]!.id, port: "t" }, to: { node: "cb", port: "b" } }),
    ]);
  });

  it("does not connect ports that are too far apart, already connected, or of the wrong kind", () => {
    const cb = node("cb", "breaker", 90, 200);
    const far = placeComponent(project([cb]), DEFAULTS, "syncGenerator", { x: 100, y: 300 });
    expect(far.project.edges).toEqual([]);

    const g = node("g", "syncGenerator", 80, 240); // t at (100, 240) = cb.b
    const taken = project([cb, g, node("x", "load", 300, 300)], [edge("e", ["cb", "b"], ["x", "t"])]);
    expect(autoConnect(taken, new Set(["g"])).edges).toEqual(taken.edges);

    const relay = node("r", "relay", 60, 220); // i at (100, 240): a signal input on a power port
    expect(autoConnect(project([cb, relay]), new Set(["r"])).edges).toEqual([]);
  });

  it("connects components already sitting where a bus is dropped or moved to", () => {
    const g = node("g", "syncGenerator", 80, 110); // t at (100, 110)
    const moved = autoConnect(project([bus, g]), new Set(["bus"]));
    expect(moved.edges).toEqual([
      expect.objectContaining({ from: { node: "g", port: "t" }, to: { node: "bus", port: "p0" } }),
    ]);
  });

  it("does not connect nodes that moved together to each other", () => {
    const cb = node("cb", "breaker", 90, 200);
    const g = node("g", "syncGenerator", 80, 240);
    expect(autoConnect(project([cb, g]), new Set(["cb", "g"])).edges).toEqual([]);
    expect(autoConnect(project([cb, g]), new Set(["g"])).edges).toHaveLength(1);
  });

  it("tells beforehand what a drop would connect, and where", () => {
    const bus = node("bus", "bus", 0, 0);
    const gen = node("g", "syncGenerator", 80, 10); // terminal at (100, 10): on the bar
    const base = project([bus, gen]);
    const plan = planAutoConnect(base, new Set(["g"]));
    expect(plan.connections).toEqual([
      { from: { node: "g", port: "t" }, to: { node: "bus", port: "bus" }, at: { x: 100, y: 10 } },
    ]);
    expect(plan.project.edges).toMatchObject([{ from: { node: "g", port: "t" }, to: { node: "bus", port: "p0" } }]);
    expect(autoConnect(base, new Set(["g"])).edges).toMatchObject(plan.project.edges.map(({ from, to }) => ({ from, to })));
    // Nothing in reach: nothing planned, same project.
    const far = project([bus, node("g", "syncGenerator", 80, 200)]);
    const none = planAutoConnect(far, new Set(["g"]));
    expect(none.connections).toEqual([]);
    expect(none.project).toBe(far);
  });

  it("returns the same project when nothing lands on anything", () => {
    const p = project([bus, node("g", "syncGenerator", 400, 400)]);
    expect(autoConnect(p, new Set(["g"]))).toBe(p);
  });
});

describe("moving, rotating, deleting", () => {
  const base = project(
    [node("bus", "bus", 0, 0), node("g", "syncGenerator", 0, 100), node("cb", "breaker", 100, 100)],
    [edge("e1", ["cb", "a"], ["bus", "p0"]), edge("e2", ["cb", "b"], ["g", "t"])],
  );

  it("moves only what changed and shares the rest", () => {
    const moved = moveNodes(base, new Map([["g", { x: 50, y: 150 }]]));
    expect(moved.nodes[1]).toMatchObject({ id: "g", x: 50, y: 150 });
    expect(moved.nodes[0]).toBe(base.nodes[0]);
    expect(moved.edges).toBe(base.edges);
    expect(moveNodes(base, new Map([["g", { x: 0, y: 100 }]]))).toBe(base);
    expect(translateNodes(base, new Set(["g", "cb"]), 10, 0).nodes.map((n) => n.x)).toEqual([0, 10, 110]);
    expect(translateNodes(base, new Set(), 10, 0)).toBe(base);
  });

  it("rotates the selected nodes by a quarter turn", () => {
    const turned = rotateNodes(base, new Set(["cb"]));
    expect(turned.nodes[2]?.rotation).toBe(90);
    expect(turned.nodes[1]).toBe(base.nodes[1]);
    expect(rotateNodes(base, new Set())).toBe(base);
  });

  it("turns several nodes together as a group, keeping the wiring in shape", () => {
    // A vertical feeder: bus, breaker below it, transformer below the breaker, a load to the side.
    const feeder = project(
      [
        node("bus", "bus", 100, 100),
        node("cb", "breaker", 190, 140),
        node("t", "transformer2W", 180, 200),
        node("ld", "load", 250, 300),
      ],
      [edge("e1", ["cb", "a"], ["bus", "p0"]), edge("e2", ["cb", "b"], ["t", "hv"]), edge("e3", ["t", "lv"], ["ld", "t"])],
    );
    const all = new Set(ids(feeder));
    const shape = (p: Project) =>
      p.edges.map((e) => {
        const line = wirePolyline(p.nodes, e) ?? [];
        const first = line[0]!;
        const last = line[line.length - 1]!;
        // End-to-end length of each wire, whichever way the group faces.
        return Math.hypot(last.x - first.x, last.y - first.y);
      });

    const quarter = rotateNodes(feeder, all);
    expect(quarter.nodes.map((n) => n.rotation)).toEqual([90, 90, 90, 90]);
    // Rigid: every wire is as long as before, and everything is still on the grid.
    expect(shape(quarter)).toEqual(shape(feeder));
    for (const n of quarter.nodes) expect([n.x % 10, n.y % 10]).toEqual([0, 0]);
    // The feeder that ran down the page now runs to the left of the bus.
    const [bus, breaker] = [quarter.nodes[0]!, quarter.nodes[1]!];
    expect(breaker.x).toBeLessThan(bus.x);
    expect(bus.size).toBe(200);

    // Four turns, or one forwards and one back, return every node exactly.
    let around = feeder;
    for (let turn = 0; turn < 4; turn++) around = rotateNodes(around, all);
    expect(around.nodes).toEqual(feeder.nodes);
    expect(rotateNodes(quarter, all, -90).nodes).toEqual(feeder.nodes);
    expect(rotateNodes(rotateNodes(feeder, all, 180), all, 180).nodes).toEqual(feeder.nodes);
    // Nodes outside the selection do not move.
    const part = rotateNodes(feeder, new Set(["cb", "t"]));
    expect(part.nodes[0]).toBe(feeder.nodes[0]);
    expect(part.nodes[3]).toBe(feeder.nodes[3]);
  });

  it("deletes nodes together with the wires attached to them", () => {
    const withoutBreaker = deleteElements(base, new Set(["cb"]), new Set());
    expect(ids(withoutBreaker)).toEqual(["bus", "g"]);
    expect(withoutBreaker.edges).toEqual([]);
    const withoutWire = deleteElements(base, new Set(), new Set(["e1"]));
    expect(ids(withoutWire)).toEqual(["bus", "g", "cb"]);
    expect(withoutWire.edges.map((e) => e.id)).toEqual(["e2"]);
    expect(deleteElements(base, new Set(), new Set())).toBe(base);
    expect(deleteElements(base, new Set(["missing"]), new Set())).toBe(base);
  });

  it("leaves what names a deleted component by its id as it was entered", () => {
    // The interface does not decide what a reference to a missing unit means:
    // the engine reports it, at the field that holds it.
    const transformer = node("t", "transformer2W", 0, 100);
    if (transformer.component.type !== "transformer2W") throw new Error("fixture");
    transformer.component = { ...transformer.component, associatedUnits: ["g1", "g2"] };
    const relay = node("r", "relay", 0, 300);
    if (relay.component.type !== "relay") throw new Error("fixture");
    relay.component = {
      ...relay.component,
      elements: [
        element("el_1", {
          elementOverride: { ...OVERRIDE, unitsBehind: ["g1"] },
        }),
      ],
    };
    const wired = project(
      [node("g1", "syncGenerator", 0, 0), node("g2", "syncGenerator", 100, 0), transformer, relay],
      [edge("w", ["g1", "t"], ["t", "lv"])],
    );

    const next = deleteElements(wired, new Set(["g1"]), new Set());
    expect(next.nodes.map((n) => n.id)).toEqual(["g2", "t", "r"]);
    expect(next.edges).toEqual([]);
    // The transformer and the relay are the same objects: nothing in them was touched.
    expect(next.nodes[1]).toBe(transformer);
    expect(next.nodes[2]).toBe(relay);
    expect(next.operatingConfigurations).toBe(wired.operatingConfigurations);
  });

  it("replaces a node from a dialog and ignores value-equal commits", () => {
    const g = base.nodes[1]!;
    expect(replaceNode(base, { ...g })).toBe(base);
    expect(replaceNode(base, structuredClone(g))).toBe(base);
    const renamed = replaceNode(base, { ...g, name: "GEN-A" });
    expect(renamed.nodes[1]?.name).toBe("GEN-A");
    expect(renamed.nodes[0]).toBe(base.nodes[0]);
    expect(replaceNode(base, { ...g, id: "unknown", name: "X" })).toBe(base);
  });

  it("turns a symbol about its centre when a dialog changes the rotation", () => {
    const t = node("t", "transformer2W", 100, 100);
    const p = project([t]);
    const turned = replaceNode(p, { ...t, rotation: 90 }).nodes[0]!;
    expect(turned.rotation).toBe(90);
    expect({ x: turned.x, y: turned.y }).toEqual({ x: 90, y: 110 });
  });

  it("resizes a bus, never below the minimum length", () => {
    const longer = resizeBus(base, "bus", { x: -40, y: 0, size: 240 });
    expect(longer.nodes[0]).toMatchObject({ x: -40, size: 240 });
    expect(resizeBus(base, "bus", { x: 0, y: 0, size: 5 }).nodes[0]?.size).toBe(40);
    expect(resizeBus(base, "bus", { x: 0, y: 0, size: 200 })).toBe(base);
    expect(resizeBus(base, "g", { x: 0, y: 0, size: 300 })).toBe(base);
  });
});

describe("copy and paste", () => {
  const relayComponent: Component = {
    ...defaultComponent("relay"),
    elements: [
      element("el_a", { elementOverride: { ...OVERRIDE, unitsBehind: ["g", "elsewhere"] } }),
      element("el_b", { exclusion: { exclusion: "e3", justification: "", evidenceReference: "", supervisedElement: "el_a" } }),
    ],
  };
  const base = project(
    [
      node("bus", "bus", 0, 0, { name: "BUS1" }),
      node("cb", "breaker", 90, 60, { name: "52-1" }),
      node("ct", "ct", 80, 120, { name: "CT1" }),
      node("vt", "vt", 200, 60, { name: "VT1" }),
      node("r", "relay", -100, 120, { name: "R1", component: relayComponent }),
      node("g", "syncGenerator", 80, 200, { name: "G1" }),
    ],
    [
      edge("e1", ["cb", "a"], ["bus", "p0"]),
      edge("e2", ["cb", "b"], ["ct", "a"]),
      edge("e3", ["ct", "b"], ["g", "t"]),
      edge("s1", ["ct", "s"], ["r", "i"], "signal"),
      edge("e4", ["vt", "p"], ["bus", "p1"]),
      edge("s2", ["vt", "s"], ["r", "v"], "signal"),
    ],
  );

  it("copies the selected nodes with the wires between them only", () => {
    const clip = copyElements(base, new Set(["cb", "ct", "r"]))!;
    expect(clip.nodes.map((n) => n.id)).toEqual(["cb", "ct", "r"]);
    expect(clip.edges.map((e) => e.id)).toEqual(["e2", "s1"]);
    expect(clip.nodes[0]).not.toBe(base.nodes[1]);
    expect(copyElements(base, new Set())).toBeNull();
    expect(copyElements(base, new Set(["missing"]))).toBeNull();
  });

  it("pastes with new ids, new names, remapped wires and an offset", () => {
    const clip = copyElements(base, new Set(["cb", "ct", "r"]))!;
    const pasted = pasteClip(base, clip, { x: 20, y: 20 });
    expect(pasted.project.nodes).toHaveLength(9);
    expect(pasted.project.edges).toHaveLength(8);
    const [cb, ct, relay] = pasted.project.nodes.slice(6);
    expect([cb!.name, ct!.name, relay!.name]).toEqual(["52-2", "CT2", "R2"]);
    expect({ x: cb!.x, y: cb!.y }).toEqual({ x: 110, y: 80 });
    const newIds = new Set([cb!.id, ct!.id, relay!.id]);
    expect(newIds.size).toBe(3);
    for (const id of newIds) expect(ids(base)).not.toContain(id);

    const [power, sig] = pasted.project.edges.slice(6);
    expect(power).toMatchObject({ kind: "power", from: { node: cb!.id, port: "b" }, to: { node: ct!.id, port: "a" } });
    expect(sig).toMatchObject({ kind: "signal", from: { node: ct!.id, port: "s" }, to: { node: relay!.id, port: "i" } });
    expect(base.edges.map((e) => e.id)).not.toContain(power!.id);
    expect(pasted.select).toEqual({ nodes: [cb!.id, ct!.id, relay!.id], edges: [power!.id, sig!.id] });
    // The originals are untouched.
    expect(pasted.project.nodes.slice(0, 6)).toEqual(base.nodes);
    expect(pasted.project.edges.slice(0, 6)).toEqual(base.edges);
  });

  it("gives copied elements ids of their own and re-points what they name at the copies pasted with them", () => {
    const clip = copyElements(base, new Set(["g", "r"]))!;
    const pasted = pasteClip(base, clip, { x: 20, y: 20 });
    const relay = pasted.project.nodes.find((n) => n.name === "R2")!;
    const unit = pasted.project.nodes.find((n) => n.name === "G2")!;
    if (relay.component.type !== "relay") throw new Error("expected a relay");
    const [first, second] = relay.component.elements;
    // Elements get ids of their own.
    expect(first?.id).not.toBe("el_a");
    expect(second?.id).not.toBe("el_b");
    expect(first?.id).not.toBe(second?.id);
    // The unit that was copied along is named by its copy; one that was not stays as entered.
    expect(first?.elementOverride?.unitsBehind).toEqual([unit.id, "elsewhere"]);
    // The supervised element is the copy of the one the original names.
    expect(second?.exclusion?.supervisedElement).toBe(first?.id);
    // The inputs an element reads are inputs of its own relay: they go with it unchanged.
    expect(first?.currentInputs).toEqual(relayComponent.type === "relay" ? relayComponent.elements[0]?.currentInputs : []);
    // The original relay is unchanged.
    expect(base.nodes[4]?.component).toEqual(relayComponent);
  });

  it("keeps the ids and names of what was cut, so that a cut and paste is a move", () => {
    const transformer = node("t", "transformer2W", 0, 300, { name: "T1" });
    if (transformer.component.type !== "transformer2W") throw new Error("fixture");
    transformer.component = { ...transformer.component, associatedUnits: ["g"] };
    const whole = project([...base.nodes, transformer], base.edges);
    const clip = copyElements(whole, new Set(["g", "r", "ct"]))!;
    const cut = deleteElements(whole, new Set(["g", "r", "ct"]), new Set());
    const pasted = pasteClip(cut, clip, { x: 40, y: 0 });
    // Same ids, same names, same element ids: what the project says elsewhere about the unit still names it.
    expect(pasted.project.nodes.map((n) => [n.id, n.name]).slice(-3)).toEqual([
      ["ct", "CT1"],
      ["r", "R1"],
      ["g", "G1"],
    ]);
    const relay = pasted.project.nodes.find((n) => n.id === "r")!;
    expect(relay.component.type === "relay" && relay.component.elements.map((e) => e.id)).toEqual(["el_a", "el_b"]);
    const kept = pasted.project.nodes.find((n) => n.id === "t")!;
    expect(kept.component.type === "transformer2W" && kept.component.associatedUnits).toEqual(["g"]);
    // The wires between the pasted components come back with their ids; those to what stayed are gone.
    expect(pasted.project.edges.map((e) => e.id).sort()).toEqual(["e1", "e3", "e4", "s1"].sort());
    // Pasted a second time, the copies get ids and names of their own.
    const again = pasteClip(pasted.project, clip, { x: 80, y: 0 });
    const copies = again.project.nodes.slice(-3);
    expect(copies.map((n) => n.name)).toEqual(["CT2", "R2", "G2"]);
    for (const copy of copies) expect(["ct", "r", "g"]).not.toContain(copy.id);
  });

  it("keeps bus port names of copied wires", () => {
    const clip = copyElements(base, new Set(["bus", "cb", "vt"]))!;
    const pasted = pasteClip(base, clip, { x: 0, y: 300 });
    const bus = pasted.project.nodes[6]!;
    const busEdges = pasted.project.edges.slice(6).filter((e) => e.to.node === bus.id);
    expect(busEdges.map((e) => e.to.port).sort()).toEqual(["p0", "p1"]);
    expect(bus.size).toBe(200);
  });

  it("can be pasted repeatedly", () => {
    const clip = copyElements(base, new Set(["g"]))!;
    const once = pasteClip(base, clip, { x: 20, y: 20 }).project;
    const twice = pasteClip(once, clip, { x: 40, y: 40 }).project;
    expect(twice.nodes.slice(6).map((n) => n.name)).toEqual(["G2", "G3"]);
    expect(new Set(ids(twice)).size).toBe(8);
  });
});

describe("pasting names", () => {
  it("keeps the name of a component that was cut, and renames only what would clash", () => {
    const named = project([node("g", "syncGenerator", 0, 0, { name: "GEN-A" }), node("cb", "breaker", 100, 0)]);
    const clip = copyElements(named, new Set(["g"]))!;
    // Cut: the original is gone, so the name is free again.
    const afterCut = deleteElements(named, new Set(["g"]), new Set());
    const pastedBack = pasteClip(afterCut, clip, { x: 0, y: 0 });
    expect(pastedBack.project.nodes.at(-1)?.name).toBe("GEN-A");
    // Copy: the original still carries the name, the copy gets the next free one.
    const copied = pasteClip(named, clip, { x: 20, y: 20 });
    const copyName = copied.project.nodes.at(-1)?.name;
    expect(copyName).not.toBe("GEN-A");
    expect(copyName).toMatch(/\S/);
    // Pasting the cut component twice: the second one cannot keep the name.
    const twice = pasteClip(pastedBack.project, clip, { x: 40, y: 40 });
    expect(twice.project.nodes.at(-1)?.name).not.toBe("GEN-A");
    const names = twice.project.nodes.map((n) => n.name);
    expect(new Set(names).size).toBe(names.length);
  });
});

describe("connecting two components from the keyboard", () => {
  it("joins the nearest pair of free terminals the rules allow", () => {
    // A breaker above a transformer: the breaker's lower terminal and the transformer's upper one face each other.
    const cb = node("cb", "breaker", 90, 0);
    const tx = node("t", "transformer2W", 80, 120);
    const base = project([cb, tx]);
    const joined = result(connectNearest(base, "cb", "t"));
    expect(joined.project.edges).toHaveLength(1);
    expect(joined.project.edges[0]).toMatchObject({
      kind: "power",
      from: { node: "cb", port: "b" },
      to: { node: "t", port: "hv" },
    });
    // Asked again, the pair is taken: the next nearest free pair is used rather than a second wire on the same terminals.
    const again = result(connectNearest(joined.project, "cb", "t"));
    expect(again.project.edges[1]).toMatchObject({ from: { node: "cb", port: "a" }, to: { node: "t", port: "lv" } });
  });

  it("meets a bus wherever the other component is nearest and names a fresh bus port", () => {
    const bus = node("bus", "bus", 0, 0);
    const gen = node("g", "syncGenerator", 80, 100);
    const joined = result(connectNearest(project([bus, gen]), "g", "bus"));
    expect(joined.project.edges[0]).toMatchObject({ from: { node: "g", port: "t" }, to: { node: "bus", port: "p0" } });
  });

  it("offers the neutral end of a generating unit to a CT and to nothing else", () => {
    // The bus lies below the unit, nearest to its neutral end: the terminal is wired all the same.
    const gen = node("g", "syncGenerator", 0, 0);
    const bus = node("bus", "bus", 0, 200);
    const joined = result(connectNearest(project([gen, bus]), "g", "bus"));
    expect(joined.project.edges[0]?.from).toEqual({ node: "g", port: "t" });
    // A CT below the unit is the neutral-side CT.
    const ct = node("ct", "ct", 10, 100);
    const neutral = result(connectNearest(project([gen, ct]), "g", "ct"));
    expect(neutral.project.edges[0]).toMatchObject({ from: { node: "g", port: "n" }, to: { node: "ct", port: "a" } });
    // Dropping a component with a terminal on the neutral end wires nothing by itself.
    const terminal = nodePorts(node("ld", "load", 0, 0))[0]!;
    const load = node("ld", "load", 20 - terminal.x, 40 - terminal.y);
    expect(planAutoConnect(project([gen, load]), new Set(["ld"])).project.edges).toEqual([]);
    // The same drop on the terminal of the unit is wired.
    const above = node("ld", "load", 20 - terminal.x, 0 - terminal.y);
    expect(planAutoConnect(project([gen, above]), new Set(["ld"])).project.edges).toHaveLength(1);
  });

  it("says why when nothing can be connected", () => {
    const gen = node("g", "syncGenerator", 0, 0);
    const relay = node("r", "relay", 200, 0);
    const refused = connectNearest(project([gen, relay]), "g", "r");
    expect("error" in refused && refused.error).toMatch(/\S/);
    // A power terminal and a secondary terminal are never joined.
    const bus = node("bus", "bus", 0, 200);
    const once = result(connectNearest(project([gen, bus]), "g", "bus"));
    const twice = connectNearest(once.project, "g", "bus");
    expect("error" in twice && twice.error).toMatch(/already/i);
    expect("error" in connectNearest(project([gen]), "g", "missing")).toBe(true);
  });
});

describe("protection element ids", () => {
  it("are unique across the whole project and whatever else is named", () => {
    const relay = node("r", "relay", 0, 0);
    if (relay.component.type !== "relay") throw new Error("fixture");
    relay.component = { ...relay.component, elements: [element("el_1"), element("el_2")] };
    const p = project([relay, node("g", "syncGenerator", 100, 0)]);
    expect([...elementIds(p.nodes)].sort()).toEqual(["el_1", "el_2"]);
    const fresh = newElementId(p, ["el_draft"]);
    expect(fresh.startsWith("el_")).toBe(true);
    expect(["el_1", "el_2", "el_draft", "r", "g"]).not.toContain(fresh);
  });
});

describe("placing through fixtures", () => {
  it("keeps the test helper honest", () => {
    const { project: p, node: n } = place(emptyProject(), "relay", { x: 0, y: 0 });
    expect(p.nodes).toEqual([n]);
    expect(n.name).toBe("R1");
  });
});
