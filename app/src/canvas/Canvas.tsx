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
  type RefObject,
} from "react";
import { catalogEntry, isComponentType, type ComponentType } from "../model/catalog";
import { GRID, indexNodes, portKindOf, snap, type Point } from "../model/geometry";
import { planAutoConnect } from "../model/ops";
import { checkConnection } from "../model/rules";
import { buildStatusMap } from "../model/status";
import { shortcutLabel } from "../shell/platform";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { ComponentNode } from "./ComponentNode";
import { ConnectionLine } from "./ConnectionLine";
import { CanvasOverlay } from "./Overlay";
import { WireEdge } from "./WireEdge";
import {
  cancelConnectionDrag,
  currentZoom,
  flowToScreen,
  MAX_ZOOM,
  MIN_ZOOM,
  placeAt,
  registerFlow,
  screenToFlow,
  settleViewport,
  type FlowInstance,
} from "./bridge";
import { createEdgeDeriver, createNodeDeriver, type ComponentFlowNode, type WireFlowEdge } from "./derive";
import { ComponentSymbol } from "./symbols";

/** Drag-and-drop data type carrying the component type from the palette. */
export const PALETTE_DRAG_TYPE = "application/x-prc025-component";

/** The keys that work on the diagram, in short (the full text is in the `canvas-help` description). */
const KEY_HINTS: ReadonlyArray<readonly [keys: string, does: string]> = [
  [shortcutLabel("Alt+Arrow"), "select next"],
  [shortcutLabel("Alt+Shift+Arrow"), "add to selection"],
  ["W", "wires"],
  ["C", "connect two selected"],
  ["Arrow", "move"],
  ["Enter", "properties"],
  ["R", "rotate"],
  [shortcutLabel("Delete"), "remove"],
];

const NODE_TYPES = { component: ComponentNode };
const EDGE_TYPES = { wire: WireEdge };
const PAN_BUTTONS = [1];
const MULTI_SELECT_KEYS = ["Shift", "Control", "Meta"];
const PRO_OPTIONS = { hideAttribution: true };
const DEFAULT_VIEWPORT: Viewport = { x: 0, y: 0, zoom: 1 };

// --- React Flow -> store ------------------------------------------------------

/** Above this many dragged components the "would connect here" rings are not worked out per frame. */
const SNAP_PREVIEW_LIMIT = 24;

/** True from the start of a component drag until its end has been recorded. */
let dragOpen = false;

/**
 * Record the end of a component drag: connect what landed on something and
 * close the undo step. Safe to call more than once and for a drag that has
 * already ended, because the canvas does not always say that a drag is over
 * (see `onNodesChange` and `watchDragEnd`).
 */
function finishDrag(movedIds: Iterable<string>): void {
  dragOpen = false;
  ui().setSnapPreview([]);
  editor().endMove(new Set(movedIds));
}

function onNodesChange(changes: NodeChangeset<ComponentFlowNode>): void {
  const positions = new Map<string, Point>();
  const selections: Array<{ id: string; selected: boolean }> = [];
  const dropped: string[] = [];
  for (const change of changes) {
    if (change.type === "position") {
      // React Flow reports the free position; the grid is applied here, so a
      // component follows the pointer to the nearest grid point.
      if (change.position) positions.set(change.id, { x: snap(change.position.x), y: snap(change.position.y) });
      // The last report of a drag. It also comes when the drag was cut short
      // (a second finger, the component gone) and no "drag stop" follows.
      if (change.dragging === false) dropped.push(change.id);
    } else if (change.type === "select") {
      selections.push({ id: change.id, selected: change.selected });
    }
  }
  if (selections.length > 0) editor().changeSelection("nodes", selections);
  if (positions.size > 0) editor().moveTo(positions);
  if (dropped.length > 0) {
    if (dragOpen) finishDrag(dropped);
    return;
  }
  if (dragOpen && positions.size > 0) {
    // Show where a drop would connect, before the button is released.
    ui().setSnapPreview(
      positions.size > SNAP_PREVIEW_LIMIT
        ? []
        : planAutoConnect(editor().project, new Set(positions.keys())).connections.map((connection) => connection.at),
    );
  }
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
  dragOpen = true;
  editor().beginGesture();
};

const onNodeDragStop: OnNodeDrag<ComponentFlowNode> = (_event, node, nodes) => {
  const moved = new Set((nodes ?? []).map((dragged) => dragged.id));
  if (node) moved.add(node.id);
  finishDrag(moved);
};

/**
 * Last line of defence for a drag whose end the canvas never reports: when
 * the pointer is released, or the window loses it, and a drag is still on
 * record once the canvas has had its turn, the drag is closed here.
 */
function watchDragEnd(): () => void {
  const check = () => {
    if (!dragOpen) return;
    window.setTimeout(() => {
      if (dragOpen) finishDrag(editor().selection.nodes);
    }, 0);
  };
  // A wire that is being drawn when the window loses the pointer is dropped:
  // its release may never be reported, and the keyboard leaves the diagram
  // alone for as long as a wire is on record as being drawn.
  const lost = () => {
    check();
    cancelConnectionDrag();
  };
  window.addEventListener("pointerup", check, true);
  window.addEventListener("pointercancel", check, true);
  window.addEventListener("blur", lost);
  return () => {
    window.removeEventListener("pointerup", check, true);
    window.removeEventListener("pointercancel", check, true);
    window.removeEventListener("blur", lost);
  };
}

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
  // Escape abandoned the wire; the release that follows connects nothing.
  if (ui().connectCancelled) return;
  const message = editor().connect(
    { node: connection.source, port: connection.sourceHandle ?? "" },
    { node: connection.target, port: connection.targetHandle ?? "" },
  );
  if (message) ui().notify(message, "error");
}

const onConnectStart: OnConnectStart = (_event, params) => {
  ui().closeContextMenu();
  // A new wire: whatever became of the one before it (abandoned, its release never reported) is over.
  ui().setConnectCancelled(false);
  const node = params.nodeId ? indexNodes(editor().project.nodes).get(params.nodeId) : undefined;
  ui().setConnecting(node && params.handleId ? (portKindOf(node, params.handleId) ?? "power") : "power");
};

const onConnectEnd: OnConnectEnd = (_event, state) => {
  ui().setConnecting(null);
  if (ui().connectCancelled) {
    ui().setConnectCancelled(false);
    return;
  }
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

function onMoveEnd(): void {
  // Whole-pixel offsets, and exactly 100 % when the zoom ended a hair off it.
  settleViewport();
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
        placeAt(type, screenToFlow({ x: event.clientX, y: event.clientY }));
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

/**
 * True while the diagram has the focus and was reached with the keyboard (the
 * Tab key, or a dialog or menu closed after it) with no press of the pointer
 * since. Then the focus frame and the key hints are shown; to someone working
 * with the mouse they would only be in the way.
 */
function useKeyboardFocus(container: RefObject<HTMLDivElement | null>): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const element = container.current;
    if (!element) return;
    let byKeyboard = false;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") byKeyboard = true;
    };
    const onPointerDown = () => {
      byKeyboard = false;
      setShown(false);
    };
    const onFocus = () => setShown(byKeyboard);
    const onBlur = () => setShown(false);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("pointerdown", onPointerDown, true);
    element.addEventListener("focus", onFocus);
    element.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("pointerdown", onPointerDown, true);
      element.removeEventListener("focus", onFocus);
      element.removeEventListener("blur", onBlur);
    };
  }, [container]);
  return shown;
}

export function Canvas() {
  const project = useEditor((state) => state.project);
  const selection = useEditor((state) => state.selection);
  const evaluation = useEditor((state) => state.evaluation);
  const theme = useUi((state) => state.theme);
  const minimap = useUi((state) => state.minimap);
  const connecting = useUi((state) => state.connecting);
  const placing = useUi((state) => state.placing);
  const announcement = useUi((state) => state.announcement);
  const container = useRef<HTMLDivElement>(null);
  const keyboardFocus = useKeyboardFocus(container);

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
  useEffect(watchDragEnd, []);

  const onDragOver = (event: ReactDragEvent<HTMLDivElement>) => {
    if (!event.dataTransfer.types.includes(PALETTE_DRAG_TYPE)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  };

  const onDrop = (event: ReactDragEvent<HTMLDivElement>) => {
    const type = event.dataTransfer.getData(PALETTE_DRAG_TYPE);
    if (!isComponentType(type)) return;
    event.preventDefault();
    placeAt(type, screenToFlow({ x: event.clientX, y: event.clientY }));
    ui().setPlacing(null);
    container.current?.focus({ preventScroll: true });
  };

  return (
    <div
      ref={container}
      className={`canvas${connecting ? ` is-connecting connecting-${connecting}` : ""}${placing ? " is-placing" : ""}${keyboardFocus ? " has-keyboard-focus" : ""}`}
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
        onMoveEnd={onMoveEnd}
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
        <CanvasOverlay />
      </ReactFlow>
      {project.nodes.length === 0 && !placing && (
        <div className="canvas-empty" data-testid="canvas-empty">
          <p className="canvas-empty-title">The diagram is empty</p>
          <p>Drag a component from the palette, or select one and click here to place it.</p>
        </div>
      )}
      {placing && <PlacementLayer type={placing} />}
      <p id="canvas-help" className="sr-only">
        Alt with an arrow key selects the next component in that direction; with Shift it is added to the selection.
        Home and End select the first and the last component. W steps through the wires of the selected component.
        C connects two selected components. Arrow keys move the selection by one grid step, R rotates, Delete removes,
        Enter opens the properties of the selected component.
      </p>
      {/* The same in short, for the eye, while the diagram is worked on from the keyboard. */}
      {keyboardFocus && !placing && (
        <p className="canvas-keys" data-testid="canvas-keys" aria-hidden="true">
          {KEY_HINTS.map(([keys, does]) => (
            <span key={keys}>
              <kbd>{keys}</kbd> {does}
            </span>
          ))}
        </p>
      )}
      <div className="sr-only" role="status" aria-live="polite" data-testid="canvas-announcement">
        {announcement?.text ?? ""}
      </div>
    </div>
  );
}
