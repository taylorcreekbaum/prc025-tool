// A wire. Its geometry comes straight from the project (the two nodes it
// joins), with the same routing the store uses for hit tests, so a wire is
// redrawn only when one of its own ends moves.
//
// The two end grips let a wire end be dragged to another port. They start
// React Flow's own connection drag from the end that stays put.
import { useReactFlowStoreApi, type EdgeProps } from "@xyflow/react";
import { XYHandle } from "@xyflow/system";
import { memo, type MouseEvent as ReactMouseEvent } from "react";
import type { PortRef } from "../engine/bindings";
import { indexNodes, pathData, routeWire, wireAnchors, type Point } from "../model/geometry";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { handleIdOf, type WireFlowEdge } from "./derive";

/** Radius of the wire end grips, diagram units. */
const GRIP_RADIUS = 5;

function WireEdgeInner({ id, data, selected }: EdgeProps<WireFlowEdge>) {
  const edge = data?.edge;
  const from = useEditor((state) => (edge ? indexNodes(state.project.nodes).get(edge.from.node) : undefined));
  const to = useEditor((state) => (edge ? indexNodes(state.project.nodes).get(edge.to.node) : undefined));
  const reconnecting = useUi((state) => state.reconnecting === id);
  const stores = useReactFlowStoreApi();

  if (!edge || !from || !to) return null;
  const anchors = wireAnchors(from, edge.from.port, to, edge.to.port);
  if (!anchors) return null;
  const points = routeWire(anchors.from, anchors.to);
  const d = pathData(points);

  /** Drag one end of the wire; the connection is drawn from the other end. */
  const startReconnect = (end: "from" | "to") => (event: ReactMouseEvent<SVGCircleElement>) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    const fixed: PortRef = end === "from" ? edge.to : edge.from;
    const fixedNode = end === "from" ? to : from;
    const fixedHandle = handleIdOf(fixedNode, fixed.port);
    const options = stores.optionsStore.getState();
    const { nodeLookup } = stores.nodesStore.getState();
    XYHandle.onPointerDown(event.nativeEvent, {
      autoPanOnConnect: options.autoPanOnConnect,
      connectionMode: options.connectionMode,
      connectionRadius: options.connectionRadius,
      domNode: options.domNode,
      handleId: fixedHandle,
      nodeId: fixed.node,
      nodeLookup,
      isTarget: false,
      edgeUpdaterType: "source",
      lib: "react",
      flowId: options.rfId,
      cancelConnection: options.cancelConnection,
      panBy: options.panBy,
      isValidConnection: (connection) => stores.optionsStore.getState().isValidConnection?.(connection) ?? true,
      onConnect: (connection) => {
        // The fixed end is the source of the drag; the other end is the new port.
        if (!connection.target) return;
        const message = editor().reconnect(edge.id, end, {
          node: connection.target,
          port: connection.targetHandle ?? "",
        });
        if (message) ui().notify(message, "error");
      },
      onConnectStart: (startEvent, params) => {
        ui().setReconnecting(edge.id);
        options.onConnectStart?.(startEvent, params);
      },
      onConnectEnd: (...args) => stores.optionsStore.getState().onConnectEnd?.(...args),
      onReconnectEnd: () => ui().setReconnecting(null),
      updateConnection: options.updateConnection,
      getTransform: () => stores.viewportStore.getState().transform,
      getFromHandle: () => stores.connectionStore.getState().connection.fromHandle,
      dragThreshold: options.connectionDragThreshold,
      handleDomNode: event.currentTarget,
    });
  };

  const grip = (end: "from" | "to", point: Point) => (
    <circle
      className="wire-grip nodrag nopan"
      data-testid={`wire-end-${id}-${end}`}
      cx={point.x}
      cy={point.y}
      r={GRIP_RADIUS}
      onMouseDown={startReconnect(end)}
    >
      <title>Drag to another terminal</title>
    </circle>
  );

  return (
    <g
      className={`wire wire-${edge.kind}${selected ? " is-selected" : ""}${reconnecting ? " is-reconnecting" : ""}`}
      data-testid={`wire-${id}`}
      data-kind={edge.kind}
      data-from={`${edge.from.node}:${edge.from.port}`}
      data-to={`${edge.to.node}:${edge.to.port}`}
      data-selected={selected ? "true" : "false"}
    >
      <path className="wire-path" d={d} />
      <path className="wire-hit react-flow__edge-interaction" d={d} />
      {selected && !reconnecting && (
        <>
          {grip("from", anchors.from)}
          {grip("to", anchors.to)}
        </>
      )}
    </g>
  );
}

export const WireEdge = memo(WireEdgeInner);
