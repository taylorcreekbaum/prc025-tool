// How the state of an R-X diagram changes: zoom, pan, fit, the layers the
// legend switches, the point the readout is on. Pure functions of the
// layout on the screen; the component (RxDiagram.tsx) only keeps the state.
import type { RxPlot } from "../../engine/bindings";
import { nearestTarget, type HitTarget } from "../common/hit";
import type { ScreenPoint } from "../common/path";
import { reduceView, span, type View } from "../common/view";
import { place, pointOf, sameRef, stepStop, type RxLayer, type RxLayout, type RxPointRef } from "./model";

/** The point of the plane under a place of the plot area, primary ohms. */
function spaceAt(layout: RxLayout, at: ScreenPoint) {
  return { x: layout.x.toValue(at.x), y: layout.y.toValue(at.y) };
}

/** The view after a zoom by `factor` about a place of the plot area, or about its middle. `null` is the fitted view. */
export function zoomedView(layout: RxLayout, factor: number, at: ScreenPoint | null): View | null {
  return reduceView(layout.view, layout.fit, at ? { type: "zoom", factor, at: spaceAt(layout, at) } : { type: "zoom", factor });
}

/** The view after its content was dragged by this many pixels: what was under the pointer stays under it. */
export function draggedView(layout: RxLayout, dx: number, dy: number): View | null {
  const from = spaceAt(layout, { x: 0, y: 0 });
  const to = spaceAt(layout, { x: dx, y: dy });
  return reduceView(layout.view, layout.fit, { type: "pan", dx: from.x - to.x, dy: from.y - to.y });
}

/** The view moved by a share of its width to the right and of its height upward. */
export function movedView(layout: RxLayout, x: number, y: number): View | null {
  return reduceView(layout.view, layout.fit, { type: "pan", dx: x * span(layout.view.x), dy: y * span(layout.view.y) });
}

/** The set of hidden layers with this layer switched. */
export function toggledLayer(hidden: ReadonlySet<RxLayer>, layer: RxLayer): ReadonlySet<RxLayer> {
  const next = new Set(hidden);
  if (!next.delete(layer)) next.add(layer);
  return next;
}

/** The point under the pointer: the nearest point that is drawn, or none within reach. The same reference as before where nothing changed. */
export function hoveredRef(targets: readonly HitTarget<RxPointRef>[], at: ScreenPoint | null, previous: RxPointRef | null): RxPointRef | null {
  const hit = at ? nearestTarget(targets, at.x, at.y) : null;
  const next = hit ? hit.target.ref : null;
  return sameRef(next, previous) ? previous : next;
}

export interface Stepped {
  readonly active: RxPointRef | null;
  /** The view that shows the point: the view as it was when the point is in it, otherwise one with the point in its middle. */
  readonly view: View | null;
}

/** A step of the keys: the readout moves to the next stop, and the view follows when that point is outside it. */
export function steppedTo(
  plot: RxPlot,
  layout: RxLayout,
  view: View | null,
  stops: readonly RxPointRef[],
  active: RxPointRef | null,
  by: 1 | -1,
  unit: "point" | "item",
): Stepped {
  const next = stepStop(stops, active, by, unit);
  const point = next ? pointOf(plot, next) : null;
  if (!next || !point) return { active: null, view };
  const at = place(layout, point);
  const visible = at.x >= 0 && at.x <= layout.rect.width && at.y >= 0 && at.y <= layout.rect.height;
  if (visible) return { active: next, view };
  return { active: next, view: reduceView(layout.view, layout.fit, { type: "center", at: { x: point.r, y: point.x } }) };
}
