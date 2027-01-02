// Project operations. Every function is pure: it takes a project and returns
// a new one (sharing what did not change), so the store can keep whole
// projects as undo steps and React can compare by reference.
import type { Component, Edge, Node, PortRef, Project, ProtectionElement } from "../engine/bindings";
import { BUS_DEFAULT_LENGTH, BUS_MIN_LENGTH, BUS_THICKNESS, BUS_ZONE, catalogEntry, type ComponentType } from "./catalog";
import {
  GRID,
  boundsOf,
  indexNodes,
  isBus,
  nodeCenter,
  nodePorts,
  nodeSize,
  normalizeRotation,
  pointOnBus,
  rotatedNode,
  snap,
  busSegment,
  type Point,
  type Rotation,
} from "./geometry";
import { EDGE_ID_PREFIX, ELEMENT_ID_PREFIX, NODE_ID_PREFIX, uniqueId } from "./ids";
import { nextName, takenNames } from "./naming";
import {
  LABEL_CLEARANCE,
  SYMBOL_CLEARANCE,
  findPowerWireAt,
  labelRect,
  segmentHits,
  symbolRect,
  wirePolyline,
  type WireHit,
} from "./routing";
import { checkConnection, resolveBusPort } from "./rules";

/** Pointer tolerance for dropping a component onto a wire, diagram units. */
export const WIRE_HIT_TOLERANCE = 8;
/** A free power port this close to another one is connected to it on drop. */
export const PORT_SNAP_RADIUS = 10;

export interface Selection {
  nodes: string[];
  edges: string[];
}

export interface OpResult {
  project: Project;
  /** What the operation created or would naturally leave selected. */
  select?: Selection;
  /** Something the user should be told about how the operation went. */
  notice?: string;
}

function usedIds(project: Project): Set<string> {
  const ids = new Set<string>();
  for (const node of project.nodes) ids.add(node.id);
  for (const edge of project.edges) ids.add(edge.id);
  return ids;
}

function templateFor(defaults: readonly Component[], type: ComponentType): Component {
  const template = defaults.find((component) => component.type === type);
  if (!template) throw new Error(`The engine supplied no default for component type "${type}".`);
  return structuredClone(template);
}

/**
 * A new node of the given kind with engine defaults, its symbol centred on
 * `center` and snapped to the grid, named with the next free number.
 */
export function createNode(
  project: Project,
  defaults: readonly Component[],
  type: ComponentType,
  center: Point,
): Node {
  const component = templateFor(defaults, type);
  const size = catalogEntry(type).size;
  return {
    id: uniqueId(NODE_ID_PREFIX, usedIds(project)),
    name: nextName(type, takenNames(project.nodes)),
    x: snap(center.x - size.w / 2),
    y: snap(center.y - size.h / 2),
    rotation: 0,
    size: type === "bus" ? BUS_DEFAULT_LENGTH : null,
    notes: "",
    component,
  };
}

/** Nudge a position diagonally until no other node sits exactly there. */
export function freePosition(project: Project, at: Point): Point {
  let { x, y } = at;
  const occupied = (px: number, py: number) => project.nodes.some((node) => node.x === px && node.y === py);
  while (occupied(x, y)) {
    x += 20;
    y += 20;
  }
  return { x, y };
}

function connectedPortKeys(edges: readonly Edge[]): Set<string> {
  const keys = new Set<string>();
  for (const edge of edges) {
    keys.add(`${edge.from.node}|${edge.from.port}`);
    keys.add(`${edge.to.node}|${edge.to.port}`);
  }
  return keys;
}

function addEdge(project: Project, from: PortRef, to: PortRef): { project: Project; edge: Edge } | null {
  const check = checkConnection(project, from, to);
  if (!check.ok) return null;
  const edge: Edge = {
    id: uniqueId(EDGE_ID_PREFIX, usedIds(project)),
    kind: check.kind,
    from: resolveBusPort(project, check.from),
    to: resolveBusPort(project, check.to),
    waypoints: [],
  };
  return { project: { ...project, edges: [...project.edges, edge] }, edge };
}

/** Connect two ports. Returns the reason when the rules refuse it. */
export function connect(project: Project, from: PortRef, to: PortRef): OpResult | { error: string } {
  const check = checkConnection(project, from, to);
  if (!check.ok) return { error: check.reason };
  const added = addEdge(project, from, to);
  if (!added) return { error: "The connection could not be made." };
  return { project: added.project, select: { nodes: [], edges: [added.edge.id] } };
}

/** Move one end of a wire to another port. */
export function reconnect(
  project: Project,
  edgeId: string,
  end: "from" | "to",
  target: PortRef,
): OpResult | { error: string } {
  const edge = project.edges.find((candidate) => candidate.id === edgeId);
  if (!edge) return { error: "The wire no longer exists." };
  const other = end === "from" ? edge.to : edge.from;
  const check = checkConnection(project, end === "from" ? target : other, end === "from" ? other : target, edgeId);
  if (!check.ok) return { error: check.reason };
  const next: Edge = {
    id: edge.id,
    kind: check.kind,
    from: resolveBusPort(project, check.from, edgeId),
    to: resolveBusPort(project, check.to, edgeId),
    // The drawn course of the wire belonged to its old ends.
    waypoints: [],
  };
  if (
    next.kind === edge.kind &&
    next.from.node === edge.from.node &&
    next.from.port === edge.from.port &&
    next.to.node === edge.to.node &&
    next.to.port === edge.to.port
  ) {
    return { project };
  }
  return {
    project: { ...project, edges: project.edges.map((candidate) => (candidate.id === edgeId ? next : candidate)) },
    select: { nodes: [], edges: [edgeId] },
  };
}

/** A connection that dropping the moved components where they are would make. */
export interface PlannedConnection {
  from: PortRef;
  to: PortRef;
  /** Where the two terminals meet (the terminal of the component that is not a bus). */
  at: Point;
}

/**
 * What `autoConnect` would connect, and the project with those wires added.
 * A free power port of a moved node that lies on a bus bar is connected to
 * the bus; one within the snap radius of another free power port is
 * connected to it. Nodes that moved together are not connected to each other.
 * A terminal that is wired by hand only (the neutral end of a generating
 * unit) is never connected by a drop.
 */
export function planAutoConnect(
  project: Project,
  movedIds: ReadonlySet<string>,
): { project: Project; connections: PlannedConnection[] } {
  let current = project;
  const connections: PlannedConnection[] = [];
  let connected = connectedPortKeys(current.edges);
  const tryConnect = (from: PortRef, to: PortRef, at: Point) => {
    const added = addEdge(current, from, to);
    if (!added) return;
    current = added.project;
    connected = connectedPortKeys(current.edges);
    connections.push({ from, to, at });
  };

  for (const movedId of movedIds) {
    const moved = indexNodes(current.nodes).get(movedId);
    if (!moved) continue;

    if (isBus(moved)) {
      // Other components whose free power port now lies on this bar.
      for (const other of current.nodes) {
        if (other.id === moved.id || movedIds.has(other.id) || isBus(other)) continue;
        for (const port of nodePorts(other)) {
          if (port.kind !== "power" || port.manual) continue;
          if (connected.has(`${other.id}|${port.id}`)) continue;
          const point = { x: other.x + port.x, y: other.y + port.y };
          if (pointOnBus(moved, point)) {
            tryConnect({ node: other.id, port: port.id }, { node: moved.id, port: BUS_ZONE }, point);
          }
        }
      }
      continue;
    }

    for (const port of nodePorts(moved)) {
      if (port.kind !== "power" || port.manual) continue;
      if (connected.has(`${moved.id}|${port.id}`)) continue;
      const point = { x: moved.x + port.x, y: moved.y + port.y };

      let best: { distance: number; target: PortRef } | null = null;
      for (const other of current.nodes) {
        if (other.id === moved.id || movedIds.has(other.id)) continue;
        if (isBus(other)) {
          if (!pointOnBus(other, point)) continue;
          const segment = busSegment(other);
          const distance = segment.horizontal ? Math.abs(point.y - segment.a.y) : Math.abs(point.x - segment.a.x);
          if (!best || distance < best.distance) best = { distance, target: { node: other.id, port: BUS_ZONE } };
          continue;
        }
        for (const otherPort of nodePorts(other)) {
          if (otherPort.kind !== "power" || otherPort.manual) continue;
          if (connected.has(`${other.id}|${otherPort.id}`)) continue;
          const distance = Math.hypot(other.x + otherPort.x - point.x, other.y + otherPort.y - point.y);
          if (distance > PORT_SNAP_RADIUS) continue;
          if (!best || distance < best.distance) {
            best = { distance, target: { node: other.id, port: otherPort.id } };
          }
        }
      }
      if (best) tryConnect({ node: moved.id, port: port.id }, best.target, point);
    }
  }
  return { project: current, connections };
}

/**
 * Connect the free power ports of the nodes that were just dropped or moved
 * (see `planAutoConnect`).
 */
export function autoConnect(project: Project, movedIds: ReadonlySet<string>): Project {
  return planAutoConnect(project, movedIds).project;
}

/**
 * Connect two components by their nearest pair of terminals that the rules
 * allow, preferring terminals that have no wire yet (the keyboard way of
 * drawing a wire). A terminal that is wired only on purpose (`manual`: the
 * neutral end of a generating unit) is offered to a CT and to nothing else,
 * so that a second wire between a unit and its bus never lands on the
 * neutral. Returns the reason when no pair can be connected.
 */
export function connectNearest(project: Project, firstId: string, secondId: string): OpResult | { error: string } {
  const nodes = indexNodes(project.nodes);
  const first = nodes.get(firstId);
  const second = nodes.get(secondId);
  if (!first || !second) return { error: "The component no longer exists." };
  const connected = connectedPortKeys(project.edges);

  interface End {
    port: string;
    /** Position of the terminal; `null` for a bus, which is met wherever the other end is nearest. */
    point: Point | null;
    used: number;
    manual: boolean;
  }
  const ends = (node: Node): End[] =>
    isBus(node)
      ? [{ port: BUS_ZONE, point: null, used: 0, manual: false }]
      : nodePorts(node).map((port) => ({
          port: port.id,
          point: { x: node.x + port.x, y: node.y + port.y },
          used: connected.has(`${node.id}|${port.id}`) ? 1 : 0,
          manual: port.manual === true,
        }));
  const takesManual = (node: Node) => node.component.type === "ct";

  let best: { from: PortRef; to: PortRef; used: number; distance: number } | null = null;
  let reason = "These two components have no terminals that can be connected.";
  for (const a of ends(first)) {
    for (const b of ends(second)) {
      if ((a.manual && !takesManual(second)) || (b.manual && !takesManual(first))) continue;
      const from: PortRef = { node: first.id, port: a.port };
      const to: PortRef = { node: second.id, port: b.port };
      const check = checkConnection(project, from, to);
      if (!check.ok) {
        if (check.duplicate) reason = check.reason;
        continue;
      }
      const start = a.point ?? nearestOnBar(first, b.point ?? nodeCenter(second));
      const end = b.point ?? nearestOnBar(second, start);
      const distance = Math.hypot(start.x - end.x, start.y - end.y);
      const used = a.used + b.used;
      if (!best || used < best.used || (used === best.used && distance < best.distance - 1e-9)) {
        best = { from, to, used, distance };
      }
    }
  }
  if (!best) return { error: reason };
  return connect(project, best.from, best.to);
}

function nearestOnBar(bus: Node, toward: Point): Point {
  const { a, b, horizontal } = busSegment(bus);
  return horizontal
    ? { x: Math.min(Math.max(toward.x, a.x), b.x), y: a.y }
    : { x: a.x, y: Math.min(Math.max(toward.y, a.y), b.y) };
}

/** Told to the user when a series component is dropped on a wire that is too short for it. */
export const NO_ROOM_ON_WIRE =
  "This wire is too short to take the component, so it was placed beside the wire and is not connected. To put it in this circuit, move the components apart, delete it, and place a new one on the wire.";

function overlaps(a: { x: number; y: number; w: number; h: number }, b: { x: number; y: number; w: number; h: number }): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

/** How far from where it was dropped a component may be put to stand clear of everything, in grid steps. */
const BESIDE_SEARCH_STEPS = 30;

/**
 * Where a series component goes when the wire it was dropped on has no room
 * for it: the free place nearest to the drop, turned as it would lie on the
 * wire. Free means clear of every symbol, bus bar and wire, and with no
 * terminal where a drop would connect it: the component is not part of any
 * circuit and must not look as if it were.
 */
function placeBeside(project: Project, turned: Node, hit: { point: Point; horizontal: boolean }): Node {
  const size = nodeSize(turned);
  const base = { x: snap(hit.point.x - size.w / 2), y: snap(hit.point.y - size.h / 2) };
  const symbols = project.nodes.map((other) => {
    const rect = symbolRect(other);
    // A bar is a line; around it lies the zone in which a terminal counts as on the bus.
    const reach = isBus(other) ? BUS_THICKNESS / 2 : 0;
    return { x: rect.x - reach, y: rect.y - reach, w: rect.w + 2 * reach, h: rect.h + 2 * reach };
  });
  const tags: Array<{ x: number; y: number; w: number; h: number }> = [];
  for (const other of project.nodes) {
    const tag = labelRect(other);
    if (tag) tags.push(tag);
  }
  const polylines: Point[][] = [];
  for (const edge of project.edges) {
    const polyline = wirePolyline(project.nodes, edge);
    if (polyline) polylines.push(polyline);
  }

  const free = (candidate: Node): boolean => {
    const box = { x: candidate.x, y: candidate.y, w: size.w, h: size.h };
    const around = {
      x: box.x - SYMBOL_CLEARANCE,
      y: box.y - SYMBOL_CLEARANCE,
      w: box.w + 2 * SYMBOL_CLEARANCE,
      h: box.h + 2 * SYMBOL_CLEARANCE,
    };
    if (symbols.some((symbol) => overlaps(around, symbol))) return false;
    // Not on top of the name of another component ...
    if (tags.some((other) => overlaps(box, other))) return false;
    // ... and its own name is not written over a symbol, another name or a wire either.
    const tag = labelRect(candidate);
    if (tag && (symbols.some((symbol) => overlaps(tag, symbol)) || tags.some((other) => overlaps(tag, other)))) return false;
    for (const polyline of polylines) {
      for (let index = 0; index + 1 < polyline.length; index++) {
        const from = polyline[index] as Point;
        const to = polyline[index + 1] as Point;
        if (segmentHits(from, to, box, SYMBOL_CLEARANCE)) return false;
        if (tag && segmentHits(from, to, tag, LABEL_CLEARANCE)) return false;
      }
    }
    const withNode: Project = { ...project, nodes: [...project.nodes, candidate] };
    return planAutoConnect(withNode, new Set([candidate.id])).connections.length === 0;
  };

  // Offsets from the drop, nearest first; among equals, sideways from the run
  // before along it, and to the right or below before the other way.
  const offsets: Array<{ dx: number; dy: number; distance: number; across: number }> = [];
  for (let stepX = -BESIDE_SEARCH_STEPS; stepX <= BESIDE_SEARCH_STEPS; stepX++) {
    for (let stepY = -BESIDE_SEARCH_STEPS; stepY <= BESIDE_SEARCH_STEPS; stepY++) {
      offsets.push({
        dx: stepX * GRID,
        dy: stepY * GRID,
        distance: Math.hypot(stepX, stepY),
        across: Math.abs(hit.horizontal ? stepY : stepX),
      });
    }
  }
  offsets.sort((p, q) => p.distance - q.distance || q.across - p.across || q.dx - p.dx || q.dy - p.dy);
  for (const offset of offsets) {
    const candidate: Node = { ...turned, x: base.x + offset.dx, y: base.y + offset.dy };
    if (free(candidate)) return candidate;
  }
  // Nothing free within reach (a very crowded diagram): where it was dropped.
  return { ...turned, ...base };
}

/** A series component turned to lie along the run of wire it was dropped on, and that run. */
interface WireDrop {
  hit: WireHit;
  turned: Node;
}

function wireDrop(project: Project, node: Node, pointer: Point): WireDrop | null {
  if (!catalogEntry(node.component.type).series) return null;
  const hit = findPowerWireAt(project, pointer, WIRE_HIT_TOLERANCE);
  if (!hit) return null;
  // Along a vertical run the first terminal is at the top; along a horizontal
  // run it is on the left.
  const rotation: Rotation = hit.horizontal ? 270 : 0;
  return { hit, turned: { ...node, rotation } };
}

/**
 * Insert a two-terminal series component into the power wire under `pointer`:
 * the wire is split in two and the component is turned to lie along it, at
 * least one grid step from each end of the straight run it lands on.
 * Returns `null` when the kind is not a series device or no wire is there,
 * and `"no-room"` when the run is too short for the component or the
 * component would cover another symbol.
 */
export function insertOnWire(project: Project, node: Node, pointer: Point): OpResult | "no-room" | null {
  const series = catalogEntry(node.component.type).series;
  const drop = wireDrop(project, node, pointer);
  if (!series || !drop) return null;
  const { hit, turned } = drop;
  const size = nodeSize(turned);
  const a = hit.polyline[hit.index] as Point;
  const b = hit.polyline[hit.index + 1] as Point;

  // Room along the run: the component and a lead of one grid step at each end.
  const length = hit.horizontal ? size.w : size.h;
  const runStart = hit.horizontal ? Math.min(a.x, b.x) : Math.min(a.y, b.y);
  const runEnd = hit.horizontal ? Math.max(a.x, b.x) : Math.max(a.y, b.y);
  const first = Math.ceil((runStart + GRID) / GRID) * GRID;
  const last = Math.floor((runEnd - GRID - length) / GRID) * GRID;
  if (first > last) return "no-room";
  const wanted = snap((hit.horizontal ? hit.point.x : hit.point.y) - length / 2);
  const along = Math.min(Math.max(wanted, first), last);
  const placed: Node = hit.horizontal
    ? { ...turned, x: along, y: snap(hit.point.y - size.h / 2) }
    : { ...turned, x: snap(hit.point.x - size.w / 2), y: along };

  // Not on top of another symbol.
  const box = { x: placed.x, y: placed.y, w: size.w, h: size.h };
  for (const other of project.nodes) {
    if (isBus(other)) {
      const bar = symbolRect(other);
      if (overlaps(box, { x: bar.x - 1, y: bar.y - 1, w: bar.w + 2, h: bar.h + 2 })) return "no-room";
    } else if (overlaps(box, symbolRect(other))) {
      return "no-room";
    }
  }

  // Which end of the wire does the first terminal face? Walk the polyline:
  // the "from" end of the wire is at index 0.
  const forward = hit.horizontal ? b.x >= a.x : b.y >= a.y; // from -> to runs left-to-right / top-to-bottom
  const [firstPort, secondPort] = series;
  const towardFrom = forward ? firstPort : secondPort;
  const towardTo = forward ? secondPort : firstPort;

  const ids = usedIds(project);
  ids.add(placed.id);
  const firstHalf: Edge = {
    id: hit.edge.id,
    kind: "power",
    from: hit.edge.from,
    to: { node: placed.id, port: towardFrom },
    waypoints: [],
  };
  const secondHalf: Edge = {
    id: uniqueId(EDGE_ID_PREFIX, ids),
    kind: "power",
    from: { node: placed.id, port: towardTo },
    to: hit.edge.to,
    waypoints: [],
  };
  const edges: Edge[] = [];
  for (const edge of project.edges) {
    if (edge.id === hit.edge.id) edges.push(firstHalf, secondHalf);
    else edges.push(edge);
  }
  return {
    project: { ...project, nodes: [...project.nodes, placed], edges },
    select: { nodes: [placed.id], edges: [] },
  };
}

/**
 * Place a new component: inserted into the wire under the pointer when it is
 * a series device dropped on a power wire with room for it, otherwise added
 * at the pointer and connected where a free power port lands on a bus or
 * another free port.
 */
export function placeComponent(
  project: Project,
  defaults: readonly Component[],
  type: ComponentType,
  pointer: Point,
): OpResult {
  const node = createNode(project, defaults, type, pointer);
  const inserted = insertOnWire(project, node, pointer);
  if (inserted === "no-room") {
    // The wire is left whole. The component is put beside it and connected to
    // nothing: the user aimed at this wire, not at whatever happens to be near.
    const drop = wireDrop(project, node, pointer);
    const beside = drop ? placeBeside(project, drop.turned, drop.hit) : node;
    return {
      project: { ...project, nodes: [...project.nodes, beside] },
      select: { nodes: [beside.id], edges: [] },
      notice: NO_ROOM_ON_WIRE,
    };
  }
  if (inserted) return inserted;
  const withNode: Project = { ...project, nodes: [...project.nodes, node] };
  return {
    project: autoConnect(withNode, new Set([node.id])),
    select: { nodes: [node.id], edges: [] },
  };
}

/** Set node positions (top-left corners). Unknown ids are ignored. */
export function moveNodes(project: Project, positions: ReadonlyMap<string, Point>): Project {
  let changed = false;
  const nodes = project.nodes.map((node) => {
    const position = positions.get(node.id);
    if (!position || (position.x === node.x && position.y === node.y)) return node;
    changed = true;
    return { ...node, x: position.x, y: position.y };
  });
  return changed ? { ...project, nodes } : project;
}

/** Shift nodes by a delta. */
export function translateNodes(project: Project, ids: ReadonlySet<string>, dx: number, dy: number): Project {
  if ((dx === 0 && dy === 0) || ids.size === 0) return project;
  const positions = new Map<string, Point>();
  for (const node of project.nodes) {
    if (ids.has(node.id)) positions.set(node.id, { x: node.x + dx, y: node.y + dy });
  }
  return moveNodes(project, positions);
}

/**
 * The point a group turns about: the centre of the member nearest to the
 * middle of the group (a component rather than a bus when there is one).
 * That member stays where it is, so turning four times - or forwards and
 * back - returns every node to exactly where it was, on the grid.
 */
function groupPivot(nodes: readonly Node[]): Point | null {
  const box = boundsOf(nodes);
  if (!box) return null;
  const middle = { x: box.x + box.w / 2, y: box.y + box.h / 2 };
  const candidates = nodes.some((node) => !isBus(node)) ? nodes.filter((node) => !isBus(node)) : nodes;
  let best: Point | null = null;
  let bestDistance = Number.POSITIVE_INFINITY;
  for (const node of candidates) {
    const center = nodeCenter(node);
    const distance = Math.hypot(center.x - middle.x, center.y - middle.y);
    if (distance < bestDistance - 1e-9) {
      best = center;
      bestDistance = distance;
    }
  }
  return best;
}

/** A vector turned clockwise (on screen) by a multiple of 90 degrees. */
function turnVector(vector: Point, rotation: Rotation): Point {
  switch (rotation) {
    case 90:
      return { x: -vector.y, y: vector.x };
    case 180:
      return { x: -vector.x, y: -vector.y };
    case 270:
      return { x: vector.y, y: -vector.x };
    default:
      return vector;
  }
}

/**
 * Turn nodes by `delta` degrees. One node turns about its own centre; several
 * turn together as a group, so the wiring between them keeps its shape.
 */
export function rotateNodes(project: Project, ids: ReadonlySet<string>, delta: number = 90): Project {
  if (ids.size === 0) return project;
  const selected = project.nodes.filter((node) => ids.has(node.id));
  const turn = normalizeRotation(delta);
  if (selected.length === 0 || turn === 0) return project;
  const pivot = selected.length > 1 ? groupPivot(selected) : null;
  const nodes = project.nodes.map((node) => {
    if (!ids.has(node.id)) return node;
    const turned = rotatedNode(node, turn);
    if (!pivot) return turned;
    const center = nodeCenter(node);
    const offset = turnVector({ x: center.x - pivot.x, y: center.y - pivot.y }, turn);
    const size = nodeSize(turned);
    return { ...turned, x: snap(pivot.x + offset.x - size.w / 2), y: snap(pivot.y + offset.y - size.h / 2) };
  });
  return { ...project, nodes };
}

/**
 * Remove nodes and wires. Wires attached to a removed node go with it.
 *
 * Nothing else is changed. What the user entered elsewhere about a removed
 * component stays as entered: a unit named by a transformer
 * (`associatedUnits`), by a dependence or a change of the operating
 * configurations, by an override or by an assumption. The engine reports
 * every such entry at its place, and undoing the removal makes it valid
 * again; the interface does not decide what the entry should say instead.
 */
export function deleteElements(project: Project, nodeIds: ReadonlySet<string>, edgeIds: ReadonlySet<string>): Project {
  if (nodeIds.size === 0 && edgeIds.size === 0) return project;
  const nodes = project.nodes.filter((node) => !nodeIds.has(node.id));
  const edges = project.edges.filter(
    (edge) => !edgeIds.has(edge.id) && !nodeIds.has(edge.from.node) && !nodeIds.has(edge.to.node),
  );
  if (nodes.length === project.nodes.length && edges.length === project.edges.length) return project;
  return { ...project, nodes: nodes.length === project.nodes.length ? project.nodes : nodes, edges };
}

function sameJson(a: unknown, b: unknown): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

/** Replace a node (same id). A value-equal replacement changes nothing. */
export function replaceNode(project: Project, next: Node): Project {
  const current = project.nodes.find((node) => node.id === next.id);
  if (!current || sameJson(current, next)) return project;
  const normalized: Node = {
    ...next,
    rotation: normalizeRotation(next.rotation),
    size: next.component.type === "bus" ? Math.max(BUS_MIN_LENGTH, next.size ?? BUS_DEFAULT_LENGTH) : null,
  };
  // A rotation changed in a dialog turns the symbol about its centre.
  const placed =
    normalized.rotation !== normalizeRotation(current.rotation) && normalized.x === current.x && normalized.y === current.y
      ? rotatedNode({ ...normalized, rotation: current.rotation }, normalized.rotation - current.rotation)
      : normalized;
  return { ...project, nodes: project.nodes.map((node) => (node.id === next.id ? placed : node)) };
}

/** Change the length (and, when dragged from the first end, the position) of a bus. */
export function resizeBus(project: Project, busId: string, next: { x: number; y: number; size: number }): Project {
  const size = Math.max(BUS_MIN_LENGTH, snap(next.size));
  let changed = false;
  const nodes = project.nodes.map((node) => {
    if (node.id !== busId || !isBus(node)) return node;
    if (node.x === next.x && node.y === next.y && node.size === size) return node;
    changed = true;
    return { ...node, x: next.x, y: next.y, size };
  });
  return changed ? { ...project, nodes } : project;
}

// ---------------------------------------------------------------------------
// Copy and paste
// ---------------------------------------------------------------------------

/** Copied components with the wires between them. */
export interface Clip {
  nodes: Node[];
  edges: Edge[];
}

/** Copy nodes and the wires that run between two copied nodes. */
export function copyElements(project: Project, nodeIds: ReadonlySet<string>): Clip | null {
  const nodes = project.nodes.filter((node) => nodeIds.has(node.id));
  if (nodes.length === 0) return null;
  const edges = project.edges.filter((edge) => nodeIds.has(edge.from.node) && nodeIds.has(edge.to.node));
  return structuredClone({ nodes, edges });
}

/** An id kept when nothing in `taken` has it, otherwise a new one. The id is added to `taken`. */
function keptOrNewId(id: string, prefix: string, taken: Set<string>): string {
  if (id === "" || taken.has(id)) return uniqueId(prefix, taken);
  taken.add(id);
  return id;
}

/** Ids of a list with those found in `map` replaced; the others stay as entered. */
function remapIds(ids: readonly string[], map: ReadonlyMap<string, string>): string[] {
  return ids.map((id) => map.get(id) ?? id);
}

function protectionElements(component: Component): readonly ProtectionElement[] {
  return component.type === "relay"
    ? component.elements
    : component.type === "breaker" && component.tripUnit
      ? component.tripUnit.elements
      : [];
}

function remapElements(
  elements: readonly ProtectionElement[],
  nodeIdMap: ReadonlyMap<string, string>,
  elementIdMap: ReadonlyMap<string, string>,
): ProtectionElement[] {
  return elements.map((element) => ({
    ...element,
    id: elementIdMap.get(element.id) ?? element.id,
    // The inputs an element names are inputs of its own relay and go with it.
    // What it names outside its relay follows the copies that were pasted
    // with it and otherwise stays as entered.
    exclusion:
      element.exclusion && element.exclusion.supervisedElement != null
        ? {
            ...element.exclusion,
            supervisedElement:
              elementIdMap.get(element.exclusion.supervisedElement) ?? element.exclusion.supervisedElement,
          }
        : element.exclusion,
    elementOverride:
      element.elementOverride && element.elementOverride.unitsBehind
        ? { ...element.elementOverride, unitsBehind: remapIds(element.elementOverride.unitsBehind, nodeIdMap) }
        : element.elementOverride,
  }));
}

function remapComponent(
  component: Component,
  nodeIdMap: ReadonlyMap<string, string>,
  elementIdMap: ReadonlyMap<string, string>,
): Component {
  if (component.type === "relay") {
    return { ...component, elements: remapElements(component.elements, nodeIdMap, elementIdMap) };
  }
  if (component.type === "breaker" && component.tripUnit) {
    return {
      ...component,
      tripUnit: { ...component.tripUnit, elements: remapElements(component.tripUnit.elements, nodeIdMap, elementIdMap) },
    };
  }
  if (component.type === "transformer2W" || component.type === "transformer3W") {
    return { ...component, associatedUnits: remapIds(component.associatedUnits, nodeIdMap) };
  }
  return component;
}

/** Ids of every protection element in the project (relays and breaker trip units). */
export function elementIds(nodes: readonly Node[]): Set<string> {
  const ids = new Set<string>();
  for (const node of nodes) for (const element of protectionElements(node.component)) ids.add(element.id);
  return ids;
}

/** A new id for a protection element, unlike every element id in the project (for dialogs that add elements). */
export function newElementId(project: Project, alsoTaken: Iterable<string> = []): string {
  const taken = elementIds(project.nodes);
  for (const id of alsoTaken) taken.add(id);
  return uniqueId(ELEMENT_ID_PREFIX, taken);
}

/**
 * Paste a clip. A component, a wire and a protective element keep their id
 * when nothing in the project has it, and a component keeps its name when no
 * other component has it: a cut and paste is a move, and what the project
 * says elsewhere about a moved unit (a dependence, an associated unit) still
 * names it. Otherwise they get a new id, and a component the next free name
 * of its kind. Wires are remapped to the copies; what a copy names outside
 * its own component (the units of a transformer or of an override, the
 * supervised element of an exclusion) follows the copies that were pasted
 * with it and otherwise stays as entered. The copies are shifted by `offset`.
 */
export function pasteClip(project: Project, clip: Clip, offset: Point): OpResult {
  if (clip.nodes.length === 0) return { project };
  const ids = usedIds(project);
  const names = takenNames(project.nodes);
  const elementIdsTaken = elementIds(project.nodes);
  const nodeIdMap = new Map<string, string>();
  for (const node of clip.nodes) nodeIdMap.set(node.id, keptOrNewId(node.id, NODE_ID_PREFIX, ids));
  const elementIdMap = new Map<string, string>();
  for (const node of clip.nodes) {
    for (const element of protectionElements(node.component)) {
      elementIdMap.set(element.id, keptOrNewId(element.id, ELEMENT_ID_PREFIX, elementIdsTaken));
    }
  }

  const nameFor = (node: Node): string => {
    if (node.name.trim() === "" || names.has(node.name)) return nextName(node.component.type, names);
    names.add(node.name);
    return node.name;
  };
  const nodes: Node[] = clip.nodes.map((node) => ({
    ...structuredClone(node),
    id: nodeIdMap.get(node.id) as string,
    name: nameFor(node),
    x: snap(node.x + offset.x),
    y: snap(node.y + offset.y),
    component: remapComponent(structuredClone(node.component), nodeIdMap, elementIdMap),
  }));
  const edges: Edge[] = [];
  for (const edge of clip.edges) {
    const from = nodeIdMap.get(edge.from.node);
    const to = nodeIdMap.get(edge.to.node);
    if (!from || !to) continue;
    edges.push({
      id: keptOrNewId(edge.id, EDGE_ID_PREFIX, ids),
      kind: edge.kind,
      from: { node: from, port: edge.from.port },
      to: { node: to, port: edge.to.port },
      waypoints: edge.waypoints.map((point) => ({ x: point.x + offset.x, y: point.y + offset.y })),
    });
  }
  return {
    project: { ...project, nodes: [...project.nodes, ...nodes], edges: [...project.edges, ...edges] },
    select: { nodes: nodes.map((node) => node.id), edges: edges.map((edge) => edge.id) },
  };
}
