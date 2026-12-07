// Access to the canvas viewport from outside React Flow (toolbar, results
// panel, shortcuts). The canvas registers its React Flow instance here when
// it mounts; every function is a no-op until then.
import type { ReactFlowInstance } from "@xyflow/react";
import { catalogEntry, type ComponentType } from "../model/catalog";
import { indexNodes, nodeCenter, nodeSize, snap, type Point } from "../model/geometry";
import { freePosition } from "../model/ops";
import { editor, type PlaceResult } from "../store/editor";
import { ui } from "../store/ui";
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

/**
 * 100 %, about the middle of the canvas. The offset is set to whole pixels:
 * at 100 % a fractional offset would draw every one-pixel line across two
 * pixels, and the diagram would look soft exactly where it should be crisp.
 */
export function zoomToActualSize(): void {
  if (!flow || !container) return;
  const { x, y, zoom } = flow.getViewport();
  const rect = container.getBoundingClientRect();
  const cx = rect.width / 2;
  const cy = rect.height / 2;
  void flow.setViewport(
    { x: Math.round(cx - (cx - x) / zoom), y: Math.round(cy - (cy - y) / zoom), zoom: 1 },
    { duration: 0 },
  );
}

/** A zoom this close to 100 % is taken to mean 100 %. */
export const ZOOM_SNAP = 0.02;

/**
 * The viewport to settle on after the user has panned or zoomed: whole-pixel
 * offsets, and exactly 100 % when the zoom is within `ZOOM_SNAP` of it.
 * Returns `null` when the viewport is already settled.
 */
export function settledViewport(viewport: { x: number; y: number; zoom: number }): {
  x: number;
  y: number;
  zoom: number;
} | null {
  const zoom = Math.abs(viewport.zoom - 1) < ZOOM_SNAP ? 1 : viewport.zoom;
  const x = Math.round(viewport.x);
  const y = Math.round(viewport.y);
  if (zoom === viewport.zoom && x === viewport.x && y === viewport.y) return null;
  return { x, y, zoom };
}

/** Apply `settledViewport` to the canvas (after a pan or zoom has ended). */
export function settleViewport(): void {
  if (!flow) return;
  const settled = settledViewport(flow.getViewport());
  if (settled) void flow.setViewport(settled, { duration: 0 });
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

/** Bring a component into view when it is not fully on screen (keyboard selection). */
export function ensureVisible(nodeId: string): void {
  const node = indexNodes(editor().project.nodes).get(nodeId);
  if (!node || !flow || !container) return;
  const size = nodeSize(node);
  const rect = container.getBoundingClientRect();
  const topLeft = flowToScreen({ x: node.x, y: node.y });
  const bottomRight = flowToScreen({ x: node.x + size.w, y: node.y + size.h });
  const margin = 24;
  // The list of keys lies over the top of the canvas while it is shown: under it is not in view.
  const keys = container.querySelector(".canvas-keys");
  const top = keys ? Math.max(margin, keys.getBoundingClientRect().bottom - rect.top + 8) : margin;
  const visible =
    topLeft.x >= rect.left + margin &&
    topLeft.y >= rect.top + top &&
    bottomRight.x <= rect.right - margin &&
    bottomRight.y <= rect.bottom - margin;
  // A component larger than the canvas (a long bus) is shown by its middle.
  if (!visible) revealNode(nodeId);
}

// --- wire being drawn -----------------------------------------------------------

let cancelConnection: (() => void) | null = null;

/** The canvas registers how to drop the wire that is being drawn (see canvas/Overlay.tsx). */
export function registerConnectionCancel(cancel: (() => void) | null): void {
  cancelConnection = cancel;
}

/**
 * Abandon the wire that is being drawn or moved to another terminal (Escape).
 * Returns false when no wire is being drawn.
 */
export function cancelConnectionDrag(): boolean {
  if (!ui().connecting || !cancelConnection) return false;
  // The drag itself only ends with the next pointer event; until then
  // nothing it reports may be taken for a connection.
  ui().setConnectCancelled(true);
  ui().setConnecting(null);
  ui().setReconnecting(null);
  cancelConnection();
  return true;
}

/**
 * Place a new component in the middle of the visible canvas (keyboard
 * placement). Repeated placements step aside instead of stacking.
 */
export function placeAtViewportCenter(type: ComponentType): PlaceResult | null {
  const center = viewportCenter();
  const size = catalogEntry(type).size;
  const corner = freePosition(editor().project, { x: snap(center.x - size.w / 2), y: snap(center.y - size.h / 2) });
  return placeAt(type, { x: corner.x + size.w / 2, y: corner.y + size.h / 2 });
}

/** Place a new component at a diagram point and say so when it could not go where it was aimed. */
export function placeAt(type: ComponentType, pointer: Point): PlaceResult | null {
  const placed = editor().place(type, pointer);
  if (placed?.notice) ui().notify(placed.notice, "error");
  return placed;
}

/** Give keyboard focus to the canvas (after a menu or dialog closes). */
export function focusCanvas(): void {
  container?.focus({ preventScroll: true });
}
