// Diagram geometry: sizes, rotation, port positions, bus attachment and wire
// routing. Pure functions over project data; the canvas, the store and the
// tests all use the same maths.
//
// Conventions
// - `Node.x` / `Node.y` are the top-left corner of the symbol's bounding box
//   as drawn (i.e. after rotation), in diagram units (px at 100 % zoom).
// - Rotation is clockwise in 90 degree steps about the centre of the symbol.
// - A bus is a bar on the centre line of a box `BUS_THICKNESS` high and
//   `Node.size` long; horizontal at rotation 0 / 180, vertical at 90 / 270.
import type { Edge, Node, Project } from "../engine/bindings";
import {
  BUS_DEFAULT_LENGTH,
  BUS_MIN_LENGTH,
  BUS_THICKNESS,
  BUS_ZONE,
  catalogEntry,
  type PortDef,
  type PortKind,
  type Side,
} from "./catalog";

export const GRID = 10;
/** Length of the straight lead a wire keeps before it may turn. */
export const STUB = GRID;

export type Rotation = 0 | 90 | 180 | 270;

export interface Point {
  x: number;
  y: number;
}

export interface Size {
  w: number;
  h: number;
}

/** A wire end: where it is and which way the wire leaves. */
export interface Anchor extends Point {
  side: Side;
}

/** A port of a placed node, relative to the node's top-left corner. */
export interface PortGeom {
  id: string;
  kind: PortKind;
  x: number;
  y: number;
  side: Side;
  label: string;
}

const SIDES: readonly Side[] = ["top", "right", "bottom", "left"];

export const DIRECTIONS: Record<Side, Point> = {
  top: { x: 0, y: -1 },
  right: { x: 1, y: 0 },
  bottom: { x: 0, y: 1 },
  left: { x: -1, y: 0 },
};

export function snap(value: number, grid: number = GRID): number {
  const snapped = Math.round(value / grid) * grid;
  return snapped === 0 ? 0 : snapped; // no negative zero in project files
}

export function snapPoint(point: Point, grid: number = GRID): Point {
  return { x: snap(point.x, grid), y: snap(point.y, grid) };
}

/** Any angle to the nearest of 0, 90, 180, 270. */
export function normalizeRotation(degrees: number): Rotation {
  const steps = Math.round((Number.isFinite(degrees) ? degrees : 0) / 90);
  return ((((steps % 4) + 4) % 4) * 90) as Rotation;
}

export function isBus(node: Node): boolean {
  return node.component.type === "bus";
}

export function busLength(node: Node): number {
  const size = node.size;
  return size != null && Number.isFinite(size) && size >= BUS_MIN_LENGTH ? size : BUS_DEFAULT_LENGTH;
}

/** Symbol size at rotation 0. */
export function baseSize(node: Node): Size {
  if (isBus(node)) return { w: busLength(node), h: BUS_THICKNESS };
  return catalogEntry(node.component.type).size;
}

/** Bounding box of the symbol as drawn. */
export function nodeSize(node: Node): Size {
  const base = baseSize(node);
  const rotation = normalizeRotation(node.rotation);
  return rotation === 90 || rotation === 270 ? { w: base.h, h: base.w } : base;
}

export function nodeCenter(node: Node): Point {
  const size = nodeSize(node);
  return { x: node.x + size.w / 2, y: node.y + size.h / 2 };
}

/** A point of the unrotated symbol, in the rotated bounding box. */
export function rotateLocal(point: Point, base: Size, rotation: Rotation): Point {
  switch (rotation) {
    case 0:
      return { x: point.x, y: point.y };
    case 90:
      return { x: base.h - point.y, y: point.x };
    case 180:
      return { x: base.w - point.x, y: base.h - point.y };
    case 270:
      return { x: point.y, y: base.w - point.x };
  }
}

export function rotateSide(side: Side, rotation: Rotation): Side {
  return SIDES[(SIDES.indexOf(side) + rotation / 90) % 4] as Side;
}

export function oppositeSide(side: Side): Side {
  return rotateSide(side, 180);
}

function rotatePort(port: PortDef, base: Size, rotation: Rotation): PortGeom {
  const position = rotateLocal(port, base, rotation);
  return {
    id: port.id,
    kind: port.kind,
    x: position.x,
    y: position.y,
    side: rotateSide(port.side, rotation),
    label: port.label,
  };
}

/** Ports of a placed node, rotated with the symbol. Empty for a bus. */
export function nodePorts(node: Node): PortGeom[] {
  const entry = catalogEntry(node.component.type);
  const rotation = normalizeRotation(node.rotation);
  return entry.ports.map((port) => rotatePort(port, entry.size, rotation));
}

/** True for a stored bus port name (`p0`, `p1`, ...) or the bus zone handle. */
export function isBusPortName(port: string): boolean {
  return port === BUS_ZONE || /^p\d+$/.test(port);
}

/** Kind of a port on a node, or `null` when the node has no such port. */
export function portKindOf(node: Node, port: string): PortKind | null {
  if (isBus(node)) return isBusPortName(port) ? "power" : null;
  return catalogEntry(node.component.type).ports.find((p) => p.id === port)?.kind ?? null;
}

/** The bar as a segment between the two ends of its centre line. */
export function busSegment(node: Node): { a: Point; b: Point; horizontal: boolean } {
  const size = nodeSize(node);
  const horizontal = size.w >= size.h;
  if (horizontal) {
    const y = node.y + size.h / 2;
    return { a: { x: node.x, y }, b: { x: node.x + size.w, y }, horizontal };
  }
  const x = node.x + size.w / 2;
  return { a: { x, y: node.y }, b: { x, y: node.y + size.h }, horizontal };
}

function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}

/**
 * Where a wire lands on a bus: the point of the bar nearest to the wire's
 * other end, clamped to the bar. A component directly below a horizontal bus
 * therefore gets a straight vertical drop that follows it along the bar.
 */
export function busAnchor(bus: Node, toward: Point): Anchor {
  const { a, b, horizontal } = busSegment(bus);
  const half = BUS_THICKNESS / 2;
  if (horizontal) {
    const y = a.y;
    const beside = Math.abs(toward.y - y) < half;
    if (beside && toward.x < a.x) return { x: a.x, y, side: "left" };
    if (beside && toward.x > b.x) return { x: b.x, y, side: "right" };
    return { x: clamp(toward.x, a.x, b.x), y, side: toward.y < y ? "top" : "bottom" };
  }
  const x = a.x;
  const beside = Math.abs(toward.x - x) < half;
  if (beside && toward.y < a.y) return { x, y: a.y, side: "top" };
  if (beside && toward.y > b.y) return { x, y: b.y, side: "bottom" };
  return { x, y: clamp(toward.y, a.y, b.y), side: toward.x < x ? "left" : "right" };
}

/** True when a point lies on the bar (within its connection zone). */
export function pointOnBus(bus: Node, point: Point, tolerance: number = BUS_THICKNESS / 2): boolean {
  const { a, b, horizontal } = busSegment(bus);
  if (horizontal) return point.x >= a.x && point.x <= b.x && Math.abs(point.y - a.y) <= tolerance;
  return point.y >= a.y && point.y <= b.y && Math.abs(point.x - a.x) <= tolerance;
}

/**
 * Absolute position of a port. For a bus the port is the point of the bar
 * nearest to `toward` (its centre when not given).
 */
export function portAnchor(node: Node, port: string, toward?: Point): Anchor | null {
  if (isBus(node)) {
    if (!isBusPortName(port)) return null;
    return busAnchor(node, toward ?? nodeCenter(node));
  }
  const geom = nodePorts(node).find((p) => p.id === port);
  if (!geom) return null;
  return { x: node.x + geom.x, y: node.y + geom.y, side: geom.side };
}

/** Both ends of a wire between two ports. */
export function wireAnchors(
  from: Node,
  fromPort: string,
  to: Node,
  toPort: string,
): { from: Anchor; to: Anchor } | null {
  const fromBus = isBus(from);
  const toBus = isBus(to);
  if (fromBus && toBus) {
    let a = busAnchor(from, nodeCenter(to));
    const b = busAnchor(to, a);
    a = busAnchor(from, b);
    return { from: a, to: busAnchor(to, a) };
  }
  if (fromBus) {
    const b = portAnchor(to, toPort);
    if (!b) return null;
    return { from: busAnchor(from, b), to: b };
  }
  const a = portAnchor(from, fromPort);
  if (!a) return null;
  if (toBus) return { from: a, to: busAnchor(to, a) };
  const b = portAnchor(to, toPort);
  if (!b) return null;
  return { from: a, to: b };
}

// ---------------------------------------------------------------------------
// Orthogonal routing
// ---------------------------------------------------------------------------

function samePoint(a: Point, b: Point): boolean {
  return a.x === b.x && a.y === b.y;
}

/**
 * Drop repeated points and merge collinear runs. Returns `null` when the
 * path doubles back on itself (a segment followed by one in the opposite
 * direction), which would draw a wire over itself or through a symbol.
 */
export function simplifyPath(points: readonly Point[]): Point[] | null {
  const distinct: Point[] = [];
  for (const point of points) {
    const last = distinct[distinct.length - 1];
    if (!last || !samePoint(last, point)) distinct.push({ x: point.x, y: point.y });
  }
  const result: Point[] = [];
  for (const point of distinct) {
    while (result.length >= 2) {
      const a = result[result.length - 2] as Point;
      const b = result[result.length - 1] as Point;
      const abx = Math.sign(b.x - a.x);
      const aby = Math.sign(b.y - a.y);
      const bcx = Math.sign(point.x - b.x);
      const bcy = Math.sign(point.y - b.y);
      if (abx === bcx && aby === bcy) {
        result.pop(); // collinear, same direction
        continue;
      }
      if (abx === -bcx && aby === -bcy) return null; // doubles back
      break;
    }
    result.push(point);
  }
  return result;
}

export function pathLength(points: readonly Point[]): number {
  let total = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1] as Point;
    const b = points[i] as Point;
    total += Math.abs(b.x - a.x) + Math.abs(b.y - a.y);
  }
  return total;
}

/**
 * Orthogonal route between two wire ends. Each end leaves its port in the
 * direction the port faces; the route with the fewest bends (then the
 * shortest) that never doubles back is chosen. Ends that face each other on
 * one line get a single straight segment.
 */
export function routeWire(from: Anchor, to: Anchor, stub: number = STUB): Point[] {
  const a: Point = { x: from.x, y: from.y };
  const b: Point = { x: to.x, y: to.y };
  if (samePoint(a, b)) return [a, b];
  const da = DIRECTIONS[from.side];
  const db = DIRECTIONS[to.side];
  const dx = b.x - a.x;
  const dy = b.y - a.y;

  // Aligned and facing each other: one straight segment.
  if (dx === 0 || dy === 0) {
    const ux = Math.sign(dx);
    const uy = Math.sign(dy);
    if (da.x === ux && da.y === uy && db.x === -ux && db.y === -uy) return [a, b];
  }

  // Facing each other with less than two leads between them: share the gap.
  let lead = stub;
  if (da.x === -db.x && da.y === -db.y) {
    const gap = dx * da.x + dy * da.y;
    if (gap > 0 && gap < 2 * stub) lead = gap / 2;
  }

  const a1: Point = { x: a.x + da.x * lead, y: a.y + da.y * lead };
  const b1: Point = { x: b.x + db.x * lead, y: b.y + db.y * lead };
  const midX = lead === stub ? snap((a1.x + b1.x) / 2) : (a1.x + b1.x) / 2;
  const midY = lead === stub ? snap((a1.y + b1.y) / 2) : (a1.y + b1.y) / 2;
  const far = 2 * stub;
  const right = Math.max(a1.x, b1.x) + far;
  const left = Math.min(a1.x, b1.x) - far;
  const below = Math.max(a1.y, b1.y) + far;
  const above = Math.min(a1.y, b1.y) - far;

  const viaX = (x: number): Point[] => [
    { x, y: a1.y },
    { x, y: b1.y },
  ];
  const viaY = (y: number): Point[] => [
    { x: a1.x, y },
    { x: b1.x, y },
  ];
  const vertical = da.x === 0;
  const candidates: Point[][] = [
    [],
    vertical ? viaY(midY) : viaX(midX),
    [{ x: a1.x, y: b1.y }],
    [{ x: b1.x, y: a1.y }],
    vertical ? viaX(midX) : viaY(midY),
    viaX(right),
    viaX(left),
    viaY(below),
    viaY(above),
  ];

  let best: Point[] | null = null;
  let bestScore = Number.POSITIVE_INFINITY;
  for (const middle of candidates) {
    const first = middle[0] ?? b1;
    const lastPoint = middle[middle.length - 1] ?? a1;
    // Every hop must be axis-aligned.
    if (first.x !== a1.x && first.y !== a1.y) continue;
    if (lastPoint.x !== b1.x && lastPoint.y !== b1.y) continue;
    const path = simplifyPath([a, a1, ...middle, b1, b]);
    if (!path) continue;
    const score = (path.length - 2) * 100_000 + pathLength(path);
    if (score < bestScore) {
      best = path;
      bestScore = score;
    }
  }
  // Unreachable in practice (the detours always work); keep a drawable path.
  return best ?? [a, a1, { x: a1.x, y: b1.y }, b1, b];
}

/** SVG path data of a polyline. */
export function pathData(points: readonly Point[]): string {
  return points.map((point, index) => `${index === 0 ? "M" : "L"}${point.x} ${point.y}`).join(" ");
}

export interface PolylineHit {
  /** Distance from the query point to the polyline. */
  distance: number;
  /** Index of the segment hit (between points[index] and points[index + 1]). */
  index: number;
  /** Nearest point on that segment. */
  point: Point;
  /** True when the segment hit runs horizontally. */
  horizontal: boolean;
}

/** Nearest point of a polyline to `point`. */
export function nearestOnPolyline(points: readonly Point[], point: Point): PolylineHit | null {
  let best: PolylineHit | null = null;
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[i] as Point;
    const b = points[i + 1] as Point;
    const abx = b.x - a.x;
    const aby = b.y - a.y;
    const lengthSquared = abx * abx + aby * aby;
    if (lengthSquared === 0) continue;
    const t = clamp(((point.x - a.x) * abx + (point.y - a.y) * aby) / lengthSquared, 0, 1);
    const nearest = { x: a.x + abx * t, y: a.y + aby * t };
    const distance = Math.hypot(point.x - nearest.x, point.y - nearest.y);
    if (!best || distance < best.distance) {
      best = { distance, index: i, point: nearest, horizontal: aby === 0 };
    }
  }
  return best;
}

// ---------------------------------------------------------------------------
// Project-level helpers
// ---------------------------------------------------------------------------

const indexCache = new WeakMap<readonly Node[], Map<string, Node>>();

/** Nodes by id, cached per `project.nodes` array. */
export function indexNodes(nodes: readonly Node[]): Map<string, Node> {
  let index = indexCache.get(nodes);
  if (!index) {
    index = new Map(nodes.map((node) => [node.id, node]));
    indexCache.set(nodes, index);
  }
  return index;
}

/** The routed polyline of a wire, or `null` when an end is missing. */
export function wirePolyline(nodes: Map<string, Node>, edge: Edge): Point[] | null {
  const from = nodes.get(edge.from.node);
  const to = nodes.get(edge.to.node);
  if (!from || !to) return null;
  const anchors = wireAnchors(from, edge.from.port, to, edge.to.port);
  if (!anchors) return null;
  return routeWire(anchors.from, anchors.to);
}

export interface WireHit extends PolylineHit {
  edge: Edge;
  polyline: Point[];
}

/** The power wire nearest to `point`, when within `tolerance`. */
export function findPowerWireAt(project: Project, point: Point, tolerance: number): WireHit | null {
  const nodes = indexNodes(project.nodes);
  let best: WireHit | null = null;
  for (const edge of project.edges) {
    if (edge.kind !== "power") continue;
    const polyline = wirePolyline(nodes, edge);
    if (!polyline) continue;
    const hit = nearestOnPolyline(polyline, point);
    if (hit && hit.distance <= tolerance && (!best || hit.distance < best.distance)) {
      best = { ...hit, edge, polyline };
    }
  }
  return best;
}

/** The node turned by `delta` degrees about its centre, kept on the grid. */
export function rotatedNode(node: Node, delta: number = 90): Node {
  const before = nodeSize(node);
  const rotation = normalizeRotation(node.rotation + delta);
  const turned: Node = { ...node, rotation };
  const after = nodeSize(turned);
  const cx = node.x + before.w / 2;
  const cy = node.y + before.h / 2;
  return { ...turned, x: snap(cx - after.w / 2), y: snap(cy - after.h / 2) };
}

/** Bounding box of a set of nodes (symbols only), or `null` when empty. */
export function boundsOf(nodes: readonly Node[]): { x: number; y: number; w: number; h: number } | null {
  if (nodes.length === 0) return null;
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const node of nodes) {
    const size = nodeSize(node);
    minX = Math.min(minX, node.x);
    minY = Math.min(minY, node.y);
    maxX = Math.max(maxX, node.x + size.w);
    maxY = Math.max(maxY, node.y + size.h);
  }
  return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
}

/** Side of the symbol where the name tag goes: the first side without ports. */
export function labelSide(node: Node): Side {
  if (isBus(node)) return nodeSize(node).w >= nodeSize(node).h ? "right" : "bottom";
  const used = new Set(nodePorts(node).map((port) => port.side));
  const preference: Side[] = ["right", "left", "top", "bottom"];
  return preference.find((side) => !used.has(side)) ?? "right";
}
