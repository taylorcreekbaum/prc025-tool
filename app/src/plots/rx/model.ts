// The R-X diagram as data for the screen: which part of the plane is shown,
// where every point of the plot data falls, and what the readout and the
// table say about it. Everything here is a pure function of the plot data
// of the evaluation (`RxPlot`, architecture 17.5) and of the state of the
// view.
//
// What is drawn is the plot data and nothing else. Every vertex of a line
// and every mark is a point of the data put through the two scales; no
// curve, reach or limit is calculated, and whether the element operates at
// a load point is the flag of that point. The arithmetic of this file only
// places things: the view that holds the data, round ticks, which end of a
// clipped line gets a continuation mark, the polar form of a point for the
// readout.
import type { RxLoadPoint, RxPlot, RxPoint, RxRole, RxShape } from "../../engine/bindings";
import type { AxisTick } from "../common/Axes";
import type { TableSection } from "../common/DataTable";
import { DECIMALS, NOT_A_NUMBER, UNIT_TEXT, formatAdaptive, formatFixed, withUnit } from "../common/format";
import type { HitTarget } from "../common/hit";
import { BOTTOM_MARGIN, leftMargin, plotRect, rightMargin, textWidth, type PlotRect } from "../common/layout";
import { linePath, px, type ScreenPoint } from "../common/path";
import type { ReadoutContent } from "../common/Readout";
import { linearScale, type Scale } from "../common/scale";
import { linearTicks, neighbourStep, niceStep, stepValue, type Step } from "../common/ticks";
import { boundsOf, containEqual, isView, padView, span, type Range, type SpacePoint, type View } from "../common/view";

/** Ohms of the axes, the readout and the table: primary, or at the relay by `secondaryPerPrimary`. */
export type RxUnit = "primary" | "relay";

/** What the legend lists and can switch off: the roles of the shapes and the two kinds of load point. */
export type RxLayer = RxRole | "pointQuiet" | "pointOperating";

/** The layers in the order of the legend. */
export const RX_LAYERS: readonly RxLayer[] = [
  "characteristic",
  "operatingRegion",
  "mtaLine",
  "blinder",
  "loadEncroachment",
  "limit",
  "loadRay",
  "pointQuiet",
  "pointOperating",
];

export const RX_LAYER_LABEL: Record<RxLayer, string> = {
  characteristic: "Characteristic as set",
  operatingRegion: "Operating region",
  mtaLine: "Maximum torque angle line",
  blinder: "Blinder",
  loadEncroachment: "Load encroachment",
  limit: "Limit of an option",
  loadRay: "Load ray of an option",
  pointQuiet: "Load point, element does not operate",
  pointOperating: "Load point, element operates",
};

/** Class of the marks of a role (common/style.ts). */
export const ROLE_CLASS: Record<RxRole, string> = {
  characteristic: "plot-rx-characteristic",
  operatingRegion: "plot-rx-region",
  mtaLine: "plot-rx-mta",
  blinder: "plot-rx-blinder",
  loadEncroachment: "plot-rx-encroachment",
  limit: "plot-rx-limit",
  loadRay: "plot-rx-ray",
};

/** Sizes of the load marks, pixels: the mark of the governing configuration of an option is larger and has a ring. */
export const MARK = {
  quiet: { radius: 3.5, governing: 5, ring: 9 },
  operating: { half: 4.5, governing: 6.5, ring: 10.5 },
} as const;

/** Roles from the bottom of the drawing to its top; the characteristic lies over everything it is compared with. */
const PAINT_ORDER: readonly RxRole[] = ["operatingRegion", "limit", "loadRay", "mtaLine", "blinder", "loadEncroachment", "characteristic"];

/** Roles in the order in which the pointer and the keys find their points: what is read most comes first. */
const READ_ORDER: readonly RxRole[] = ["characteristic", "blinder", "loadEncroachment", "limit", "mtaLine", "loadRay", "operatingRegion"];

/** Names for the ids of the data, given by the screen that shows the plot. Without them the ids are shown. */
export interface RxLabels {
  option?(id: string): string;
  configuration?(id: string): string;
}

export function optionLabel(id: string, labels?: RxLabels): string {
  return labels?.option?.(id) ?? `Option ${id}`;
}

export function configurationLabel(id: string, labels?: RxLabels): string {
  return labels?.configuration?.(id) ?? `Configuration ${id}`;
}

/** The factor from primary ohms to relay ohms, or `null` where the data give none that can be used. */
export function relayFactor(plot: RxPlot): number | null {
  const factor = plot.secondaryPerPrimary;
  return typeof factor === "number" && Number.isFinite(factor) && factor > 0 ? factor : null;
}

function isFinitePoint(point: { r: number; x: number }): boolean {
  return Number.isFinite(point.r) && Number.isFinite(point.x);
}

// ---------------------------------------------------------------------------
// The view
// ---------------------------------------------------------------------------

/** Room around the data in the fitted view, as a share of their extent. */
const FIT_PADDING = 0.08;

/** The roles the fitted view always holds in full: the characteristic and the limits. */
const FIT_ROLES: ReadonlySet<RxRole> = new Set<RxRole>(["characteristic", "operatingRegion", "limit", "mtaLine"]);

/**
 * The fitted view in primary ohms, before it is given equal scales: the
 * origin, the whole characteristic with its operating region and its MTA
 * line, every limit, and the load point of the governing configuration of
 * every option, with a little room around them. Lines without an end run
 * out of it, as they should; load points of other configurations can lie
 * outside it, and the plot says how many do. A plot that holds none of
 * these is fitted to whatever it holds.
 */
export function rxFitView(plot: RxPlot): View {
  const points: SpacePoint[] = [{ x: 0, y: 0 }];
  for (const shape of plot.shapes) {
    if (!FIT_ROLES.has(shape.role)) continue;
    for (const point of shape.points) points.push({ x: point.r, y: point.x });
  }
  for (const load of plot.loadPoints) {
    if (load.governing) points.push({ x: load.r, y: load.x });
  }
  let bounds = boundsOf(points);
  if (!bounds || (span(bounds.x) === 0 && span(bounds.y) === 0)) {
    for (const shape of plot.shapes) for (const point of shape.points) points.push({ x: point.r, y: point.x });
    for (const load of plot.loadPoints) points.push({ x: load.r, y: load.x });
    bounds = boundsOf(points);
  }
  if (!bounds) return padView({ x: { min: 0, max: 0 }, y: { min: 0, max: 0 } }, FIT_PADDING);
  // Data on one line: as much room across the line as along it.
  const across = Math.max(span(bounds.x), span(bounds.y));
  const roomy = (range: Range): Range =>
    span(range) === 0 && across > 0 ? { min: range.min - across / 2, max: range.max + across / 2 } : range;
  return padView({ x: roomy(bounds.x), y: roomy(bounds.y) }, FIT_PADDING);
}

const TOP_MARGIN = 10;
/** Grid lines are at least this far apart, and further where the numbers under the R axis need the room. */
const TICK_SPACING_PX = 40;
/** Room between two numbers under the R axis. */
const LABEL_GAP_PX = 12;

export interface RxLayoutOptions {
  /** Size of the drawing, pixels. */
  readonly width: number;
  readonly height: number;
  /** The view in primary ohms; `null` for the fitted view. */
  readonly view: View | null;
  readonly unit: RxUnit;
}

export interface RxLayout {
  readonly width: number;
  readonly height: number;
  /** The plot area inside the drawing. */
  readonly rect: PlotRect;
  /** The part of the plane that is shown, primary ohms; a unit of R and a unit of X have the same length. */
  readonly view: View;
  /** The fitted view for this size. */
  readonly fit: View;
  readonly fitted: boolean;
  /** Primary ohms to pixels of the plot area: R from its left edge, X from its top edge. */
  readonly x: Scale;
  readonly y: Scale;
  /** The unit that is shown: `relay` only where the data give the factor. */
  readonly unit: RxUnit;
  /** Ohms shown per primary ohm: 1, or `secondaryPerPrimary`. */
  readonly factor: number;
  readonly xTicks: readonly AxisTick[];
  readonly yTicks: readonly AxisTick[];
  readonly xTitle: string;
  readonly yTitle: string;
}

function unitText(unit: RxUnit): string {
  return unit === "relay" ? UNIT_TEXT.ohmSecondary : UNIT_TEXT.ohmPrimary;
}

function layoutWith(plot: RxPlot, options: RxLayoutOptions, left: number, right: number): RxLayout {
  const relay = options.unit === "relay" ? relayFactor(plot) : null;
  const unit: RxUnit = relay === null ? "primary" : "relay";
  const factor = relay ?? 1;
  const rect = plotRect(options.width, options.height, { top: TOP_MARGIN, right, bottom: BOTTOM_MARGIN, left });
  const fit = containEqual(rxFitView(plot), rect.width, rect.height);
  const fitted = options.view === null || !isView(options.view);
  const view = options.view !== null && isView(options.view) ? containEqual(options.view, rect.width, rect.height) : fit;
  const x = linearScale([view.x.min, view.x.max], [0, rect.width]);
  const y = linearScale([view.y.min, view.y.max], [rect.height, 0]);
  // One step for both axes: the grid is made of squares, as the scales are equal.
  const shownPerPixel = (span(view.x) / rect.width) * factor;
  const ticksAt = (range: Range, scale: Scale, step: Step): AxisTick[] =>
    linearTicks(range.min * factor, range.max * factor, step).map((tick) => ({
      at: scale.toPixel(tick.value / factor),
      label: tick.label,
      major: true,
    }));
  const enough = (step: Step) => ticksAt(view.x, x, step).length >= 2 && ticksAt(view.y, y, step).length >= 2;
  let step = niceStep(shownPerPixel * TICK_SPACING_PX);
  // A small plot area: finer steps until each axis has two numbers to read the scale from.
  for (let attempt = 0; attempt < 6 && !enough(step); attempt += 1) step = neighbourStep(step, "finer");
  // Long numbers (-0.0025, 1.5e9) need more room than the usual distance: coarser steps, while two numbers remain.
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const widest = ticksAt(view.x, x, step).reduce((most, tick) => Math.max(most, textWidth(tick.label ?? "")), 0);
    if (widest + LABEL_GAP_PX <= stepValue(step) / shownPerPixel) break;
    const coarser = neighbourStep(step, "coarser");
    if (!enough(coarser)) break;
    step = coarser;
  }
  const xTicks = ticksAt(view.x, x, step);
  return {
    width: options.width,
    height: options.height,
    rect,
    view,
    fit,
    fitted,
    x,
    y,
    unit,
    factor,
    xTicks,
    yTicks: ticksAt(view.y, y, step),
    xTitle: `R (${unitText(unit)})`,
    yTitle: `X (${unitText(unit)})`,
  };
}

/**
 * Plot area, view, scales and ticks of an R-X diagram of the given size.
 * The scales are equal at every size and in every view, so a circle of the
 * data is a circle on the screen. The margins follow the length of the
 * tick labels, which follow the view: the layout is made once with the
 * usual margins and once more with those its labels need.
 */
export function rxLayout(plot: RxPlot, options: RxLayoutOptions): RxLayout {
  const usual = textWidth("-0.00");
  const first = layoutWith(plot, options, leftMargin(usual), rightMargin(usual));
  const widest = (ticks: readonly AxisTick[]) =>
    ticks.reduce((most, tick) => {
      const label = tick.label ?? "";
      // Room for a sign whether or not the view holds negative values, so that
      // the plot area does not move when the view is dragged across zero.
      return Math.max(most, textWidth(label.startsWith("-") ? label : `-${label}`));
    }, usual);
  const left = leftMargin(widest(first.yTicks));
  const right = rightMargin(widest(first.xTicks));
  return left === first.rect.x && right === rightMargin(usual) ? first : layoutWith(plot, options, left, right);
}

/** A point of the data on the screen, in pixels of the plot area. */
export function place(layout: RxLayout, point: { r: number; x: number }): ScreenPoint {
  return { x: layout.x.toPixel(point.r), y: layout.y.toPixel(point.x) };
}

function inPlot(layout: RxLayout, at: ScreenPoint): boolean {
  return at.x >= 0 && at.x <= layout.rect.width && at.y >= 0 && at.y <= layout.rect.height;
}

// ---------------------------------------------------------------------------
// The scene: what is drawn
// ---------------------------------------------------------------------------

export type Emphasis = "normal" | "selected" | "dimmed";

/** A line or a filled outline of the data. */
export interface ScenePath {
  readonly key: string;
  /** Place of the shape in `RxPlot.shapes`. */
  readonly shape: number;
  readonly id: string;
  readonly role: RxRole;
  readonly option: string | null;
  readonly className: string;
  readonly d: string;
}

/**
 * A point of a shape that no line can be drawn to or from: the only point of
 * the shape, or one whose neighbours are not numbers. A dot at that point.
 */
export interface SceneDot {
  readonly key: string;
  readonly shape: number;
  /** Place of the point in the shape. */
  readonly point: number;
  readonly id: string;
  readonly role: RxRole;
  readonly className: string;
  readonly at: ScreenPoint;
}

/** The mark at an end of a line that continues beyond it. */
export interface SceneEnd {
  readonly key: string;
  readonly shape: number;
  /** Place of the end point in the points of the shape. */
  readonly point: number;
  readonly className: string;
  readonly at: ScreenPoint;
  /** Direction in which the line continues, degrees on the screen (clockwise from the right). */
  readonly angleDeg: number;
}

export interface ScenePoint {
  readonly key: string;
  /** Place of the point in `RxPlot.loadPoints`. */
  readonly index: number;
  readonly option: string;
  readonly operates: boolean;
  readonly governing: boolean;
  readonly className: string;
  readonly at: ScreenPoint;
}

export interface SceneLabel {
  readonly key: string;
  readonly shape: number;
  /** Place of the point of the shape the label stands at. */
  readonly point: number;
  readonly text: string;
  readonly className: string;
  readonly at: ScreenPoint;
  /** The text stands to the right of its point and above it, unless there is no room there. */
  readonly left: boolean;
  readonly below: boolean;
}

/** A point the pointer or the keys can read: of a shape, or a load point. */
export type RxPointRef =
  | { readonly kind: "shape"; readonly shape: number; readonly point: number }
  | { readonly kind: "load"; readonly index: number };

export interface RxScene {
  /** Fills of the operating region. */
  readonly regions: readonly ScenePath[];
  /** Lines, from the bottom of the drawing to its top. */
  readonly lines: readonly ScenePath[];
  readonly dots: readonly SceneDot[];
  readonly ends: readonly SceneEnd[];
  /** Load points; those of governing configurations last, so that they lie on top. */
  readonly points: readonly ScenePoint[];
  readonly labels: readonly SceneLabel[];
  /** Load points that are shown and lie outside the view, and how many are shown in all. */
  readonly pointsOutside: number;
  readonly pointsShown: number;
  /** Points of the data that are not numbers and so have no place in the plane, on shapes and among the load points. */
  readonly notDrawn: number;
  /** True when the plot data hold nothing that can be drawn. */
  readonly empty: boolean;
}

export interface RxSceneOptions {
  readonly hidden: ReadonlySet<RxLayer>;
  /** The option to emphasise; the shapes and load points of other options are dimmed. */
  readonly selectedOption: string | null;
}

function pointLayer(load: RxLoadPoint): RxLayer {
  return load.operates ? "pointOperating" : "pointQuiet";
}

/** The options the data name, on shapes and on load points. */
export function rxOptions(plot: RxPlot): string[] {
  const seen = new Set<string>();
  for (const shape of plot.shapes) if (typeof shape.option === "string") seen.add(shape.option);
  for (const load of plot.loadPoints) seen.add(load.option);
  return [...seen];
}

/** How a mark of `option` is shown while `selected` is the option to emphasise. Marks of no option are never dimmed. */
export function emphasisOf(option: string | null, selected: string | null): Emphasis {
  if (selected === null || option === null) return "normal";
  return option === selected ? "selected" : "dimmed";
}

function withEmphasis(className: string, emphasis: Emphasis): string {
  return emphasis === "normal" ? className : `${className} is-${emphasis}`;
}

/** The selection that takes effect: an option the data do not name emphasises nothing and dims nothing. */
export function effectiveSelection(plot: RxPlot, selected: string | null | undefined): string | null {
  if (selected === null || selected === undefined) return null;
  return rxOptions(plot).includes(selected) ? selected : null;
}

/**
 * The ends at which an open-ended shape continues. Blinders and the
 * boundary of the load region have no end on either side. A load ray runs
 * from the limit outward (`RxRole`), so of its two ends the one further
 * from the origin is the open one.
 */
function openEnds(shape: RxShape): number[] {
  const last = shape.points.length - 1;
  if (!shape.openEnded || shape.closed || last < 1) return [];
  if (shape.role !== "loadRay") return [0, last];
  const first = shape.points[0];
  const final = shape.points[last];
  if (!first || !final) return [];
  return Math.hypot(final.r, final.x) >= Math.hypot(first.r, first.x) ? [last] : [0];
}

/** Room a label needs around its point to be written inside the plot area. */
const LABEL_ROOM = 14;

/** Everything the diagram draws for these data in this layout. */
export function rxScene(plot: RxPlot, layout: RxLayout, options: RxSceneOptions): RxScene {
  const selected = effectiveSelection(plot, options.selectedOption);
  const regions: ScenePath[] = [];
  const lines: ScenePath[] = [];
  const dots: SceneDot[] = [];
  const ends: SceneEnd[] = [];
  const labels: SceneLabel[] = [];
  let drawable = 0;
  let limitCount = 0;
  let notDrawn = plot.loadPoints.filter((load) => !isFinitePoint(load)).length;
  for (const shape of plot.shapes) notDrawn += shape.points.filter((point) => !isFinitePoint(point)).length;

  for (const role of PAINT_ORDER) {
    plot.shapes.forEach((shape, index) => {
      if (shape.role !== role) return;
      const finite = shape.points.filter(isFinitePoint);
      if (finite.length === 0) return;
      drawable += 1;
      if (options.hidden.has(role)) return;
      const option = typeof shape.option === "string" ? shape.option : null;
      const emphasis = emphasisOf(option, selected);
      const className = withEmphasis(ROLE_CLASS[role], emphasis);
      const key = `${index}`;
      const screen = shape.points.map((point) => place(layout, point));

      // A point without a neighbour that is a number stands alone: a dot, so that it can be seen.
      const alone = shape.points.map((point, at) => {
        if (!isFinitePoint(point)) return false;
        const before = shape.points[at - 1];
        const after = shape.points[at + 1];
        return !(before && isFinitePoint(before)) && !(after && isFinitePoint(after));
      });
      shape.points.forEach((point, at) => {
        if (!alone[at]) return;
        dots.push({ key: `${index}:${at}`, shape: index, point: at, id: shape.id, role, className: `plot-rx-dot ${className}`, at: place(layout, point) });
      });
      if (alone.filter(Boolean).length < finite.length) {
        const joined = screen.map((at, place) => (alone[place] ? { x: Number.NaN, y: Number.NaN } : at));
        const path: ScenePath = {
          key,
          shape: index,
          id: shape.id,
          role,
          option,
          className,
          d: linePath(joined, shape.closed || role === "operatingRegion"),
        };
        if (role === "operatingRegion") regions.push(path);
        else lines.push(path);
      }

      for (const end of openEnds(shape)) {
        const at = screen[end];
        const before = screen[end === 0 ? 1 : end - 1];
        if (!at || !before) continue;
        const dx = at.x - before.x;
        const dy = at.y - before.y;
        if (!Number.isFinite(dx) || !Number.isFinite(dy) || (dx === 0 && dy === 0)) continue;
        ends.push({
          key: `${index}:${end}`,
          shape: index,
          point: end,
          className: `plot-rx-end ${className}`,
          at,
          angleDeg: (Math.atan2(dy, dx) * 180) / Math.PI,
        });
      }

      if (role === "limit" && option !== null) {
        // The name of the option beside its arc, at a vertex of the arc that
        // is in view. Arcs of similar radius get their names at different
        // vertices, two apart, so that the names do not fall on each other.
        const room = textWidth(option) + LABEL_ROOM;
        const visible: number[] = [];
        const roomy: number[] = [];
        screen.forEach((at, pointIndex) => {
          if (!Number.isFinite(at.x) || !Number.isFinite(at.y) || !inPlot(layout, at)) return;
          visible.push(pointIndex);
          if (at.x <= layout.rect.width - room && at.y >= LABEL_ROOM) roomy.push(pointIndex);
        });
        // Where no vertex in view has room to its right and above it, the name goes to the other side of one that is in view.
        const candidates = roomy.length > 0 ? roomy : visible;
        const pick = candidates[Math.max(0, candidates.length - 1 - 2 * limitCount)];
        const at = pick === undefined ? undefined : screen[pick];
        if (pick !== undefined && at) {
          labels.push({
            key,
            shape: index,
            point: pick,
            text: option,
            className: withEmphasis("plot-label", emphasis),
            at,
            left: at.x > layout.rect.width - room,
            below: at.y < LABEL_ROOM,
          });
        }
        limitCount += 1;
      }
    });
  }

  const points: ScenePoint[] = [];
  let pointsOutside = 0;
  let pointsShown = 0;
  for (const governing of [false, true]) {
    plot.loadPoints.forEach((load, index) => {
      if (load.governing !== governing || !isFinitePoint(load)) return;
      drawable += 1;
      if (options.hidden.has(pointLayer(load))) return;
      const at = place(layout, load);
      pointsShown += 1;
      if (!inPlot(layout, at)) pointsOutside += 1;
      const kind = load.operates ? "plot-rx-operating" : "plot-rx-quiet";
      points.push({
        key: `${index}`,
        index,
        option: load.option,
        operates: load.operates,
        governing: load.governing,
        className: withEmphasis(`plot-rx-point ${kind}${load.governing ? " is-governing" : ""}`, emphasisOf(load.option, selected)),
        at,
      });
    });
  }

  return { regions, lines, dots, ends, points, labels, pointsOutside, pointsShown, notDrawn, empty: drawable === 0 };
}

// ---------------------------------------------------------------------------
// Reading points: pointer, keys, readout
// ---------------------------------------------------------------------------

/** The point of the data a reference names, or `null` when the data no longer hold it. */
export function pointOf(plot: RxPlot, ref: RxPointRef): RxPoint | null {
  const point = ref.kind === "load" ? plot.loadPoints[ref.index] : plot.shapes[ref.shape]?.points[ref.point];
  return point && isFinitePoint(point) ? { r: point.r, x: point.x } : null;
}

/** True when the last point of a closed shape repeats its first. */
function repeatsFirst(shape: RxShape): boolean {
  const first = shape.points[0];
  const last = shape.points[shape.points.length - 1];
  return shape.closed && shape.points.length > 2 && first !== undefined && last !== undefined && first.r === last.r && first.x === last.x;
}

/**
 * Every point of the layers that are shown, in the order in which the keys
 * step through them: the load points, then the shapes from the
 * characteristic on. A closing point that repeats the first is listed once.
 */
export function rxStops(plot: RxPlot, hidden: ReadonlySet<RxLayer>): RxPointRef[] {
  const stops: RxPointRef[] = [];
  plot.loadPoints.forEach((load, index) => {
    if (isFinitePoint(load) && !hidden.has(pointLayer(load))) stops.push({ kind: "load", index });
  });
  for (const role of READ_ORDER) {
    if (hidden.has(role)) continue;
    plot.shapes.forEach((shape, index) => {
      if (shape.role !== role) return;
      const count = repeatsFirst(shape) ? shape.points.length - 1 : shape.points.length;
      for (let point = 0; point < count; point += 1) {
        const value = shape.points[point];
        if (value && isFinitePoint(value)) stops.push({ kind: "shape", shape: index, point });
      }
    });
  }
  return stops;
}

/** Pixels around the mark of a load point within which the pointer is still taken to be on it. */
const MARK_REACH = 4;

/**
 * Radius within which the pointer is on the mark of a load point: half the
 * size of the mark as it is drawn, and a little around it. A load point lies
 * on the limit of its option, so a vertex of that line is always close by;
 * the mark is what the pointer is after.
 */
function markRadius(load: RxLoadPoint): number {
  const drawn = load.operates
    ? load.governing
      ? MARK.operating.governing
      : MARK.operating.half
    : load.governing
      ? MARK.quiet.governing
      : MARK.quiet.radius;
  return drawn + MARK_REACH;
}

/** The points of the shown layers that are in view, each at its place and the load points with the size of their marks, for the pointer to find the nearest. */
export function rxHitTargets(plot: RxPlot, layout: RxLayout, hidden: ReadonlySet<RxLayer>): HitTarget<RxPointRef>[] {
  const targets: HitTarget<RxPointRef>[] = [];
  for (const ref of rxStops(plot, hidden)) {
    const point = pointOf(plot, ref);
    if (!point) continue;
    const at = place(layout, point);
    if (!inPlot(layout, at)) continue;
    const load = ref.kind === "load" ? plot.loadPoints[ref.index] : undefined;
    if (load) targets.push({ x: at.x, y: at.y, radius: markRadius(load), ref });
    else targets.push({ x: at.x, y: at.y, ref });
  }
  return targets;
}

export function sameRef(a: RxPointRef | null, b: RxPointRef | null): boolean {
  if (a === null || b === null) return a === b;
  if (a.kind === "load") return b.kind === "load" && a.index === b.index;
  return b.kind === "shape" && a.shape === b.shape && a.point === b.point;
}

/**
 * The stop the keys move to from `current`: the next or the previous point,
 * or the first point of the next or the previous line or mark. From no
 * point the first step goes to the first stop. `null` when there is none.
 */
export function stepStop(stops: readonly RxPointRef[], current: RxPointRef | null, by: 1 | -1, unit: "point" | "item"): RxPointRef | null {
  if (stops.length === 0) return null;
  const here = current === null ? -1 : stops.findIndex((stop) => sameRef(stop, current));
  if (here < 0) return stops[by === 1 ? 0 : stops.length - 1] ?? null;
  const wrap = (index: number, length: number) => ((index % length) + length) % length;
  if (unit === "point") return stops[wrap(here + by, stops.length)] ?? null;
  // The first stop of every line and of every load point, and the one the current stop belongs to.
  const item = (ref: RxPointRef) => (ref.kind === "load" ? `l${ref.index}` : `s${ref.shape}`);
  const starts: number[] = [];
  let group = 0;
  stops.forEach((stop, index) => {
    const before = stops[index - 1];
    if (before === undefined || item(before) !== item(stop)) starts.push(index);
    if (index === here) group = starts.length - 1;
  });
  const start = starts[wrap(group + by, starts.length)];
  return start === undefined ? null : (stops[start] ?? null);
}

/** Decimals of ohms in the unit shown (architecture 17.4). */
function ohmDecimals(unit: RxUnit): number {
  return unit === "relay" ? DECIMALS.ohmSecondary : DECIMALS.ohmPrimary;
}

/** R, X, magnitude and angle of a point of the data, as texts in the unit shown. */
export interface PointTexts {
  readonly r: string;
  readonly x: string;
  readonly magnitude: string;
  readonly angle: string;
}

/**
 * A point of the data as numbers. The values are the point's own, times the
 * factor to relay ohms where that unit is shown; magnitude and angle are
 * the same point in polar form, the angle measured from the +R axis and
 * not given for the origin.
 */
export function pointTexts(point: { r: number; x: number }, unit: RxUnit, factor: number): PointTexts {
  const decimals = ohmDecimals(unit);
  const r = point.r * factor;
  const x = point.x * factor;
  const atOrigin = point.r === 0 && point.x === 0;
  return {
    r: formatAdaptive(r, decimals),
    x: formatAdaptive(x, decimals),
    magnitude: formatAdaptive(Math.hypot(r, x), decimals),
    angle: atOrigin || !isFinitePoint(point) ? NOT_A_NUMBER : formatFixed((Math.atan2(point.x, point.r) * 180) / Math.PI, DECIMALS.degree),
  };
}

function form(shape: RxShape): string {
  if (shape.closed) return "closed line";
  return shape.openEnded ? "line that continues beyond what is drawn" : "line";
}

function yesNo(value: boolean): string {
  return value ? "yes" : "no";
}

/** What the readout says about a point: what it belongs to, then its values in the unit shown. */
export function rxReadout(plot: RxPlot, ref: RxPointRef, layout: Pick<RxLayout, "unit" | "factor">, labels?: RxLabels): ReadoutContent | null {
  const point = pointOf(plot, ref);
  if (!point) return null;
  const texts = pointTexts(point, layout.unit, layout.factor);
  const ohm = unitText(layout.unit);
  const rows = [
    { label: "R", value: withUnit(texts.r, ohm) },
    { label: "X", value: withUnit(texts.x, ohm) },
    { label: "|Z|", value: withUnit(texts.magnitude, ohm) },
    { label: "Angle", value: texts.angle === NOT_A_NUMBER ? texts.angle : withUnit(texts.angle, UNIT_TEXT.degree) },
  ];
  if (ref.kind === "load") {
    const load = plot.loadPoints[ref.index];
    if (!load) return null;
    const notes = [optionLabel(load.option, labels), configurationLabel(load.configurationId, labels)];
    if (load.governing) notes.push("Governing configuration of the option");
    notes.push(load.operates ? "The element operates at this point" : "The element does not operate at this point");
    return { title: "Load point", notes, rows };
  }
  const shape = plot.shapes[ref.shape];
  if (!shape) return null;
  const notes: string[] = [];
  if (typeof shape.option === "string") notes.push(optionLabel(shape.option, labels));
  notes.push(`${shape.id}, point ${ref.point + 1} of ${shape.points.length}`);
  if (shape.openEnded && !shape.closed) notes.push("The line continues beyond what is drawn");
  return { title: RX_LAYER_LABEL[shape.role] ?? shape.role, notes, rows };
}

// ---------------------------------------------------------------------------
// The text alternative
// ---------------------------------------------------------------------------

/**
 * The data of the plot as two tables: the load points, and every point of
 * every line. The numbers are those of the readout, in the unit shown.
 */
export function rxTable(plot: RxPlot, layout: Pick<RxLayout, "unit" | "factor">, labels?: RxLabels): TableSection[] {
  const ohm = unitText(layout.unit);
  const values = [
    { header: `R (${ohm})`, numeric: true },
    { header: `X (${ohm})`, numeric: true },
    { header: `|Z| (${ohm})`, numeric: true },
    { header: `Angle (${UNIT_TEXT.degree})`, numeric: true },
  ];
  const numbers = (point: { r: number; x: number }): string[] => {
    const texts = pointTexts(point, layout.unit, layout.factor);
    return [texts.r, texts.x, texts.magnitude, texts.angle];
  };
  const loadRows = plot.loadPoints.map((load) => [
    optionLabel(load.option, labels),
    configurationLabel(load.configurationId, labels),
    yesNo(load.governing),
    yesNo(load.operates),
    ...numbers(load),
  ]);
  const lineRows: string[][] = [];
  for (const role of READ_ORDER) {
    plot.shapes.forEach((shape) => {
      if (shape.role !== role) return;
      const option = typeof shape.option === "string" ? optionLabel(shape.option, labels) : "";
      // A shape without points is listed too: the table accounts for everything the data hold.
      if (shape.points.length === 0) lineRows.push([RX_LAYER_LABEL[role], shape.id, option, form(shape), "no points", "", "", "", ""]);
      shape.points.forEach((point, index) => {
        lineRows.push([
          RX_LAYER_LABEL[role],
          shape.id,
          option,
          form(shape),
          `${index + 1} of ${shape.points.length}`,
          ...numbers(point),
        ]);
      });
    });
  }
  return [
    {
      key: "load-points",
      caption: "Load points: the limit impedance of every option in every configuration",
      columns: [{ header: "Option" }, { header: "Configuration" }, { header: "Governing configuration" }, { header: "Element operates" }, ...values],
      rows: loadRows,
      empty: "The plot data hold no load points.",
    },
    {
      key: "lines",
      caption: "Lines: every point of every shape",
      columns: [{ header: "Kind" }, { header: "Shape" }, { header: "Option" }, { header: "Form" }, { header: "Point" }, ...values],
      rows: lineRows,
      empty: "The plot data hold no shapes.",
    },
  ];
}

/** The drawing in a sentence, for a reader who cannot see it: counts of what the data hold. */
export function rxSummary(plot: RxPlot): string {
  const operating = plot.loadPoints.filter((load) => load.operates).length;
  const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
  return (
    `${count(plot.shapes.length, "line", "lines")} and ${count(plot.loadPoints.length, "load point", "load points")}; ` +
    `the element operates at ${operating} of them. The table gives every point.`
  );
}

/** The orientation of the plane in the words of architecture 17.5. */
const UNIT_CAPTION: Record<RxUnit, string> = {
  primary: "R and X in primary ohms. Exported power is at +R.",
  relay: "R and X in relay ohms. Exported power is at +R.",
};

/**
 * The lines under the drawing: the unit and the orientation of the plane,
 * how many load points the view leaves out, and how many points of the data
 * cannot be drawn at all. The drawing never leaves data out without saying so.
 */
export function rxCaptions(
  layout: Pick<RxLayout, "unit">,
  scene: Pick<RxScene, "pointsOutside" | "pointsShown" | "notDrawn">,
): string[] {
  const captions = [UNIT_CAPTION[layout.unit]];
  if (scene.pointsOutside === 1) captions.push(`1 of ${scene.pointsShown} load points lies outside the view.`);
  else if (scene.pointsOutside > 1) captions.push(`${scene.pointsOutside} of ${scene.pointsShown} load points lie outside the view.`);
  if (scene.notDrawn === 1) captions.push("1 point of the data is not a number and is not drawn; the table lists it.");
  else if (scene.notDrawn > 1) captions.push(`${scene.notDrawn} points of the data are not numbers and are not drawn; the table lists them.`);
  return captions;
}

/** Transform of a mark that stands at a point of the data. */
export function translateTo(point: ScreenPoint): string {
  return `translate(${px(point.x)} ${px(point.y)})`;
}
