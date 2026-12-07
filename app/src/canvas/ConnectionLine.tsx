// The wire shown while a connection is being dragged. It is routed like a
// finished wire, round the symbols in its way: from the real port position
// (or the nearest point of a bus bar) to the pointer, or to the target port
// once the pointer is over one. What is shown is the wire that would be made.
import type { ConnectionLineComponentProps } from "@xyflow/react";
import type { Side } from "../model/catalog";
import {
  busAnchor,
  indexNodes,
  isBus,
  pathData,
  portAnchor,
  portKindOf,
  wireAnchors,
  type Anchor,
  type Point,
} from "../model/geometry";
import { previewRoute } from "../model/routing";
import { editor } from "../store/editor";
import { ui } from "../store/ui";
import type { ComponentFlowNode } from "./derive";

/** Side from which a wire arriving from `from` reaches the free point `to`. */
function facing(from: Point, to: Point): Side {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  if (Math.abs(dx) > Math.abs(dy)) return dx > 0 ? "left" : "right";
  return dy > 0 ? "top" : "bottom";
}

export function ConnectionLine({
  fromNode,
  fromHandle,
  toX,
  toY,
  toNode,
  toHandle,
  connectionStatus,
}: ConnectionLineComponentProps<ComponentFlowNode>) {
  // Escape abandoned this wire; the drag itself ends with the next pointer event.
  if (ui().connectCancelled) return null;
  const all = editor().project.nodes;
  const nodes = indexNodes(all);
  const source = nodes.get(fromNode.id);
  if (!source) return null;
  const sourcePort = fromHandle.id ?? "";
  const pointer: Point = { x: toX, y: toY };
  const kind = portKindOf(source, sourcePort) ?? "power";

  let start: Anchor | null = null;
  let end: Anchor | null = null;
  let joined = false;
  const target = toNode && toHandle ? nodes.get(toNode.id) : undefined;
  // Over a terminal the wire is either accepted or refused. (React Flow only
  // reports "invalid" near the middle of a handle, which a long bus bar is not.)
  const state = connectionStatus === "valid" ? "valid" : target || connectionStatus === "invalid" ? "invalid" : "open";
  if (target && toHandle && target.id !== source.id) {
    const anchors = wireAnchors(source, sourcePort, target, toHandle.id ?? "");
    if (anchors) {
      start = anchors.from;
      end = anchors.to;
      joined = true;
    }
  }
  if (!start || !end) {
    start = isBus(source) ? busAnchor(source, pointer) : portAnchor(source, sourcePort);
    if (!start) return null;
    end = { ...pointer, side: facing(start, pointer) };
  }

  return (
    <g className={`connection connection-${kind} connection-${state}`} data-testid="connection-line">
      <path className="connection-path" d={pathData(previewRoute(all, start, end, source, joined ? (target ?? null) : null))} />
      <circle className="connection-end" cx={end.x} cy={end.y} r={3} />
    </g>
  );
}
