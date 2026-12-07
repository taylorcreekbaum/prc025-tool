// Access to the canvas viewport from outside React Flow (toolbar, results
// panel, shortcuts). The canvas registers its React Flow instance here when
// it mounts; every function is a no-op until then.
import type { ReactFlowInstance } from "@xyflow/react";
import { catalogEntry, type ComponentType } from "../model/catalog";
import { indexNodes, nodeCenter, snap, type Point } from "../model/geometry";
import { freePosition } from "../model/ops";
import { editor } from "../store/editor";
import type { ComponentFlowNode, WireFlowEdge } from "./derive";

export type FlowInstance = ReactFlowInstance<ComponentFlowNode, WireFlowEdge>;

let flow: FlowInstance | null = null;
let container: HTMLElement | null = null;

export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;
// Margins in screen pixels: the name tags stand beside the symbols, outside
// the boxes React Flow fits, so the sides get more room than top and bottom.
const FIT_OPTIONS = { padding: { x: 120, y: 48 }, maxZoom: 1.25, minZoom: MIN_ZOOM, duration: 0 } as const;

export function registerFlow(instance: FlowInstance | null, element: HTMLElement | null): void {
  flow = instance;
  container = element;
}

export function zoomIn(): void {
  void flow?.zoomIn({ duration: 0 });
}

export function zoomOut(): void {
  void flow?.zoomOut({ duration: 0 });
}

export function zoomToActualSize(): void {
  void flow?.zoomTo(1, { duration: 0 });
}

export function fitToWindow(): void {
  void flow?.fitView(FIT_OPTIONS);
}

/** Back to 100 % with the diagram origin at the top-left corner. */
export function resetView(): void {
  void flow?.setViewport({ x: 0, y: 0, zoom: 1 }, { duration: 0 });
}

/** Screen (client) coordinates to diagram coordinates. */
export function screenToFlow(point: Point): Point {
  return flow ? flow.screenToFlowPosition(point, { snapToGrid: false }) : point;
}

/** Diagram coordinates to screen (client) coordinates. */
export function flowToScreen(point: Point): Point {
  return flow ? flow.flowToScreenPosition(point) : point;
}

export function currentZoom(): number {
  return flow ? flow.getZoom() : 1;
}

/** Diagram point at the middle of the visible canvas. */
export function viewportCenter(): Point {
  if (!flow || !container) return { x: 0, y: 0 };
  const rect = container.getBoundingClientRect();
  return screenToFlow({ x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });
}

/** Bring a component to the middle of the canvas (zoom unchanged). */
export function revealNode(nodeId: string): void {
  const node = indexNodes(editor().project.nodes).get(nodeId);
  if (!node || !flow) return;
  const center = nodeCenter(node);
  void flow.setCenter(center.x, center.y, { zoom: flow.getZoom(), duration: 0 });
}

/**
 * Place a new component in the middle of the visible canvas (keyboard
 * placement). Repeated placements step aside instead of stacking.
 */
export function placeAtViewportCenter(type: ComponentType): string | null {
  const center = viewportCenter();
  const size = catalogEntry(type).size;
  const corner = freePosition(editor().project, { x: snap(center.x - size.w / 2), y: snap(center.y - size.h / 2) });
  return editor().place(type, { x: corner.x + size.w / 2, y: corner.y + size.h / 2 });
}

/** Give keyboard focus to the canvas (after a menu or dialog closes). */
export function focusCanvas(): void {
  container?.focus({ preventScroll: true });
}
