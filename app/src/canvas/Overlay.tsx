// What is drawn over the diagram in diagram coordinates, above every
// component: the grips at the two ends of the selected wire, and the rings
// that show where the components being dragged would connect.
//
// The grips are here, not in the wire, because a wire lies under the
// components it joins: a press on a component must always take the
// component, and a grip must still be reachable on top of it.
import { useReactFlowStoreApi, ViewportPortal } from "@xyflow/react";
import { XYHandle } from "@xyflow/system";
import { useEffect, type MouseEvent as ReactMouseEvent } from "react";
import type { Edge, PortRef } from "../engine/bindings";
import { indexNodes, type Point } from "../model/geometry";
import { edgeRoute } from "../model/routing";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { registerConnectionCancel } from "./bridge";
import { handleIdOf } from "./derive";

/** The wire whose ends can be dragged: the only thing selected. */
function useGripWire(): Edge | undefined {
  const edgeId = useEditor((state) =>
    state.selection.edges.size === 1 && state.selection.nodes.size === 0 ? [...state.selection.edges][0] : undefined,
  );
  return useEditor((state) => (edgeId ? state.project.edges.find((edge) => edge.id === edgeId) : undefined));
}

/**
 * The two end grips let a wire end be dragged to another terminal. They
 * start React Flow's own connection drag from the end that stays put.
 */
function WireGrips() {
  const edge = useGripWire();
  const route = useEditor((state) => (edge ? edgeRoute(state.project.nodes, edge) : null));
  const reconnecting = useUi((state) => state.reconnecting);
  const stores = useReactFlowStoreApi();
  if (!edge || !route || reconnecting) return null;

  /** Drag one end of the wire; the connection is drawn from the other end. */
  const startReconnect = (end: "from" | "to") => (event: ReactMouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    const fixed: PortRef = end === "from" ? edge.to : edge.from;
    const fixedNode = indexNodes(editor().project.nodes).get(fixed.node);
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
        if (!connection.target || ui().connectCancelled) return;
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
    <div
      className="wire-grip nodrag nopan"
      data-testid={`wire-end-${edge.id}-${end}`}
      style={{ left: point.x, top: point.y }}
      title="Drag to another terminal"
      onMouseDown={startReconnect(end)}
    />
  );

  return (
    <>
      {grip("from", route.from)}
      {grip("to", route.to)}
    </>
  );
}

/** Rings where the components being dragged would be connected if dropped now. */
function SnapPreview() {
  const points = useUi((state) => state.snapPreview);
  return (
    <>
      {points.map((point) => (
        <div
          key={`${point.x},${point.y}`}
          className="snap-ring"
          data-testid="snap-ring"
          style={{ left: point.x, top: point.y }}
        />
      ))}
    </>
  );
}

export function CanvasOverlay() {
  const stores = useReactFlowStoreApi();
  useEffect(() => {
    registerConnectionCancel(() => stores.optionsStore.getState().cancelConnection());
    return () => registerConnectionCancel(null);
  }, [stores]);

  return (
    <ViewportPortal>
      <div className="canvas-overlay">
        <SnapPreview />
        <WireGrips />
      </div>
    </ViewportPortal>
  );
}
