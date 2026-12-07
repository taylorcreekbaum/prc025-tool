// A component on the canvas: symbol, connection handles, name tag with the
// summary lines, and the status marker from the latest evaluation.
import { Handle, type NodeProps } from "@xyflow/react";
import { memo, useRef, type PointerEvent as ReactPointerEvent } from "react";
import type { Node } from "../engine/bindings";
import { BUS_MIN_LENGTH, BUS_ZONE, summaryLines } from "../model/catalog";
import { busLength, labelSide, nodePorts, nodeSize, normalizeRotation, snap } from "../model/geometry";
import { STATUS_LABELS, type NodeStatus } from "../model/status";
import { editor } from "../store/editor";
import { screenToFlow } from "./bridge";
import { BUS_HALO, sidePosition, type ComponentFlowNode } from "./derive";
import { ComponentSymbol } from "./symbols";

function StatusMarker({ status }: { status: NodeStatus }) {
  return (
    <div className="cnode-markers" title={status.title} data-testid="node-status">
      {status.worst && (
        <span
          className={`marker marker-status marker-${status.worst}`}
          data-status={status.worst}
          aria-label={STATUS_LABELS[status.worst]}
          role="img"
        />
      )}
      {status.severity && (
        <span
          className={`marker marker-diagnostic marker-${status.severity}`}
          data-severity={status.severity}
          aria-label={
            status.severity === "error"
              ? `${status.errors} error${status.errors === 1 ? "" : "s"}`
              : `${status.warnings} warning${status.warnings === 1 ? "" : "s"}`
          }
          role="img"
        >
          !
        </span>
      )}
    </div>
  );
}

interface ResizeState {
  end: "start" | "end";
  /** Fixed end of the bar along its axis. */
  anchor: number;
  x: number;
  y: number;
  horizontal: boolean;
}

/** Connection zone, drag body and the two length grips of a bus. */
function BusParts({ node }: { node: Node }) {
  const size = nodeSize(node);
  const horizontal = size.w >= size.h;
  const resize = useRef<ResizeState | null>(null);

  const begin = (end: "start" | "end") => (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    const length = busLength(node);
    const origin = horizontal ? node.x : node.y;
    resize.current = {
      end,
      anchor: end === "start" ? origin + length : origin,
      x: node.x,
      y: node.y,
      horizontal,
    };
    editor().setSelection([node.id], []);
    editor().beginGesture();
  };

  const move = (event: ReactPointerEvent<HTMLDivElement>) => {
    const state = resize.current;
    if (!state) return;
    const point = screenToFlow({ x: event.clientX, y: event.clientY });
    const along = snap(state.horizontal ? point.x : point.y);
    let start: number;
    let length: number;
    if (state.end === "end") {
      start = state.anchor;
      length = Math.max(BUS_MIN_LENGTH, along - state.anchor);
    } else {
      start = Math.min(along, state.anchor - BUS_MIN_LENGTH);
      length = state.anchor - start;
    }
    editor().resizeBus(node.id, {
      x: state.horizontal ? start : state.x,
      y: state.horizontal ? state.y : start,
      size: length,
    });
  };

  const finish = (cancelled: boolean) => (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!resize.current) return;
    resize.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    if (cancelled) editor().cancelGesture();
    else editor().endGesture();
  };

  const grip = (end: "start" | "end") => (
    <div
      className={`bus-grip bus-grip-${end} nodrag nopan`}
      data-testid={`bus-grip-${node.id}-${end}`}
      title="Drag to change the bus length"
      onPointerDown={begin(end)}
      onPointerMove={move}
      onPointerUp={finish(false)}
      onPointerCancel={finish(true)}
    />
  );

  return (
    <>
      <Handle
        id={BUS_ZONE}
        type="source"
        position={sidePosition("top")}
        className="port port-bus port-power"
        data-testid={`handle-${node.id}-${BUS_ZONE}`}
        data-kind="power"
        aria-label={`${node.name}: bus connection zone`}
        style={
          horizontal
            ? { left: 0, top: -BUS_HALO, width: size.w, height: size.h + 2 * BUS_HALO }
            : { left: -BUS_HALO, top: 0, width: size.w + 2 * BUS_HALO, height: size.h }
        }
      />
      <div className="bus-body" />
      {grip("start")}
      {grip("end")}
    </>
  );
}

function ComponentNodeInner({ id, data, selected }: NodeProps<ComponentFlowNode>) {
  const { node, status, connected } = data;
  const type = node.component.type;
  const rotation = normalizeRotation(node.rotation);
  const size = nodeSize(node);
  const bus = type === "bus";
  const vertical = size.h > size.w;
  const summary = summaryLines(node.component);
  const wired = connected === "" ? [] : connected.split(",");

  return (
    <div
      className={`cnode${bus ? " cnode-bus" : ""}${bus && vertical ? " cnode-bus-vertical" : ""}${selected ? " is-selected" : ""}`}
      data-testid={`node-${id}`}
      data-kind={type}
      data-name={node.name}
      data-rotation={rotation}
      data-selected={selected ? "true" : "false"}
      style={{ width: size.w, height: size.h }}
      title={node.notes.trim() === "" ? undefined : node.notes}
    >
      <ComponentSymbol component={node.component} rotation={rotation} length={bus ? busLength(node) : undefined} />
      {bus ? (
        <BusParts node={node} />
      ) : (
        nodePorts(node).map((port) => (
          <Handle
            key={port.id}
            id={port.id}
            type="source"
            position={sidePosition(port.side)}
            className={`port port-${port.kind}${wired.includes(port.id) ? " is-wired" : ""}`}
            data-testid={`handle-${id}-${port.id}`}
            data-kind={port.kind}
            aria-label={`${node.name}: ${port.label}`}
            title={port.label}
            style={{ left: port.x, top: port.y }}
          />
        ))
      )}
      <div className={`cnode-label cnode-label-${labelSide(node)}`}>
        <div className="cnode-name">{node.name}</div>
        {summary.map((line, index) => (
          <div className="cnode-summary" key={index}>
            {line}
          </div>
        ))}
      </div>
      {status && <StatusMarker status={status} />}
    </div>
  );
}

export const ComponentNode = memo(ComponentNodeInner);
