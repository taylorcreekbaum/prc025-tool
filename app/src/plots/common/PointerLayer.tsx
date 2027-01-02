// The pointer on a plot: hover reads the nearest point, the wheel zooms
// about the pointer, a drag moves the view, a double click fits it. The
// layer is a transparent rectangle over the plot area; it reports what the
// pointer does in pixels of the plot area and leaves the meaning to the
// plot. Every action has a key as well (keys.ts).
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { ZOOM_STEP } from "./keys";
import type { PlotRect } from "./layout";
import { px, type ScreenPoint } from "./path";

export interface PointerLayerProps {
  readonly rect: PlotRect;
  /** The pointer is at this place of the plot area, or has left it (`null`). */
  onHover(at: ScreenPoint | null): void;
  /** Magnify by `factor` about this place. */
  onZoom(factor: number, at: ScreenPoint): void;
  /** The view was dragged by this many pixels. */
  onPan(dx: number, dy: number): void;
  onFit(): void;
}

/** A drag begins after the pointer has moved this far, so that a click stays a click. */
const DRAG_THRESHOLD = 3;

/** Magnification of a wheel movement of `deltaY`: one notch of a mouse wheel is one step, a touch pad gives many small ones. */
export function wheelFactor(deltaY: number, deltaMode: number): number {
  if (!Number.isFinite(deltaY) || deltaY === 0) return 1;
  const pixels = deltaMode === 1 ? deltaY * 33 : deltaMode === 2 ? deltaY * 400 : deltaY;
  const notches = Math.max(-3, Math.min(3, pixels / 100));
  return ZOOM_STEP ** -notches;
}

export function PointerLayer({ rect, onHover, onZoom, onPan, onFit }: PointerLayerProps): ReactNode {
  const element = useRef<SVGRectElement>(null);
  const drag = useRef<{ id: number; x: number; y: number; moved: boolean } | null>(null);
  const [dragging, setDragging] = useState(false);
  // The wheel listener is added once; it reads the newest callback from here.
  const zoom = useRef(onZoom);
  zoom.current = onZoom;

  /** Place of the pointer in pixels of the plot area. */
  const local = (clientX: number, clientY: number): ScreenPoint | null => {
    const box = element.current?.getBoundingClientRect();
    if (!box || box.width === 0 || box.height === 0) return null;
    return {
      x: ((clientX - box.left) / box.width) * rect.width,
      y: ((clientY - box.top) / box.height) * rect.height,
    };
  };
  const place = useRef(local);
  place.current = local;

  // React listens to the wheel passively; a plot has to keep the page from
  // scrolling while it zooms, so the listener is its own.
  useEffect(() => {
    const node = element.current;
    if (!node) return undefined;
    const onWheel = (event: WheelEvent) => {
      const at = place.current(event.clientX, event.clientY);
      if (!at) return;
      event.preventDefault();
      zoom.current(wheelFactor(event.deltaY, event.deltaMode), at);
    };
    node.addEventListener("wheel", onWheel, { passive: false });
    return () => node.removeEventListener("wheel", onWheel);
  }, []);

  const onPointerDown = (event: ReactPointerEvent<SVGRectElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { id: event.pointerId, x: event.clientX, y: event.clientY, moved: false };
  };
  const onPointerMove = (event: ReactPointerEvent<SVGRectElement>) => {
    const held = drag.current;
    if (!held || held.id !== event.pointerId) {
      onHover(local(event.clientX, event.clientY));
      return;
    }
    const dx = event.clientX - held.x;
    const dy = event.clientY - held.y;
    if (!held.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
    if (!held.moved) {
      held.moved = true;
      setDragging(true);
      onHover(null);
    }
    held.x = event.clientX;
    held.y = event.clientY;
    const box = event.currentTarget.getBoundingClientRect();
    const scaleX = box.width > 0 ? rect.width / box.width : 1;
    const scaleY = box.height > 0 ? rect.height / box.height : 1;
    onPan(dx * scaleX, dy * scaleY);
  };
  const onPointerUp = (event: ReactPointerEvent<SVGRectElement>) => {
    if (drag.current?.id !== event.pointerId) return;
    drag.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  };

  return (
    <rect
      ref={element}
      className={dragging ? "plot-pointer is-dragging" : "plot-pointer"}
      x={px(rect.x)}
      y={px(rect.y)}
      width={px(rect.width)}
      height={px(rect.height)}
      data-testid="plot-pointer"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onPointerLeave={() => {
        if (!drag.current) onHover(null);
      }}
      onDoubleClick={onFit}
    />
  );
}
