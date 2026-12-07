// Wire routing on the diagram: the route of a wire keeps clear of the
// symbols it is not connected to, of the two symbols it joins, and - where
// that costs little - of name tags. Pure functions over project data; the
// canvas, the hit tests of the store and the diagram export all draw a wire
// through `edgeRoute`, so what is drawn is what is hit.
import type { Edge, Node, Project } from "../engine/bindings";
import { summaryLines, type Side } from "./catalog";
import {
  BEND_COST,
  DIRECTIONS,
  GRID,
  STUB,
  busSegment,
  indexNodes,
  isBus,
  labelSide,
  nearestOnPolyline,
  nodeSize,
  routeCandidates,
  routeCost,
  simplifyPath,
  snap,
  wireAnchors,
  type Anchor,
  type Point,
  type PolylineHit,
} from "./geometry";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A wire stays at least this far from a symbol it is not connected to. */
export const SYMBOL_CLEARANCE = GRID / 2;
/** A wire that can avoid a name tag stays this far from it. */
export const LABEL_CLEARANCE = 2;
/** How far beyond its two ends a wire may go to get round something. */
export const ROUTE_MARGIN = 8 * GRID;

/** Coming too close to a symbol is worse than any detour. */
const HARD_COST = 100 * BEND_COST;
/** Running right through a symbol is worse than passing close to several. */
const THROUGH_COST = 10 * HARD_COST;
/** Crossing a name tag is accepted when avoiding it needs more than two extra bends. */
const SOFT_COST = 2.5 * BEND_COST;

// Name tag geometry, matching `.cnode-label` in styles/app.css.
const LABEL_LINE_HEIGHT = 13;
const LABEL_GAP_SIDE = 9;
const LABEL_GAP_ABOVE = 5;
const NAME_CHAR_WIDTH = 6.6;
const SUMMARY_CHAR_WIDTH = 5.9;
/** Widest name tag beside a symbol; longer lines are cut with an ellipsis. */
export const LABEL_MAX_WIDTH = 180;

/** What a wire has to keep clear of. */
export interface Avoid {
  /** Symbols of components the wire is not connected to. */
  hard: readonly Rect[];
  /** Name tags. */
  soft: readonly Rect[];
  /** Symbol of the component at the first end (the lead out of its port is exempt). */
  fromOwn?: Rect;
  /** Symbol of the component at the second end. */
  toOwn?: Rect;
}

function intersects(a: Rect, b: Rect): boolean {
  return a.x <= b.x + b.w && b.x <= a.x + a.w && a.y <= b.y + b.h && b.y <= a.y + a.h;
}

function union(a: Rect, b: Rect): Rect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y };
}

/**
 * True when an axis-aligned segment comes closer than `clearance` to a
 * rectangle. A segment exactly `clearance` away does not count.
 */
export function segmentHits(a: Point, b: Point, rect: Rect, clearance: number): boolean {
  return (
    Math.max(a.x, b.x) > rect.x - clearance &&
    Math.min(a.x, b.x) < rect.x + rect.w + clearance &&
    Math.max(a.y, b.y) > rect.y - clearance &&
    Math.min(a.y, b.y) < rect.y + rect.h + clearance
  );
}

/**
 * The part of a symbol a wire must not cross: the box of the symbol, or for
 * a bus the bar itself (its centre line).
 */
export function symbolRect(node: Node): Rect {
  if (isBus(node)) {
    const { a, b } = busSegment(node);
    return { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y };
  }
  const size = nodeSize(node);
  return { x: node.x, y: node.y, w: size.w, h: size.h };
}

/**
 * Where the name tag of a component stands, estimated from its text (the
 * exact width depends on the font). `null` when there is nothing to show.
 */
export function labelRect(node: Node): Rect | null {
  const summary = summaryLines(node.component);
  let width = node.name.length * NAME_CHAR_WIDTH;
  for (const line of summary) width = Math.max(width, line.length * SUMMARY_CHAR_WIDTH);
  if (width === 0) return null;
  width = Math.min(Math.ceil(width), LABEL_MAX_WIDTH);
  const height = ((node.name === "" ? 0 : 1) + summary.length) * LABEL_LINE_HEIGHT;
  const size = nodeSize(node);
  const side: Side = labelSide(node);
  const cx = node.x + size.w / 2;
  const cy = node.y + size.h / 2;
  switch (side) {
    case "right":
      return { x: node.x + size.w + LABEL_GAP_SIDE, y: cy - height / 2, w: width, h: height };
    case "left":
      return { x: node.x - LABEL_GAP_SIDE - width, y: cy - height / 2, w: width, h: height };
    case "top":
      return { x: cx - width / 2, y: node.y - LABEL_GAP_ABOVE - height, w: width, h: height };
    case "bottom":
      return { x: cx - width / 2, y: node.y + size.h + LABEL_GAP_ABOVE, w: width, h: height };
  }
}

// ---------------------------------------------------------------------------
// Scoring
// ---------------------------------------------------------------------------

interface Hits {
  hard: number;
  soft: number;
}

/** How often a route runs into something it should keep clear of. */
export function routeHits(path: readonly Point[], avoid: Avoid): Hits {
  let hard = 0;
  let soft = 0;
  const last = path.length - 2;
  for (let index = 0; index <= last; index++) {
    const a = path[index] as Point;
    const b = path[index + 1] as Point;
    for (const rect of avoid.hard) if (segmentHits(a, b, rect, SYMBOL_CLEARANCE)) hard++;
    // The lead out of a port touches its own symbol by definition.
    if (avoid.fromOwn && index > 0 && segmentHits(a, b, avoid.fromOwn, SYMBOL_CLEARANCE)) hard++;
    if (avoid.toOwn && index < last && segmentHits(a, b, avoid.toOwn, SYMBOL_CLEARANCE)) hard++;
    for (const rect of avoid.soft) if (segmentHits(a, b, rect, LABEL_CLEARANCE)) soft++;
  }
  return { hard, soft };
}

/** A bus bar as the router sees it: a line. */
function isBar(rect: Rect): boolean {
  return rect.w === 0 || rect.h === 0;
}

/**
 * True when a segment runs through a symbol, not merely too close to it. A
 * bar is a line, so a segment that touches it lies on it or ends on it: a
 * wire that has to get past a bar crosses it once, at right angles, and
 * never turns on it or runs along it.
 */
function runsThrough(a: Point, b: Point, rect: Rect): boolean {
  if (!isBar(rect)) return segmentHits(a, b, rect, 0);
  return (
    Math.max(a.x, b.x) >= rect.x &&
    Math.min(a.x, b.x) <= rect.x + rect.w &&
    Math.max(a.y, b.y) >= rect.y &&
    Math.min(a.y, b.y) <= rect.y + rect.h
  );
}

/** How often a route runs right through a symbol it is not connected to, not merely too close to it. */
function routeCrossings(path: readonly Point[], avoid: Avoid): number {
  let count = 0;
  for (let index = 0; index + 1 < path.length; index++) {
    for (const rect of avoid.hard) if (runsThrough(path[index] as Point, path[index + 1] as Point, rect)) count++;
  }
  return count;
}

function scoreOf(path: readonly Point[], hits: Hits, avoid: Avoid): number {
  const through = hits.hard > 0 ? routeCrossings(path, avoid) : 0;
  return routeCost(path) + hits.hard * HARD_COST + through * THROUGH_COST + hits.soft * SOFT_COST;
}

// ---------------------------------------------------------------------------
// Search for a way round
// ---------------------------------------------------------------------------

interface Blocker {
  rect: Rect;
  clearance: number;
  /**
   * A bar that may be crossed at right angles, at a price (see `CROSS_COST`).
   * Running along it stays out of the question.
   */
  crossable?: boolean;
}

/** What crossing a bar costs in the search: more than the bends of any way round that is worth taking. */
const CROSS_COST = 4 * BEND_COST;

/** Tiny binary heap of [cost, sequence, state]. */
class Queue {
  private readonly items: Array<[number, number, number]> = [];
  private sequence = 0;

  get size(): number {
    return this.items.length;
  }

  push(cost: number, state: number): void {
    const items = this.items;
    items.push([cost, this.sequence++, state]);
    let index = items.length - 1;
    while (index > 0) {
      const parent = (index - 1) >> 1;
      if (!this.before(index, parent)) break;
      [items[index], items[parent]] = [items[parent] as [number, number, number], items[index] as [number, number, number]];
      index = parent;
    }
  }

  pop(): [number, number, number] | undefined {
    const items = this.items;
    const top = items[0];
    const tail = items.pop();
    if (items.length > 0 && tail) {
      items[0] = tail;
      let index = 0;
      for (;;) {
        const left = 2 * index + 1;
        const right = left + 1;
        let least = index;
        if (left < items.length && this.before(left, least)) least = left;
        if (right < items.length && this.before(right, least)) least = right;
        if (least === index) break;
        [items[index], items[least]] = [items[least] as [number, number, number], items[index] as [number, number, number]];
        index = least;
      }
    }
    return top;
  }

  private before(i: number, j: number): boolean {
    const a = this.items[i] as [number, number, number];
    const b = this.items[j] as [number, number, number];
    return a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);
  }
}

// Directions of travel: right, down, left, up.
const STEP_X = [1, 0, -1, 0] as const;
const STEP_Y = [0, 1, 0, -1] as const;

function directionOf(vector: Point): number {
  if (vector.x > 0) return 0;
  if (vector.y > 0) return 1;
  if (vector.x < 0) return 2;
  return 3;
}

function lanes(values: number[], low: number, high: number): number[] {
  const kept = new Set<number>();
  for (const value of values) if (value >= low && value <= high) kept.add(value);
  return [...kept].sort((a, b) => a - b);
}

/** The search gives up on areas with more lane crossings than this (the wire then takes the simple route). */
const MAX_SEARCH_CELLS = 120_000;

/**
 * Fewest-bends (then shortest) orthogonal route from the lead of one port to
 * the lead of the other that runs into none of `blockers`, searched on the
 * grid lines that pass just outside each of them, inside `bounds`. `null`
 * when there is no such route.
 */
function searchRoute(from: Anchor, to: Anchor, blockers: readonly Blocker[], bounds: Rect): Point[] | null {
  const da = DIRECTIONS[from.side];
  const db = DIRECTIONS[to.side];
  const a1: Point = { x: from.x + da.x * STUB, y: from.y + da.y * STUB };
  const b1: Point = { x: to.x + db.x * STUB, y: to.y + db.y * STUB };

  const xValues = [a1.x, b1.x, snap((a1.x + b1.x) / 2), Math.min(a1.x, b1.x) - 2 * STUB, Math.max(a1.x, b1.x) + 2 * STUB];
  const yValues = [a1.y, b1.y, snap((a1.y + b1.y) / 2), Math.min(a1.y, b1.y) - 2 * STUB, Math.max(a1.y, b1.y) + 2 * STUB];
  for (const { rect, clearance } of blockers) {
    xValues.push(Math.floor((rect.x - clearance) / GRID) * GRID, Math.ceil((rect.x + rect.w + clearance) / GRID) * GRID);
    yValues.push(Math.floor((rect.y - clearance) / GRID) * GRID, Math.ceil((rect.y + rect.h + clearance) / GRID) * GRID);
  }
  const xs = lanes(xValues, bounds.x, bounds.x + bounds.w);
  const ys = lanes(yValues, bounds.y, bounds.y + bounds.h);
  const columns = xs.length;
  const rows = ys.length;
  if (columns * rows > MAX_SEARCH_CELLS) return null;
  const startColumn = xs.indexOf(a1.x);
  const startRow = ys.indexOf(a1.y);
  const goalColumn = xs.indexOf(b1.x);
  const goalRow = ys.indexOf(b1.y);
  if (startColumn < 0 || startRow < 0 || goalColumn < 0 || goalRow < 0) return null;

  // Which hops between neighbouring lane crossings run into a blocker:
  // `blockedRight[cell]` for the hop to the next column, `blockedDown[cell]`
  // for the hop to the next row (same test as `segmentHits`).
  const cells = columns * rows;
  const blockedRight = new Uint8Array(cells);
  const blockedDown = new Uint8Array(cells);
  // Bars crossed by a hop (only bars that may be crossed are counted here).
  const crossedRight = new Uint8Array(cells);
  const crossedDown = new Uint8Array(cells);
  for (const { rect, clearance, crossable } of blockers) {
    const x0 = rect.x - clearance;
    const x1 = rect.x + rect.w + clearance;
    const y0 = rect.y - clearance;
    const y1 = rect.y + rect.h + clearance;
    // A bar that may be crossed: hops across it are counted, hops along it stay blocked.
    const acrossIsDown = crossable === true && rect.h === 0;
    const acrossIsRight = crossable === true && rect.h !== 0 && rect.w === 0;
    for (let row = 0; row < rows; row++) {
      const y = ys[row] as number;
      const inside = y > y0 && y < y1;
      const below = row + 1 < rows && (ys[row + 1] as number) > y0 && y < y1;
      if (!inside && !below) continue;
      for (let column = 0; column < columns; column++) {
        const x = xs[column] as number;
        const cell = row * columns + column;
        if (inside && column + 1 < columns && (xs[column + 1] as number) > x0 && x < x1) {
          if (!acrossIsRight) blockedRight[cell] = 1;
          else if (x < rect.x && (xs[column + 1] as number) >= rect.x) crossedRight[cell] = (crossedRight[cell] as number) + 1;
        }
        if (below && x > x0 && x < x1) {
          if (!acrossIsDown) blockedDown[cell] = 1;
          else if (y < rect.y && (ys[row + 1] as number) >= rect.y) crossedDown[cell] = (crossedDown[cell] as number) + 1;
        }
      }
    }
  }
  /** The cell whose "right" or "down" entry describes the hop from a lane crossing in direction 0..3. */
  const hopCell = (column: number, row: number, direction: number): number => {
    switch (direction) {
      case 0:
      case 1:
        return row * columns + column;
      case 2:
        return row * columns + column - 1;
      default:
        return (row - 1) * columns + column;
    }
  };
  /** True when the hop from a lane crossing in direction 0..3 is free. */
  const open = (column: number, row: number, direction: number): boolean =>
    (direction % 2 === 0 ? blockedRight : blockedDown)[hopCell(column, row, direction)] === 0;
  /** Number of bars the hop crosses. */
  const crossed = (column: number, row: number, direction: number): number =>
    (direction % 2 === 0 ? crossedRight : crossedDown)[hopCell(column, row, direction)] as number;

  const stateOf = (column: number, row: number, direction: number) => (row * columns + column) * 4 + direction;
  const count = cells * 4;
  const cost = new Float64Array(count).fill(Number.POSITIVE_INFINITY);
  const parent = new Int32Array(count).fill(-1);
  const queue = new Queue();
  const start = stateOf(startColumn, startRow, directionOf(da));
  cost[start] = 0;
  queue.push(0, start);

  // The wire arrives at the second lead and then runs into the port: against
  // the direction the port faces.
  const arrival = directionOf({ x: -db.x, y: -db.y });
  let best = -1;
  let bestCost = Number.POSITIVE_INFINITY;

  while (queue.size > 0) {
    const [reached, , state] = queue.pop() as [number, number, number];
    if (reached > (cost[state] as number)) continue;
    if (reached >= bestCost) break;
    const direction = state % 4;
    const cell = (state - direction) / 4;
    const column = cell % columns;
    const row = (cell - column) / columns;

    if (column === goalColumn && row === goalRow) {
      const opposite = (arrival + 2) % 4;
      if (direction !== opposite) {
        const total = reached + (direction === arrival ? 0 : BEND_COST);
        if (total < bestCost) {
          bestCost = total;
          best = state;
        }
      }
      // Passing through the goal is allowed; the search goes on from here.
    }

    for (const turn of [0, 1, 3]) {
      const next = (direction + turn) % 4;
      const nextColumn = column + (STEP_X[next] as number);
      const nextRow = row + (STEP_Y[next] as number);
      if (nextColumn < 0 || nextColumn >= columns || nextRow < 0 || nextRow >= rows) continue;
      if (!open(column, row, next)) continue;
      const length =
        Math.abs((xs[nextColumn] as number) - (xs[column] as number)) + Math.abs((ys[nextRow] as number) - (ys[row] as number));
      const total = reached + length + (turn === 0 ? 0 : BEND_COST) + crossed(column, row, next) * CROSS_COST;
      const target = stateOf(nextColumn, nextRow, next);
      if (total < (cost[target] as number)) {
        cost[target] = total;
        parent[target] = state;
        queue.push(total, target);
      }
    }
  }
  if (best < 0) return null;

  const middle: Point[] = [];
  for (let state = best; state >= 0; state = parent[state] as number) {
    const cell = (state - (state % 4)) / 4;
    const column = cell % columns;
    middle.push({ x: xs[column] as number, y: ys[(cell - column) / columns] as number });
  }
  middle.reverse();
  return simplifyPath([{ x: from.x, y: from.y }, ...middle, { x: to.x, y: to.y }]);
}

/** The area a route between two ends may use. */
export function routeBounds(from: Point, to: Point): Rect {
  const x = Math.min(from.x, to.x) - ROUTE_MARGIN;
  const y = Math.min(from.y, to.y) - ROUTE_MARGIN;
  return {
    x,
    y,
    w: Math.max(from.x, to.x) + ROUTE_MARGIN - x,
    h: Math.max(from.y, to.y) + ROUTE_MARGIN - y,
  };
}

/**
 * Orthogonal route between two wire ends that keeps clear of `avoid`.
 *
 * With nothing in the way this is exactly `routeWire`: the simple route with
 * the fewest bends. When that route would run through a symbol (or over a
 * name tag) a way round is searched; the wire crosses a symbol only when
 * there is no way round within `ROUTE_MARGIN` of its ends. A symbol that
 * stands right in front of one of the two ports is passed as closely as it
 * has to be, and does not let the wire through any other symbol.
 */
export function routeAround(from: Anchor, to: Anchor, avoid: Avoid): Point[] {
  let best: Point[] | null = null;
  let bestScore = Number.POSITIVE_INFINITY;
  let bestHits: Hits = { hard: 0, soft: 0 };
  for (const path of routeCandidates(from, to)) {
    const hits = routeHits(path, avoid);
    const score = scoreOf(path, hits, avoid);
    if (score < bestScore) {
      best = path;
      bestScore = score;
      bestHits = hits;
    }
  }
  const simple = best as Point[];
  if (bestHits.hard === 0 && bestHits.soft === 0) return simple;
  if (from.x === to.x && from.y === to.y) return simple;

  const bounds = routeBounds(from, to);
  const symbols: Blocker[] = avoid.hard.map((rect) => ({ rect, clearance: SYMBOL_CLEARANCE }));
  if (avoid.fromOwn) symbols.push({ rect: avoid.fromOwn, clearance: SYMBOL_CLEARANCE });
  if (avoid.toOwn) symbols.push({ rect: avoid.toOwn, clearance: SYMBOL_CLEARANCE });
  const tags: Blocker[] = avoid.soft.map((rect) => ({ rect, clearance: LABEL_CLEARANCE }));

  const consider = (path: Point[] | null) => {
    if (!path) return;
    const hits = routeHits(path, avoid);
    const score = scoreOf(path, hits, avoid);
    if (score < bestScore) {
      best = path;
      bestScore = score;
      bestHits = hits;
    }
  };
  // Clear of symbols and name tags; failing that, clear of symbols.
  consider(searchRoute(from, to, [...symbols, ...tags], bounds));
  if (bestHits.hard > 0 && tags.length > 0) consider(searchRoute(from, to, symbols, bounds));
  if (bestHits.hard > 0) {
    // There is no way that is clear of every symbol. Two things can be the
    // reason, and neither is a reason to stop keeping clear of everything else.
    const da = DIRECTIONS[from.side];
    const db = DIRECTIONS[to.side];
    const leads: Array<[Point, Point]> = [
      [from, { x: from.x + da.x * STUB, y: from.y + da.y * STUB }],
      [{ x: to.x + db.x * STUB, y: to.y + db.y * STUB }, to],
    ];
    const facesPort = ({ rect, clearance }: Blocker) => leads.some(([a, b]) => segmentHits(a, b, rect, clearance));
    const own = symbols.slice(avoid.hard.length);
    const others = symbols.slice(0, avoid.hard.length);
    const openTags = tags.filter((tag) => !facesPort(tag));
    const search = (blockers: Blocker[]) =>
      searchRoute(from, to, [...blockers, ...own, ...openTags], bounds) ?? searchRoute(from, to, [...blockers, ...own], bounds);

    // Something stands right in front of a port: the wire cannot leave the
    // port, or arrive at it, without coming too close to that. It may be
    // touched, not crossed ...
    const facing = others.some(facesPort);
    // (A bar is a line: with no clearance at all a wire could turn on it.)
    const touched = others.map((blocker) =>
      facesPort(blocker) ? { rect: blocker.rect, clearance: isBar(blocker.rect) ? 1 : 0 } : blocker,
    );
    // ... unless it leaves no other way.
    if (facing) consider(search(touched) ?? search(others.filter((blocker) => !facesPort(blocker))));

    // A bus bar lies between the two ends and reaches further than the wire
    // may go to get round it: the wire crosses the bar, once and at right angles.
    const crossable = (blockers: Blocker[]) =>
      blockers.map((blocker) => (isBar(blocker.rect) ? { ...blocker, crossable: true } : blocker));
    if (bestHits.hard > 0 && others.some((blocker) => isBar(blocker.rect))) {
      consider(search(crossable(others)));
      if (facing) consider(search(crossable(touched)));
    }
  }
  return best as Point[];
}

// ---------------------------------------------------------------------------
// Routes of the wires of a project
// ---------------------------------------------------------------------------

interface Footprint {
  symbol: Rect;
  label: Rect | null;
  /** Everything the component covers. */
  all: Rect;
}

const footprints = new WeakMap<Node, Footprint>();

function footprintOf(node: Node): Footprint {
  let footprint = footprints.get(node);
  if (!footprint) {
    const symbol = symbolRect(node);
    const label = labelRect(node);
    footprint = { symbol, label, all: label ? union(symbol, label) : symbol };
    footprints.set(node, footprint);
  }
  return footprint;
}

const CELL = 240;

interface SpatialIndex {
  nodes: readonly Node[];
  cells: Map<number, number[]>;
}

const cellKey = (column: number, row: number) => column * 131_071 + row;

const spatialIndexes = new WeakMap<readonly Node[], SpatialIndex>();

function spatialIndex(nodes: readonly Node[]): SpatialIndex {
  let index = spatialIndexes.get(nodes);
  if (!index) {
    const cells = new Map<number, number[]>();
    for (let position = 0; position < nodes.length; position++) {
      const { all } = footprintOf(nodes[position] as Node);
      const lastColumn = Math.floor((all.x + all.w) / CELL);
      const lastRow = Math.floor((all.y + all.h) / CELL);
      for (let column = Math.floor(all.x / CELL); column <= lastColumn; column++) {
        for (let row = Math.floor(all.y / CELL); row <= lastRow; row++) {
          const key = cellKey(column, row);
          const cell = cells.get(key);
          if (cell) cell.push(position);
          else cells.set(key, [position]);
        }
      }
    }
    index = { nodes, cells };
    spatialIndexes.set(nodes, index);
  }
  return index;
}

/** The components whose symbol or name tag reaches into `area`, in document order. */
export function nodesNear(nodes: readonly Node[], area: Rect): Node[] {
  const index = spatialIndex(nodes);
  const found = new Set<number>();
  const lastColumn = Math.floor((area.x + area.w) / CELL);
  const lastRow = Math.floor((area.y + area.h) / CELL);
  for (let column = Math.floor(area.x / CELL); column <= lastColumn; column++) {
    for (let row = Math.floor(area.y / CELL); row <= lastRow; row++) {
      const cell = index.cells.get(cellKey(column, row));
      if (!cell) continue;
      for (const position of cell) {
        if (!found.has(position) && intersects(footprintOf(nodes[position] as Node).all, area)) found.add(position);
      }
    }
  }
  return [...found].sort((a, b) => a - b).map((position) => nodes[position] as Node);
}

/** What a wire between two components has to keep clear of, given the components around it. */
export function avoidFor(from: Node | null, to: Node | null, near: readonly Node[]): Avoid {
  const hard: Rect[] = [];
  const soft: Rect[] = [];
  for (const node of near) {
    if (node === from || node === to) continue;
    const footprint = footprintOf(node);
    hard.push(footprint.symbol);
    if (footprint.label) soft.push(footprint.label);
  }
  const avoid: Avoid = { hard, soft };
  for (const own of [from, to]) {
    if (!own) continue;
    const footprint = footprintOf(own);
    if (footprint.label) soft.push(footprint.label);
  }
  if (from) avoid.fromOwn = footprintOf(from).symbol;
  if (to) avoid.toOwn = footprintOf(to).symbol;
  return avoid;
}

/** A routed wire: its two ends and the corner points between them. */
export interface EdgeRoute {
  from: Anchor;
  to: Anchor;
  points: Point[];
}

interface RouteCacheEntry {
  /** The node list the entry was last checked against. */
  nodes: readonly Node[];
  from: Node;
  to: Node;
  near: readonly Node[];
  route: EdgeRoute | null;
}

const routeCache = new WeakMap<Edge, RouteCacheEntry>();

function samePoints(a: readonly Point[], b: readonly Point[]): boolean {
  if (a.length !== b.length) return false;
  for (let index = 0; index < a.length; index++) {
    if ((a[index] as Point).x !== (b[index] as Point).x || (a[index] as Point).y !== (b[index] as Point).y) return false;
  }
  return true;
}

function sameNodes(a: readonly Node[], b: readonly Node[]): boolean {
  if (a.length !== b.length) return false;
  for (let index = 0; index < a.length; index++) if (a[index] !== b[index]) return false;
  return true;
}

/**
 * The route of a wire, or `null` when one of its ends does not exist. The
 * same object is returned for as long as the two components it joins and the
 * components around it are unchanged, so a wire is redrawn only when its
 * route can have changed.
 */
export function edgeRoute(nodes: readonly Node[], edge: Edge): EdgeRoute | null {
  const cached = routeCache.get(edge);
  if (cached && cached.nodes === nodes) return cached.route;
  const byId = indexNodes(nodes);
  const from = byId.get(edge.from.node);
  const to = byId.get(edge.to.node);
  if (!from || !to) return null;
  const fresh = !cached || cached.from !== from || cached.to !== to;
  if (!fresh && cached.route === null) {
    cached.nodes = nodes;
    return null;
  }

  const anchors = fresh ? wireAnchors(from, edge.from.port, to, edge.to.port) : cached.route;
  if (!anchors) {
    routeCache.set(edge, { nodes, from, to, near: [], route: null });
    return null;
  }
  const near = nodesNear(nodes, routeBounds(anchors.from, anchors.to)).filter((node) => node !== from && node !== to);
  if (!fresh && sameNodes(cached.near, near)) {
    cached.nodes = nodes;
    return cached.route;
  }

  const points = routeAround(anchors.from, anchors.to, avoidFor(from, to, near));
  // A component moved nearby without changing this route: keep the object.
  const kept = !fresh && cached.route && samePoints(cached.route.points, points) ? cached.route : null;
  const route: EdgeRoute = kept ?? { from: anchors.from, to: anchors.to, points };
  routeCache.set(edge, { nodes, from, to, near, route });
  return route;
}

/** The corner points of a wire, or `null` when one of its ends does not exist. */
export function wirePolyline(nodes: readonly Node[], edge: Edge): Point[] | null {
  return edgeRoute(nodes, edge)?.points ?? null;
}

/**
 * Route of a wire that is being drawn: from a component to a point (or to
 * another component once the pointer is over one of its terminals).
 */
export function previewRoute(nodes: readonly Node[], from: Anchor, to: Anchor, source: Node, target: Node | null): Point[] {
  const near = nodesNear(nodes, routeBounds(from, to));
  return routeAround(from, to, avoidFor(source, target, near));
}

export interface WireHit extends PolylineHit {
  edge: Edge;
  polyline: Point[];
}

/** The power wire nearest to `point`, when within `tolerance`. */
export function findPowerWireAt(project: Project, point: Point, tolerance: number): WireHit | null {
  let best: WireHit | null = null;
  for (const edge of project.edges) {
    if (edge.kind !== "power") continue;
    const polyline = wirePolyline(project.nodes, edge);
    if (!polyline) continue;
    const hit = nearestOnPolyline(polyline, point);
    if (hit && hit.distance <= tolerance && (!best || hit.distance < best.distance)) {
      best = { ...hit, edge, polyline };
    }
  }
  return best;
}
