// R-X plot data for the tests of the plots and for the gallery. The engine
// does not return element results with plot data yet, so these are built
// here, by small functions that follow the rules of docs/architecture.md
// section 17.5 sentence by sentence (each function quotes its sentence), on
// the shapes of section 12.1. Nothing of the application reads this file.
//
// All names are invented (Unit 1, GSU T1, Relay 21P). The numbers are of
// the size such elements have: a fraction of an ohm primary at the terminals
// of a generator with some 25 relay ohms per primary ohm, and some hundred
// ohms primary on the high-voltage side with a tenth of that at the relay.
import type { RxLoadPoint, RxPlot, RxPoint, RxRole, RxShape } from "../../engine/bindings";

// ---------------------------------------------------------------------------
// Angles and points
// ---------------------------------------------------------------------------

const ORIGIN: RxPoint = { r: 0, x: 0 };

/** Cosine and sine of an angle in degrees, exact at the whole multiples of 90 degrees. */
function unit(deg: number): RxPoint {
  const turn = ((deg % 360) + 360) % 360;
  if (turn === 0) return { r: 1, x: 0 };
  if (turn === 90) return { r: 0, x: 1 };
  if (turn === 180) return { r: -1, x: 0 };
  if (turn === 270) return { r: 0, x: -1 };
  const rad = (turn * Math.PI) / 180;
  return { r: Math.cos(rad), x: Math.sin(rad) };
}

/** The point at `magnitude` ohms and `deg` degrees from the +R axis. */
export function polar(magnitude: number, deg: number): RxPoint {
  const e = unit(deg);
  return { r: magnitude * e.r + 0, x: magnitude * e.x + 0 };
}

function plus(a: RxPoint, b: RxPoint): RxPoint {
  return { r: a.r + b.r, x: a.x + b.x };
}

function scaled(a: RxPoint, by: number): RxPoint {
  return { r: a.r * by + 0, x: a.x * by + 0 };
}

function dot(a: RxPoint, b: RxPoint): number {
  return a.r * b.r + a.x * b.x;
}

export function magnitude(point: RxPoint): number {
  return Math.hypot(point.r, point.x);
}

function angleDeg(point: RxPoint): number {
  return (Math.atan2(point.x, point.r) * 180) / Math.PI;
}

/** A point turned about the origin; a turn by a whole multiple of 90 degrees changes signs and exchanges coordinates without rounding. */
function turned(point: RxPoint, deg: number): RxPoint {
  const e = unit(deg);
  return { r: point.r * e.r - point.x * e.x + 0, x: point.r * e.x + point.x * e.r + 0 };
}

// ---------------------------------------------------------------------------
// 17.5: sampling
// ---------------------------------------------------------------------------

/**
 * "Sampling: circles and arcs by their points at the whole multiples of 5
 * degrees about their centre and by their ends (73 points for a full
 * circle; an arc that holds no such multiple is drawn by its two ends)".
 * The arc runs counter-clockwise about `centre` from `fromDeg` to `toDeg`.
 */
export function arcPoints(centre: RxPoint, radius: number, fromDeg: number, toDeg: number): RxPoint[] {
  const on = (deg: number) => plus(centre, polar(radius, deg));
  const points = [on(fromDeg)];
  for (let k = Math.floor(fromDeg / 5) + 1; k * 5 < toDeg; k += 1) points.push(on(k * 5));
  points.push(on(toDeg));
  return points;
}

/** A full circle: the arc from 0 to 360 degrees, 73 points, the last one the first again. */
export function circlePoints(centre: RxPoint, radius: number): RxPoint[] {
  return arcPoints(centre, radius, 0, 360);
}

/** "... the `limit` of an option as an arc of radius `|Z_lim|` from -30 to +120 degrees." */
export function limitArc(zLim: number): RxPoint[] {
  return arcPoints(ORIGIN, zLim, -30, 120);
}

// ---------------------------------------------------------------------------
// 12.1: the shapes as set, in the orientation as entered
// ---------------------------------------------------------------------------

/** A characteristic as entered, before it is turned into the orientation that is tested. */
export interface Characteristic {
  /** "`characteristic` is the outline of the shape as set, one closed line." */
  readonly outline: RxPoint[];
  /** The line at the maximum torque angle, where the shape has one. */
  readonly mtaLine: RxPoint[] | null;
  /** "... the largest distance of a point of the shape as set from the origin". */
  readonly extent: number;
}

export interface Circle {
  readonly centre: RxPoint;
  readonly radius: number;
}

/** The circle of a mho: "The circle whose diameter runs from `Z_R` to `Z_F` on the line at `MTA`". `zR` and `zF` are positions on that line. */
function mhoCircle(zR: number, zF: number, mtaDeg: number): Circle {
  return { centre: polar((zR + zF) / 2, mtaDeg), radius: Math.abs(zF - zR) / 2 };
}

/** A mho: forward reach `reach` and reverse offset `offset` (0: through the origin) at `mtaDeg`. */
export function mho(reach: number, offset: number, mtaDeg: number): Characteristic & { circle: Circle } {
  const circle = mhoCircle(-offset, reach, mtaDeg);
  return {
    circle,
    outline: circlePoints(circle.centre, circle.radius),
    mtaLine: [polar(-offset, mtaDeg), polar(reach, mtaDeg)],
    extent: magnitude(circle.centre) + circle.radius,
  };
}

/**
 * A lens or a tomato: "The points `Z` with `|arg((Z_F - Z) / (Z - Z_R))| <=
 * comparatorAngleDeg` ... 90 degrees gives the circle; above 90 degrees the
 * shape is the tomato." Its outline is two arcs between `Z_R` and `Z_F`,
 * each counter-clockwise about its own centre: along the first from `Z_R`
 * to `Z_F`, along the second back.
 */
export function lens(reach: number, offset: number, mtaDeg: number, comparatorDeg: number): Characteristic {
  const zR = polar(-offset, mtaDeg);
  const zF = polar(reach, mtaDeg);
  const mid = polar((reach - offset) / 2, mtaDeg);
  const half = (reach + offset) / 2;
  const alpha = (comparatorDeg * Math.PI) / 180;
  const radius = half / Math.sin(alpha);
  // Centres on the line across the axis: to the left of it for a lens, to its right for a tomato.
  const across = half / Math.tan(alpha);
  const left = unit(mtaDeg + 90);
  const first = plus(mid, scaled(left, across));
  const second = plus(mid, scaled(left, -across));
  const about = (centre: RxPoint, from: RxPoint, to: RxPoint): RxPoint[] => {
    const start = angleDeg({ r: from.r - centre.r, x: from.x - centre.x });
    let end = angleDeg({ r: to.r - centre.r, x: to.x - centre.x });
    while (end <= start) end += 360;
    // The ends are the points themselves, not their angles put back on the circle.
    return [from, ...arcPoints(centre, radius, start, end).slice(1, -1), to];
  };
  const outline = [...about(first, zR, zF), ...about(second, zF, zR).slice(1)];
  return { outline, mtaLine: [zR, zF], extent: Math.max(...outline.map(magnitude)) };
}

/**
 * A quadrilateral: "Between the lines `X = reach` and `X = -offset`, and
 * between the two lines inclined at `MTA` through `(resistiveReach, 0)` and
 * `(-resistiveReach, 0)`". Four corners; "straight lines by their end points".
 */
export function quadrilateral(reach: number, offset: number, resistiveReach: number, mtaDeg: number): Characteristic {
  const cot = 1 / Math.tan((mtaDeg * Math.PI) / 180);
  const corners = [
    { r: resistiveReach - offset * cot, x: -offset },
    { r: resistiveReach + reach * cot, x: reach },
    { r: -resistiveReach + reach * cot, x: reach },
    { r: -resistiveReach - offset * cot, x: -offset },
  ];
  return {
    outline: corners,
    mtaLine: [
      { r: -offset * cot, x: -offset },
      { r: reach * cot, x: reach },
    ],
    extent: Math.max(...corners.map(magnitude)),
  };
}

/** A polygon: "its edges and everything inside them. The points are joined in the order entered and the last to the first". It has no MTA line. */
export function polygon(corners: RxPoint[]): Characteristic {
  return { outline: [...corners, ...corners.slice(0, 1)], mtaLine: null, extent: Math.max(...corners.map(magnitude)) };
}

// ---------------------------------------------------------------------------
// 12.1 and 17.5: blinders and load encroachment
// ---------------------------------------------------------------------------

/** "... clipped at three times the largest of the limit magnitudes and the largest distance of a point of the shape as set from the origin". */
export function clipRadius(limits: number[], extent: number): number {
  return 3 * Math.max(extent, ...limits);
}

export interface BlinderSetting {
  /** Where the two lines cross the R axis: at `+r` and `-r`. */
  readonly r: number;
  readonly angleDeg: number;
}

/**
 * "Each blinder is a line inclined at `angleDeg`, crossing the R axis at
 * `+r` and `-r`". "Lines without an end ... are clipped at [the clip
 * radius] ...; a blinder ... that lies entirely beyond that radius is left
 * out." Each line is given by its two ends on the clip circle.
 */
export function blinderLines(setting: BlinderSetting, clip: number): RxPoint[][] {
  const along = unit(setting.angleDeg);
  const lines: RxPoint[][] = [];
  for (const side of [1, -1]) {
    const through = { r: side * setting.r, x: 0 };
    const foot = plus(through, scaled(along, -dot(through, along)));
    const distance = magnitude(foot);
    if (distance >= clip) continue;
    const run = Math.sqrt((clip - distance) * (clip + distance));
    lines.push([plus(foot, scaled(along, -run)), plus(foot, scaled(along, run))]);
  }
  return lines;
}

export type LoadRegion =
  /** "`impedanceArc`: the points with `|Z| > reach` and `negativeAngleDeg < arg(Z) < positiveAngleDeg`." */
  | { readonly kind: "impedanceArc"; readonly reach: number; readonly negativeAngleDeg: number; readonly positiveAngleDeg: number }
  /** "`resistiveReach`: the points with `R > resistiveReach` and `|arg(Z)| < angleDeg`." */
  | { readonly kind: "resistiveReach"; readonly resistiveReach: number; readonly angleDeg: number };

/**
 * The boundary of the load region as one line without an end: in along the
 * upper angle limit, along the front, out along the lower angle limit. The
 * front of an `impedanceArc` is an arc about the origin and is sampled like
 * every arc. Left out when it lies entirely beyond the clip radius.
 */
export function loadBoundary(region: LoadRegion, clip: number): RxPoint[][] {
  if (region.kind === "impedanceArc") {
    if (region.reach >= clip) return [];
    const front = arcPoints(ORIGIN, region.reach, region.negativeAngleDeg, region.positiveAngleDeg).reverse();
    return [[polar(clip, region.positiveAngleDeg), ...front, polar(clip, region.negativeAngleDeg)]];
  }
  if (region.resistiveReach >= clip) return [];
  const height = region.resistiveReach * Math.tan((region.angleDeg * Math.PI) / 180);
  return [
    [
      polar(clip, region.angleDeg),
      { r: region.resistiveReach, x: height },
      { r: region.resistiveReach, x: -height },
      polar(clip, -region.angleDeg),
    ],
  ];
}

// ---------------------------------------------------------------------------
// 17.5: the outline of the operating region
// ---------------------------------------------------------------------------

/** The part of a closed straight-edged outline on the side of a line through `through` to which `normal` points, the line included. */
function keepSide(outline: RxPoint[], through: RxPoint, normal: RxPoint): RxPoint[] {
  const side = (point: RxPoint) => dot({ r: point.r - through.r, x: point.x - through.x }, normal);
  const kept: RxPoint[] = [];
  outline.forEach((from, index) => {
    const to = outline[(index + 1) % outline.length];
    if (!to) return;
    const a = side(from);
    const b = side(to);
    if (a >= 0) kept.push(from);
    if ((a > 0 && b < 0) || (a < 0 && b > 0)) {
      const t = a / (a - b);
      kept.push({ r: from.r + (to.r - from.r) * t, x: from.x + (to.x - from.x) * t });
    }
  });
  return kept;
}

/** The corners of a closed outline without the closing repeat of the first. */
function corners(outline: RxPoint[]): RxPoint[] {
  const first = outline[0];
  const last = outline[outline.length - 1];
  return first && last && outline.length > 1 && first.r === last.r && first.x === last.x ? outline.slice(0, -1) : outline;
}

/**
 * "Blinders: only the part between the two blinders remains, the two lines
 * included." For a shape with straight edges: the outline cut by the two
 * lines, "straight lines by their end points".
 */
export function straightBetweenBlinders(outline: RxPoint[], setting: BlinderSetting): RxPoint[] {
  const normal = unit(setting.angleDeg - 90);
  const right = keepSide(corners(outline), { r: setting.r, x: 0 }, scaled(normal, -1));
  const both = keepSide(right, { r: -setting.r, x: 0 }, normal);
  return [...both, ...both.slice(0, 1)];
}

/**
 * The same for the circle of a mho: the arcs of the circle between the two
 * lines, each with its ends on a blinder and its points at the whole
 * multiples of 5 degrees between them, joined along the blinders.
 */
export function circleBetweenBlinders(circle: Circle, setting: BlinderSetting): RxPoint[] {
  const along = unit(setting.angleDeg);
  const normal = unit(setting.angleDeg - 90);
  const half = setting.r * Math.abs(dot({ r: 1, x: 0 }, normal));
  // Angles about the centre at which the two lines cross the circle.
  const crossings: number[] = [];
  for (const side of [1, -1]) {
    const through = { r: side * setting.r, x: 0 };
    const offset = dot({ r: circle.centre.r - through.r, x: circle.centre.x - through.x }, normal);
    if (Math.abs(offset) >= circle.radius) continue;
    const foot = plus(circle.centre, scaled(normal, -offset));
    const run = Math.sqrt(circle.radius * circle.radius - offset * offset);
    for (const sign of [1, -1]) {
      const point = plus(foot, scaled(along, sign * run));
      crossings.push(angleDeg({ r: point.r - circle.centre.r, x: point.x - circle.centre.x }));
    }
  }
  if (crossings.length === 0) return circlePoints(circle.centre, circle.radius);
  const sorted = [...crossings].sort((a, b) => a - b);
  const outline: RxPoint[] = [];
  sorted.forEach((from, index) => {
    const next = sorted[(index + 1) % sorted.length];
    if (next === undefined) return;
    const to = next > from ? next : next + 360;
    const middle = plus(circle.centre, polar(circle.radius, (from + to) / 2));
    if (Math.abs(dot(middle, normal)) <= half) outline.push(...arcPoints(circle.centre, circle.radius, from, to));
  });
  return [...outline, ...outline.slice(0, 1)];
}

/**
 * "Load encroachment: the load region is removed." For the circle of a mho
 * that holds the origin and an `impedanceArc` whose front lies inside the
 * circle: round the circle from the upper angle limit to the lower one, in
 * along that limit to the front, along the front, and out again.
 */
export function circleWithoutLoadRegion(
  circle: Circle,
  region: { reach: number; negativeAngleDeg: number; positiveAngleDeg: number },
): RxPoint[] {
  const leaves = (deg: number): RxPoint => {
    const e = unit(deg);
    const along = dot(circle.centre, e);
    const rho = along + Math.sqrt(along * along - dot(circle.centre, circle.centre) + circle.radius * circle.radius);
    return scaled(e, rho);
  };
  // What this function is written for: the front lies inside the circle on every ray of the load region.
  for (let deg = region.negativeAngleDeg; deg <= region.positiveAngleDeg; deg += 1) {
    if (magnitude(leaves(deg)) <= region.reach) throw new Error("the front of the load region leaves the circle");
  }
  const upper = leaves(region.positiveAngleDeg);
  const lower = leaves(region.negativeAngleDeg);
  const about = (point: RxPoint) => angleDeg({ r: point.r - circle.centre.r, x: point.x - circle.centre.x });
  const from = about(upper);
  let to = about(lower);
  while (to <= from) to += 360;
  const round = [upper, ...arcPoints(circle.centre, circle.radius, from, to).slice(1, -1), lower];
  const front = arcPoints(ORIGIN, region.reach, region.negativeAngleDeg, region.positiveAngleDeg);
  return [...round, ...front, upper];
}

// ---------------------------------------------------------------------------
// 17.5: options, limits, load rays, load points
// ---------------------------------------------------------------------------

export interface OptionSpec {
  /** Option id as the evaluation names it: `1b`, or a hybrid pair `7a+10`. */
  readonly option: string;
  /** `|Z_lim|` of the governing configuration, primary ohms. */
  readonly zLim: number;
  /** Load angle of the option, degrees. */
  readonly angleDeg: number;
}

export interface ConfigurationSpec {
  readonly id: string;
  /** `|Z_lim|` in this configuration over that of the governing one: 1 for the governing configuration, above 1 for the others. */
  readonly ratio: number;
  /** Load angle in this configuration less that of the governing one, degrees. */
  readonly angleShiftDeg: number;
}

export const ONE_CONFIGURATION: ConfigurationSpec[] = [{ id: "all-in-service", ratio: 1, angleShiftDeg: 0 }];

/** Forty configurations: the governing one and thirty-nine with a larger limit impedance, at slightly different load angles. */
export function fortyConfigurations(): ConfigurationSpec[] {
  const list: ConfigurationSpec[] = [{ id: "configuration-01", ratio: 1, angleShiftDeg: 0 }];
  for (let index = 1; index < 40; index += 1) {
    list.push({
      id: `configuration-${String(index + 1).padStart(2, "0")}`,
      ratio: 1 + index * 0.02 + (index % 5) * 0.013,
      angleShiftDeg: ((index * 7) % 11) * 0.3 - 1.5,
    });
  }
  return list;
}

/** True when `point` lies inside one of the closed outlines or on none of their outside (ray casting; for test data only). */
function insideAny(outlines: RxPoint[][], point: RxPoint): boolean {
  return outlines.some((outline) => {
    let inside = false;
    const ring = corners(outline);
    ring.forEach((a, index) => {
      const b = ring[(index + ring.length - 1) % ring.length];
      if (!b) return;
      if (a.x > point.x !== b.x > point.x && point.r < ((b.r - a.r) * (point.x - a.x)) / (b.x - a.x) + a.r) inside = !inside;
    });
    return inside;
  });
}

// ---------------------------------------------------------------------------
// Putting a plot together
// ---------------------------------------------------------------------------

export type Orientation = "asEntered" | "reversed";

export interface PlotSpec {
  readonly characteristic: Characteristic;
  /** Outlines of the operating region as entered; absent: "the same line where nothing cuts the shape". An empty list: the region is not drawn. */
  readonly operatingRegion?: RxPoint[][];
  readonly blinders?: BlinderSetting;
  readonly loadRegion?: LoadRegion;
  /** "... drawn in the orientation in which it is tested ...; an element tested in both orientations is drawn in both." */
  readonly orientations: Orientation[];
  /** "... turned by the angle of a delta CT conversion". */
  readonly deltaCtAngleDeg?: number;
  readonly options: OptionSpec[];
  readonly configurations: ConfigurationSpec[];
  /** "`secondaryPerPrimary` converts to relay ohms." */
  readonly secondaryPerPrimary: number | null;
  /** Load points at which the element operates although the drawn region does not hold them (a region too narrow to be drawn). */
  readonly operatesAt?: string[];
}

function shape(id: string, role: RxRole, points: RxPoint[], extra: { option?: string; closed?: boolean; openEnded?: boolean } = {}): RxShape {
  return { id, role, option: extra.option ?? null, closed: extra.closed ?? false, openEnded: extra.openEnded ?? false, points };
}

/** The plot data of an element, as section 17.5 describes them. */
export function buildRxPlot(spec: PlotSpec): RxPlot {
  const clip = clipRadius(
    spec.options.map((option) => option.zLim),
    spec.characteristic.extent,
  );
  const regions = spec.operatingRegion ?? [spec.characteristic.outline];
  const shapes: RxShape[] = [];
  const operating: RxPoint[][] = [];

  for (const orientation of spec.orientations) {
    // "Blinders and load encroachment are part of the characteristic and turn with it."
    const turn = (orientation === "reversed" ? 180 : 0) + (spec.deltaCtAngleDeg ?? 0);
    const place = (points: RxPoint[]) => points.map((point) => turned(point, turn));
    const suffix = spec.orientations.length > 1 ? `-${orientation === "reversed" ? "reversed" : "as-entered"}` : "";
    shapes.push(shape(`characteristic${suffix}`, "characteristic", place(spec.characteristic.outline), { closed: true }));
    regions.forEach((region, index) => {
      const points = place(region);
      operating.push(points);
      shapes.push(shape(`operating-region${suffix}${regions.length > 1 ? `-${index + 1}` : ""}`, "operatingRegion", points, { closed: true }));
    });
    if (spec.blinders) {
      blinderLines(spec.blinders, clip).forEach((line, index) => {
        shapes.push(shape(`blinder${suffix}-${index + 1}`, "blinder", place(line), { openEnded: true }));
      });
    }
    if (spec.loadRegion) {
      loadBoundary(spec.loadRegion, clip).forEach((line) => {
        shapes.push(shape(`load-encroachment${suffix}`, "loadEncroachment", place(line), { openEnded: true }));
      });
    }
    if (spec.characteristic.mtaLine) shapes.push(shape(`mta-line${suffix}`, "mtaLine", place(spec.characteristic.mtaLine)));
  }

  const loadPoints: RxLoadPoint[] = [];
  for (const option of spec.options) {
    // The limit and the load ray lie in the plane of the plot; they do not turn with the characteristic.
    shapes.push(shape(`limit-${option.option}`, "limit", limitArc(option.zLim), { option: option.option }));
    // "Ray at the load angle of an option, from |Z limit| outward"; a line without an end, clipped and marked `openEnded`.
    shapes.push(
      shape(`load-ray-${option.option}`, "loadRay", [polar(option.zLim, option.angleDeg), polar(clip, option.angleDeg)], {
        option: option.option,
        openEnded: true,
      }),
    );
    // "`loadPoints` holds `Z_lim` of every option and configuration with whether the element operates there."
    for (const configuration of spec.configurations) {
      const point = polar(option.zLim * configuration.ratio, option.angleDeg + configuration.angleShiftDeg);
      const named = spec.operatesAt?.includes(`${option.option}/${configuration.id}`) ?? false;
      loadPoints.push({
        option: option.option,
        configurationId: configuration.id,
        r: point.r,
        x: point.x,
        operates: named || insideAny(operating, point),
        governing: configuration.ratio === 1,
      });
    }
  }
  return { secondaryPerPrimary: spec.secondaryPerPrimary, shapes, loadPoints };
}

// ---------------------------------------------------------------------------
// The test plots
// ---------------------------------------------------------------------------

export interface RxTestPlot {
  /** Short name, used in addresses and file names. */
  readonly name: string;
  readonly title: string;
  /** What the plot is there to show. */
  readonly description: string;
  readonly plot: RxPlot;
  /** The option a screen would have selected, for the plots that show emphasis. */
  readonly selectedOption?: string;
}

/** Relay ohms per primary ohm at the terminals of a generator: CT 25000/5 over VT 24000/120. */
const AT_GENERATOR = 25;
/** The same on the high-voltage side of a GSU: CT 2000/5 over VT 345000/115. */
const AT_HIGH_SIDE = 400 / 3000;

const OPTION_1A: OptionSpec = { option: "1a", zLim: 0.2795, angleDeg: 58.7 };
const OPTION_1B: OptionSpec = { option: "1b", zLim: 0.3094, angleDeg: 56.4 };
const OPTION_1C: OptionSpec = { option: "1c", zLim: 0.3412, angleDeg: 52.1 };
const THREE_OPTIONS = [OPTION_1A, OPTION_1B, OPTION_1C];
const SIX_OPTIONS: OptionSpec[] = [
  ...THREE_OPTIONS,
  { option: "7a", zLim: 0.2583, angleDeg: 61.9 },
  { option: "7b", zLim: 0.2921, angleDeg: 47.3 },
  { option: "7a+10", zLim: 0.3718, angleDeg: 43.6 },
];

const OFFSET_MHO = mho(0.332, 0.1, 85);
const WIDE_MHO = mho(0.46, 0.08, 85);
const BLINDERS: BlinderSetting = { r: 0.1, angleDeg: 85 };
const LOAD_ARC = { kind: "impedanceArc", reach: 0.11, negativeAngleDeg: -30, positiveAngleDeg: 45 } as const;

/** A rectangle on the high-voltage side, and the load region that cuts it in two. */
const SLAB = polygon([
  { r: 40, x: -30 },
  { r: 120, x: -30 },
  { r: 120, x: 30 },
  { r: 40, x: 30 },
]);
// The front of the load region (R = 20) lies before the rectangle, so only the two angle limits cut it.
const SLAB_LOAD = { kind: "resistiveReach", resistiveReach: 20, angleDeg: 12 } as const;
const SLAB_PARTS = [
  // Above the upper angle limit and below the lower one; the limits themselves belong to the operating region (12.1, Boundaries).
  [...keepSide(corners(SLAB.outline), ORIGIN, unit(SLAB_LOAD.angleDeg + 90))],
  [...keepSide(corners(SLAB.outline), ORIGIN, unit(-SLAB_LOAD.angleDeg - 90))],
].map((part) => [...part, ...part.slice(0, 1)]);

export const RX_TEST_PLOTS: readonly RxTestPlot[] = [
  {
    name: "mho-through-origin",
    title: "Relay 21P, Unit 1: mho through the origin",
    description: "A mho without offset, tested as entered. One option, one configuration; the element does not operate at the load point.",
    plot: buildRxPlot({
      characteristic: mho(0.28, 0, 85),
      orientations: ["asEntered"],
      options: [OPTION_1A],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "offset-mho",
    title: "Relay 21P, Unit 1: offset mho",
    description: "Reverse offset, three options. The element operates at the load points of Options 1a and 1b and not at that of Option 1c.",
    plot: buildRxPlot({
      characteristic: OFFSET_MHO,
      orientations: ["asEntered"],
      options: THREE_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
    selectedOption: "1b",
  },
  {
    name: "lens",
    title: "Relay 21P, Unit 2: lens",
    description: "Comparator angle 65 degrees: two arcs between the reverse and the forward end.",
    plot: buildRxPlot({
      characteristic: lens(0.36, 0.05, 80, 65),
      orientations: ["asEntered"],
      options: [OPTION_1A, OPTION_1B],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "tomato",
    title: "Relay 21P, Unit 2: tomato",
    description: "Comparator angle 115 degrees: the two arcs are the longer ones of their circles.",
    plot: buildRxPlot({
      characteristic: lens(0.3, 0.04, 80, 115),
      orientations: ["asEntered"],
      options: [OPTION_1A, OPTION_1B],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "quadrilateral",
    title: "Relay 21P, Unit 3: quadrilateral",
    description: "Four corners, given without a closing repeat of the first; the flag `closed` joins the last to the first.",
    plot: buildRxPlot({
      characteristic: quadrilateral(0.3, 0.05, 0.12, 75),
      orientations: ["asEntered"],
      options: [OPTION_1A, OPTION_1C],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "polygon",
    title: "Relay 21P, Unit 3: polygon",
    description: "Six corners in the order entered, the first repeated at the end. No MTA line, and no factor to relay ohms in the data.",
    plot: buildRxPlot({
      characteristic: polygon([
        { r: -0.04, x: -0.03 },
        { r: 0.1, x: -0.03 },
        { r: 0.19, x: 0.12 },
        { r: 0.13, x: 0.3 },
        { r: 0.02, x: 0.34 },
        { r: -0.08, x: 0.2 },
      ]),
      orientations: ["asEntered"],
      options: [OPTION_1A, OPTION_1B],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: null,
    }),
  },
  {
    name: "mho-with-blinders",
    title: "Relay 21P, Unit 1: mho with blinders",
    description: "Only the part of the circle between the blinders is operating region. The blinders have no end and leave the fitted view.",
    plot: buildRxPlot({
      characteristic: WIDE_MHO,
      operatingRegion: [circleBetweenBlinders(WIDE_MHO.circle, BLINDERS)],
      blinders: BLINDERS,
      orientations: ["asEntered"],
      options: THREE_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "mho-with-load-encroachment",
    title: "Relay 21P, Unit 1: mho with load encroachment",
    description: "The load region beyond 0.11 ohm between -30 and 45 degrees is removed; the load angles of the options lie above it.",
    plot: buildRxPlot({
      characteristic: WIDE_MHO,
      operatingRegion: [circleWithoutLoadRegion(WIDE_MHO.circle, LOAD_ARC)],
      loadRegion: LOAD_ARC,
      orientations: ["asEntered"],
      options: THREE_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "quadrilateral-with-blinders",
    title: "Relay 21P, Unit 3: quadrilateral with blinders",
    description: "Straight edges cut by straight lines: every line of the operating region is given by its end points.",
    plot: buildRxPlot({
      characteristic: quadrilateral(0.34, 0.06, 0.2, 75),
      operatingRegion: [straightBetweenBlinders(quadrilateral(0.34, 0.06, 0.2, 75).outline, { r: 0.11, angleDeg: 82 })],
      blinders: { r: 0.11, angleDeg: 82 },
      orientations: ["asEntered"],
      options: [OPTION_1A, OPTION_1C],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "region-in-two-parts",
    title: "Relay 21S, GSU T1: operating region in two parts",
    description:
      "High-voltage side: some hundred ohms primary, 0.133 relay ohms per primary ohm. The load region cuts the shape through; the operating region is two closed lines.",
    plot: buildRxPlot({
      characteristic: SLAB,
      operatingRegion: SLAB_PARTS,
      loadRegion: SLAB_LOAD,
      orientations: ["asEntered"],
      options: [
        { option: "14a", zLim: 96.4, angleDeg: 16.3 },
        { option: "14b", zLim: 131.5, angleDeg: 31.2 },
      ],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_HIGH_SIDE,
    }),
  },
  {
    name: "empty-operating-region",
    title: "Relay 21P, Unit 4: operating region not drawn",
    description:
      "A region narrower than the resolution of the outline is not drawn: the data hold no operating region although the element operates at a load point.",
    plot: buildRxPlot({
      characteristic: polygon([
        { r: 0, x: 0 },
        { r: 0.1702, x: 0.2797 },
        { r: 0.1701, x: 0.2799 },
      ]),
      operatingRegion: [],
      blinders: { r: 0.0002, angleDeg: 58.7 },
      orientations: ["asEntered"],
      options: [OPTION_1A],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
      operatesAt: ["1a/all-in-service"],
    }),
  },
  {
    name: "reversed",
    title: "Relay 21G, Unit 1: tested reversed",
    description: "Directional toward the generating units: every point of the characteristic is turned by 180 degrees. Limits and load points are not.",
    plot: buildRxPlot({
      characteristic: OFFSET_MHO,
      orientations: ["reversed"],
      options: THREE_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "both-orientations",
    title: "Relay 21N, Unit 1: tested in both orientations",
    description: "No direction stated: the characteristic with its blinders is drawn as entered and reversed.",
    plot: buildRxPlot({
      characteristic: WIDE_MHO,
      operatingRegion: [circleBetweenBlinders(WIDE_MHO.circle, BLINDERS)],
      blinders: BLINDERS,
      orientations: ["asEntered", "reversed"],
      options: THREE_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "delta-ct-turned",
    title: "Relay 21D, Unit 2: turned by a delta CT conversion",
    description: "A mho through the origin, drawn turned by 30 degrees as it is tested.",
    plot: buildRxPlot({
      characteristic: mho(0.3, 0, 85),
      orientations: ["asEntered"],
      deltaCtAngleDeg: 30,
      options: [OPTION_1A, OPTION_1B],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
  },
  {
    name: "six-options",
    title: "Relay 21P, Unit 1: six options",
    description: "Six limits of similar size, one of them a hybrid pair. The selected option is emphasised, the others are dimmed.",
    plot: buildRxPlot({
      characteristic: OFFSET_MHO,
      orientations: ["asEntered"],
      options: SIX_OPTIONS,
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: AT_GENERATOR,
    }),
    selectedOption: "7b",
  },
  {
    name: "forty-configurations",
    title: "Relay 21P, Unit 1: forty configurations",
    description: "Six options in forty configurations: 240 load points. The mark of the governing configuration of each option is larger.",
    plot: buildRxPlot({
      characteristic: OFFSET_MHO,
      orientations: ["asEntered"],
      options: SIX_OPTIONS,
      configurations: fortyConfigurations(),
      secondaryPerPrimary: AT_GENERATOR,
    }),
    selectedOption: "1a",
  },
  {
    name: "relay-ohms-far-from-one",
    title: "Relay 21S, GSU T1: 0.002 relay ohms per primary ohm",
    description: "A factor to relay ohms far from 1: the drawing is the same in both units, the numbers differ by 500.",
    plot: buildRxPlot({
      characteristic: mho(2400, 300, 82),
      blinders: { r: 900, angleDeg: 82 },
      operatingRegion: [circleBetweenBlinders(mho(2400, 300, 82).circle, { r: 900, angleDeg: 82 })],
      orientations: ["asEntered"],
      options: [
        { option: "14a", zLim: 2150, angleDeg: 36.9 },
        { option: "14b", zLim: 2480, angleDeg: 31.2 },
      ],
      configurations: ONE_CONFIGURATION,
      secondaryPerPrimary: 0.002,
    }),
  },
];

/** Plot data that no element should give, which a plot must still draw without failing. */
export const RX_EDGE_PLOTS: readonly RxTestPlot[] = [
  {
    name: "empty",
    title: "Empty plot data",
    description: "No shape and no load point.",
    plot: { secondaryPerPrimary: null, shapes: [], loadPoints: [] },
  },
  {
    name: "one-point",
    title: "One point",
    description: "A limit given by a single point and one load point: a dot and a mark.",
    plot: {
      secondaryPerPrimary: 25,
      shapes: [shape("limit:1b", "limit", [{ r: 0.1618, x: 0.2623 }], { option: "1b" })],
      loadPoints: [{ option: "1b", configurationId: "g1+g3", r: 0.1618, x: 0.2623, operates: false, governing: true }],
    },
  },
  {
    name: "extreme",
    title: "Values far outside any expected range",
    description: "A circle of a billion ohms beside one of a billionth of an ohm, a point that is not a number, and a shape without points.",
    plot: {
      secondaryPerPrimary: 1e-9,
      shapes: [
        shape("huge", "characteristic", circlePoints({ r: 4e8, x: 9e8 }, 1e9), { closed: true }),
        shape("tiny", "characteristic", circlePoints({ r: 0, x: 1e-9 }, 1e-9), { closed: true }),
        shape("broken", "blinder", [{ r: -2e9, x: -1e9 }, { r: Number.NaN, x: 0 }, { r: 1e9, x: 2e9 }], { openEnded: true }),
        shape("nothing", "limit", [], { option: "1a" }),
      ],
      loadPoints: [
        { option: "1a", configurationId: "far", r: 3e12, x: 1e12, operates: false, governing: false },
        { option: "1a", configurationId: "near", r: 6e8, x: 7e8, operates: true, governing: true },
        { option: "1a", configurationId: "nowhere", r: Number.POSITIVE_INFINITY, x: 0, operates: false, governing: false },
      ],
    },
  },
  {
    name: "on-one-line",
    title: "Everything on the R axis",
    description: "Data without height: the view still has equal scales and room above and below.",
    plot: {
      secondaryPerPrimary: 2,
      shapes: [shape("line", "mtaLine", [{ r: 0, x: 0 }, { r: 5, x: 0 }])],
      loadPoints: [],
    },
  },
];

export const RX_ALL_PLOTS: readonly RxTestPlot[] = [...RX_TEST_PLOTS, ...RX_EDGE_PLOTS];

/** The test plot with this name. */
export function rxTestPlot(name: string): RxTestPlot {
  const found = RX_ALL_PLOTS.find((entry) => entry.name === name);
  if (!found) throw new Error(`no test plot "${name}"`);
  return found;
}
