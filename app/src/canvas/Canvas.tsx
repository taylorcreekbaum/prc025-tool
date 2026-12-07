// The one-line diagram canvas. React Flow renders nodes and edges derived
// from the project; every change it reports is turned into a store action,
// so the project stays the only copy of the diagram.
import {
  Background,
  BackgroundVariant,
  ConnectionMode,
  MiniMap,
  ReactFlow,
  SelectionMode,
  type Connection,
  type EdgeChangeset,
  type NodeChangeset,
  type OnConnectEnd,
  type OnConnectStart,
  type OnNodeDrag,
  type Viewport,
} from "@xyflow/react";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent as ReactDragEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";
import { catalogEntry, isComponentType, type ComponentType } from "../model/catalog";
import { GRID, indexNodes, portKindOf, snap, type Point } from "../model/geometry";
import { checkConnection } from "../model/rules";
import { buildStatusMap } from "../model/status";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { ComponentNode } from "./ComponentNode";
import { ConnectionLine } from "./ConnectionLine";
import { WireEdge } from "./WireEdge";
import {
  currentZoom,
  flowToScreen,
  MAX_ZOOM,
  MIN_ZOOM,
  registerFlow,
  screenToFlow,
  type FlowInstance,
} from "./bridge";
import { createEdgeDeriver, createNodeDeriver, type ComponentFlowNode, type WireFlowEdge } from "./derive";
import { ComponentSymbol } from "./symbols";

/** Drag-and-drop data type carrying the component type from the palette. */
export const PALETTE_DRAG_TYPE = "application/x-prc025-component";

const NODE_TYPES = { component: ComponentNode };
const EDGE_TYPES = { wire: WireEdge };
const PAN_BUTTONS = [1];
const MULTI_SELECT_KEYS = ["Shift", "Control", "Meta"];
const PRO_OPTIONS = { hideAttribution: true };
const DEFAULT_VIEWPORT: Viewport = { x: 0, y: 0, zoom: 1 };

// --- React Flow -> store ------------------------------------------------------

function onNodesChange(changes: NodeChangeset<ComponentFlowNode>): void {
  const positions = new Map<string, Point>();
  const selections: Array<{ id: string; selected: boolean }> = [];
  for (const change of changes) {
    if (change.type === "position") {
      // React Flow reports the free position; the grid is applied here, so a
      // component follows the pointer to the nearest grid point.
      if (change.position) positions.set(change.id, { x: snap(change.position.x), y: snap(change.position.y) });
    } else if (change.type === "select") {
      selections.push({ id: change.id, selected: change.selected });
    }
  }
  if (selections.length > 0) editor().changeSelection("nodes", selections);
  if (positions.size > 0) editor().moveTo(positions);
}

function onEdgesChange(changes: EdgeChangeset<WireFlowEdge>): void {
  const selections: Array<{ id: string; selected: boolean }> = [];
  for (const change of changes) {
    if (change.type === "select") selections.push({ id: change.id, selected: change.selected });
  }
  if (selections.length > 0) editor().changeSelection("edges", selections);
}

const onNodeDragStart: OnNodeDrag<ComponentFlowNode> = () => {
  ui().closeContextMenu();
  editor().beginGesture();
};

const onNodeDragStop: OnNodeDrag<ComponentFlowNode> = (_event, node, nodes) => {
  const moved = new Set(nodes.map((dragged) => dragged.id));
  moved.add(node.id);
  editor().endMove(moved);
};

function isValidConnection(connection: Connection | WireFlowEdge): boolean {
  if (!connection.source || !connection.target) return false;
  return checkConnection(
    editor().project,
    { node: connection.source, port: connection.sourceHandle ?? "" },
    { node: connection.target, port: connection.targetHandle ?? "" },
    ui().reconnecting ?? undefined,
  ).ok;
}

function onConnect(connection: Connection): void {
  const message = editor().connect(
    { node: connection.source, port: connection.sourceHandle ?? "" },
    { node: connection.target, port: connection.targetHandle ?? "" },
  );
  if (message) ui().notify(message, "error");
}

const onConnectStart: OnConnectStart = (_event, params) => {
  ui().closeContextMenu();
  const node = params.nodeId ? indexNodes(editor().project.nodes).get(params.nodeId) : undefined;
  ui().setConnecting(node && params.handleId ? (portKindOf(node, params.handleId) ?? "power") : "power");
};

const onConnectEnd: OnConnectEnd = (_event, state) => {
  ui().setConnecting(null);
  // Released over a terminal that the rules refuse: say why.
  if (state.fromNode && state.fromHandle && state.toHandle && state.isValid !== true) {
    const check = checkConnection(
      editor().project,
      { node: state.fromNode.id, port: state.fromHandle.id ?? "" },
      { node: state.toHandle.nodeId, port: state.toHandle.id ?? "" },
      ui().reconnecting ?? undefined,
    );
    if (!check.ok) ui().notify(check.reason, "error");
  }
};

function onMove(_event: unknown, viewport: Viewport): void {
  ui().setZoom(viewport.zoom);
}

function openNodeDialog(_event: ReactMouseEvent, node: ComponentFlowNode): void {
  ui().openDialog({ kind: "component", nodeId: node.id });
}

function onNodeContextMenu(event: ReactMouseEvent, node: ComponentFlowNode): void {
  event.preventDefault();
  if (!editor().selection.nodes.has(node.id)) editor().setSelection([node.id], []);
  const point = { x: event.clientX, y: event.clientY };
  ui().openContextMenu({ ...point, flow: screenToFlow(point), target: { kind: "node", id: node.id } });
}

function onEdgeContextMenu(event: ReactMouseEvent, edge: WireFlowEdge): void {
  event.preventDefault();
  if (!editor().selection.edges.has(edge.id)) editor().setSelection([], [edge.id]);
  const point = { x: event.clientX, y: event.clientY };
  ui().openContextMenu({ ...point, flow: screenToFlow(point), target: { kind: "edge", id: edge.id } });
}

function onPaneContextMenu(event: ReactMouseEvent | MouseEvent): void {
  event.preventDefault();
  const point = { x: event.clientX, y: event.clientY };
  ui().openContextMenu({ ...point, flow: screenToFlow(point), target: { kind: "pane" } });
}

function onPaneClick(): void {
  ui().closeContextMenu();
}

// --- click-to-place -----------------------------------------------------------

/**
 * Covers the canvas while a palette item is armed: shows the symbol under the
 * pointer on the grid, places it on click. Shift+click keeps the tool armed.
 */
function PlacementLayer({ type }: { type: ComponentType }) {
  const template = useEditor((state) => state.defaults.find((component) => component.type === type));
  const layer = useRef<HTMLDivElement>(null);
  const [ghost, setGhost] = useState<{ left: number; top: number; zoom: number } | null>(null);
  const size = catalogEntry(type).size;

  const track = (event: ReactMouseEvent<HTMLDivElement>) => {
    const rect = layer.current?.getBoundingClientRect();
    if (!rect) return;
    const pointer = screenToFlow({ x: event.clientX, y: event.clientY });
    const corner = flowToScreen({ x: snap(pointer.x - size.w / 2), y: snap(pointer.y - size.h / 2) });
    setGhost({ left: corner.x - rect.left, top: corner.y - rect.top, zoom: currentZoom() });
  };

  return (
    <div
      ref={layer}
      className="placement-layer"
      data-testid="placement-layer"
      onMouseMove={track}
      onMouseLeave={() => setGhost(null)}
      onClick={(event) => {
        editor().place(type, screenToFlow({ x: event.clientX, y: event.clientY }));
        if (!event.shiftKey) ui().setPlacing(null);
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        ui().setPlacing(null);
      }}
    >
      {ghost && template && (
        <div
          className="placement-ghost"
          style={{ left: ghost.left, top: ghost.top, transform: `scale(${ghost.zoom})` }}
        >
          <ComponentSymbol component={template} />
        </div>
      )}
      <div className="placement-hint" role="status">
        Click to place the {catalogEntry(type).label.toLowerCase()}. Press Esc to cancel.
      </div>
    </div>
  );
}

// --- canvas -------------------------------------------------------------------

export function Canvas() {
  const project = useEditor((state) => state.project);
  const selection = useEditor((state) => state.selection);
  const evaluation = useEditor((state) => state.evaluation);
  const theme = useUi((state) => state.theme);
  const minimap = useUi((state) => state.minimap);
  const connecting = useUi((state) => state.connecting);
  const placing = useUi((state) => state.placing);
  const container = useRef<HTMLDivElement>(null);

  const deriveNodes = useMemo(createNodeDeriver, []);
  const deriveEdges = useMemo(createEdgeDeriver, []);
  const statuses = useMemo(() => buildStatusMap(evaluation), [evaluation]);
  const nodes = deriveNodes(project.nodes, project.edges, selection.nodes, statuses);
  const edges = deriveEdges(project.edges, indexNodes(project.nodes), selection.edges);

  const onInit = useCallback((instance: FlowInstance) => {
    registerFlow(instance, container.current);
    ui().setZoom(instance.getZoom());
  }, []);
  useEffect(() => () => registerFlow(null, null), []);

  const onDragOver = (event: ReactDragEvent<HTMLDivElement>) => {
    if (!event.dataTransfer.types.includes(PALETTE_DRAG_TYPE)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  };

  const onDrop = (event: ReactDragEvent<HTMLDivElement>) => {
    const type = event.dataTransfer.getData(PALETTE_DRAG_TYPE);
    if (!isComponentType(type)) return;
    event.preventDefault();
    editor().place(type, screenToFlow({ x: event.clientX, y: event.clientY }));
    ui().setPlacing(null);
    container.current?.focus({ preventScroll: true });
  };

  return (
    <div
      ref={container}
      className={`canvas${connecting ? ` is-connecting connecting-${connecting}` : ""}${placing ? " is-placing" : ""}`}
      data-testid="canvas"
      tabIndex={0}
      role="application"
      aria-label="One-line diagram"
      aria-describedby="canvas-help"
      onDragOver={onDragOver}
      onDrop={onDrop}
      onMouseDownCapture={() => container.current?.focus({ preventScroll: true })}
    >
      <ReactFlow<ComponentFlowNode, WireFlowEdge>
        nodes={nodes}
        edges={edges}
        nodeTypes={NODE_TYPES}
        edgeTypes={EDGE_TYPES}
        onNodesChange={onNodesChange}
        onEdgesChange={onEdgesChange}
        onNodeDragStart={onNodeDragStart}
        onNodeDragStop={onNodeDragStop}
        onConnect={onConnect}
        onConnectStart={onConnectStart}
        onConnectEnd={onConnectEnd}
        isValidConnection={isValidConnection}
        onNodeDoubleClick={openNodeDialog}
        onNodeContextMenu={onNodeContextMenu}
        onEdgeContextMenu={onEdgeContextMenu}
        onPaneContextMenu={onPaneContextMenu}
        onPaneClick={onPaneClick}
        onMove={onMove}
        onInit={onInit}
        connectionMode={ConnectionMode.Loose}
        connectionLineComponent={ConnectionLine}
        connectionRadius={14}
        connectOnClick={false}
        edgesReconnectable={false}
        selectionOnDrag
        selectionMode={SelectionMode.Partial}
        selectionKeyCode={null}
        multiSelectionKeyCode={MULTI_SELECT_KEYS}
        panOnDrag={PAN_BUTTONS}
        deleteKeyCode={null}
        disableKeyboardA11y
        nodesFocusable={false}
        edgesFocusable={false}
        zIndexMode="manual"
        elevateNodesOnSelect={false}
        zoomOnDoubleClick={false}
        minZoom={MIN_ZOOM}
        maxZoom={MAX_ZOOM}
        defaultViewport={DEFAULT_VIEWPORT}
        forceColorMode={theme}
        proOptions={PRO_OPTIONS}
      >
        <Background variant={BackgroundVariant.Dots} gap={2 * GRID} size={1} />
        {minimap && <MiniMap pannable zoomable ariaLabel="Overview of the diagram" position="bottom-right" />}
      </ReactFlow>
      {project.nodes.length === 0 && !placing && (
        <div className="canvas-empty" data-testid="canvas-empty">
          <p className="canvas-empty-title">The diagram is empty</p>
          <p>Drag a component from the palette, or select one and click here to place it.</p>
        </div>
      )}
      {placing && <PlacementLayer type={placing} />}
      <p id="canvas-help" className="sr-only">
        Arrow keys move the selected components by one grid step. R rotates, Delete removes, Enter opens the
        properties of the selected component.
      </p>
    </div>
  );
}
