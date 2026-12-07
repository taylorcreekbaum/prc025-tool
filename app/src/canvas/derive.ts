// React Flow nodes and edges derived from the project. Nothing here is state:
// the functions are deterministic, and they hand back the same objects (and
// the same arrays) when their inputs did not change, so React Flow re-renders
// only what moved.
import { Position, type Edge as FlowEdge, type Node as FlowNode, type NodeHandle } from "@xyflow/react";
import type { Edge, Node } from "../engine/bindings";
import { BUS_ZONE, catalogEntry, type Side } from "../model/catalog";
import { isBus, nodePorts, nodeSize } from "../model/geometry";
import { sameStatus, type NodeStatus } from "../model/status";

/** Side of the hit box of a port handle, diagram units. */
export const PORT_HIT_SIZE = 12;
/** How far the bus connection zone reaches beyond the bar box on its long sides. */
export const BUS_HALO = 6;
/**
 * Half the thickness of the part of a bus that moves it when dragged: the
 * drawn bar and a little around it. The rest of the connection zone, on both
 * sides of it, starts a wire.
 */
export const BUS_BODY_HALF = 5;

/**
 * Stacking order on the canvas (React Flow runs with zIndexMode "manual", so
 * these are the z-indexes as given). Components and buses lie over every
 * wire - those that end on them and those that only cross them - so a press
 * on a bus bar or a symbol always takes the component, also where a selected
 * wire ends on it or runs across it, and a terminal that already has a wire
 * can start another one. A wire is picked up where it is in the open. The
 * grips at the ends of a selected wire are drawn in their own layer above
 * everything (see canvas/Overlay.tsx).
 */
export const LAYER = { powerWire: 0, signalWire: 1, bus: 2, component: 3, overlay: 10 } as const;

export type ComponentNodeData = {
  /** The project node (the document object itself, never a copy). */
  node: Node;
  status: NodeStatus | null;
  /** Ids of the ports with at least one wire, comma separated and sorted. */
  connected: string;
};

export type ComponentFlowNode = FlowNode<ComponentNodeData, "component">;

export type WireData = {
  /** The project edge (the document object itself). */
  edge: Edge;
};

export type WireFlowEdge = FlowEdge<WireData, "wire">;

const POSITIONS: Record<Side, Position> = {
  top: Position.Top,
  right: Position.Right,
  bottom: Position.Bottom,
  left: Position.Left,
};

export function sidePosition(side: Side): Position {
  return POSITIONS[side];
}

/** React Flow handle id of a stored port: every bus port is the one bus zone. */
export function handleIdOf(node: Node | undefined, port: string): string {
  return node && isBus(node) ? BUS_ZONE : port;
}

/** Handle boxes of a node, relative to its top-left corner. */
export function nodeHandles(node: Node): NodeHandle[] {
  const size = nodeSize(node);
  if (isBus(node)) {
    const horizontal = size.w >= size.h;
    return [
      {
        id: BUS_ZONE,
        type: "source",
        position: Position.Top,
        x: horizontal ? 0 : -BUS_HALO,
        y: horizontal ? -BUS_HALO : 0,
        width: horizontal ? size.w : size.w + 2 * BUS_HALO,
        height: horizontal ? size.h + 2 * BUS_HALO : size.h,
      },
    ];
  }
  return nodePorts(node).map((port) => ({
    id: port.id,
    type: "source",
    position: POSITIONS[port.side],
    x: port.x - PORT_HIT_SIZE / 2,
    y: port.y - PORT_HIT_SIZE / 2,
    width: PORT_HIT_SIZE,
    height: PORT_HIT_SIZE,
  }));
}

/** Connected port ids per node id (bus ports are not listed). */
function connectedPorts(nodes: readonly Node[], edges: readonly Edge[]): Map<string, string> {
  const sets = new Map<string, Set<string>>();
  const add = (nodeId: string, port: string) => {
    let set = sets.get(nodeId);
    if (!set) {
      set = new Set();
      sets.set(nodeId, set);
    }
    set.add(port);
  };
  for (const edge of edges) {
    add(edge.from.node, edge.from.port);
    add(edge.to.node, edge.to.port);
  }
  const result = new Map<string, string>();
  for (const node of nodes) {
    if (isBus(node)) continue;
    const set = sets.get(node.id);
    if (set) result.set(node.id, [...set].sort().join(","));
  }
  return result;
}

interface NodeCacheEntry {
  node: Node;
  selected: boolean;
  status: NodeStatus | undefined;
  connected: string;
  flow: ComponentFlowNode;
}

export interface NodeDeriver {
  (
    nodes: readonly Node[],
    edges: readonly Edge[],
    selected: ReadonlySet<string>,
    statuses: ReadonlyMap<string, NodeStatus>,
  ): ComponentFlowNode[];
}

/**
 * A memoising project-nodes -> React Flow nodes function. A flow node object
 * is reused while its project node, selection flag, status and connected
 * ports are unchanged; the array is reused when every entry is.
 */
export function createNodeDeriver(): NodeDeriver {
  let cache = new Map<string, NodeCacheEntry>();
  let previous: ComponentFlowNode[] = [];
  let lastEdges: readonly Edge[] | null = null;
  let connected = new Map<string, string>();

  return (nodes, edges, selected, statuses) => {
    // A node gains or loses a connection only when the edge list changes.
    if (edges !== lastEdges) {
      connected = connectedPorts(nodes, edges);
      lastEdges = edges;
    }

    const next = new Map<string, NodeCacheEntry>();
    const result: ComponentFlowNode[] = new Array<ComponentFlowNode>(nodes.length);
    let same = nodes.length === previous.length;
    for (let index = 0; index < nodes.length; index++) {
      const node = nodes[index] as Node;
      const isSelected = selected.has(node.id);
      const status = statuses.get(node.id);
      const ports = connected.get(node.id) ?? "";
      const cached = cache.get(node.id);
      let entry: NodeCacheEntry;
      if (
        cached &&
        cached.node === node &&
        cached.selected === isSelected &&
        cached.connected === ports &&
        sameStatus(cached.status, status)
      ) {
        entry = cached;
      } else {
        const size = nodeSize(node);
        entry = {
          node,
          selected: isSelected,
          status,
          connected: ports,
          flow: {
            id: node.id,
            type: "component",
            position: { x: node.x, y: node.y },
            data: { node, status: status ?? null, connected: ports },
            selected: isSelected,
            width: size.w,
            height: size.h,
            measured: { width: size.w, height: size.h },
            handles: nodeHandles(node),
            zIndex: isBus(node) ? LAYER.bus : LAYER.component,
            ariaLabel: `${catalogEntry(node.component.type).label} ${node.name}`,
          },
        };
      }
      next.set(node.id, entry);
      result[index] = entry.flow;
      if (same && previous[index] !== entry.flow) same = false;
    }
    cache = next;
    if (same) return previous;
    previous = result;
    return result;
  };
}

interface EdgeCacheEntry {
  edge: Edge;
  selected: boolean;
  sourceHandle: string;
  targetHandle: string;
  flow: WireFlowEdge;
}

export interface EdgeDeriver {
  (edges: readonly Edge[], nodes: ReadonlyMap<string, Node>, selected: ReadonlySet<string>): WireFlowEdge[];
}

/** A memoising project-edges -> React Flow edges function. Wires with a missing end are left out. */
export function createEdgeDeriver(): EdgeDeriver {
  let cache = new Map<string, EdgeCacheEntry>();
  let previous: WireFlowEdge[] = [];

  return (edges, nodes, selected) => {
    const next = new Map<string, EdgeCacheEntry>();
    const result: WireFlowEdge[] = [];
    for (const edge of edges) {
      const from = nodes.get(edge.from.node);
      const to = nodes.get(edge.to.node);
      if (!from || !to) continue;
      const isSelected = selected.has(edge.id);
      const sourceHandle = handleIdOf(from, edge.from.port);
      const targetHandle = handleIdOf(to, edge.to.port);
      const cached = cache.get(edge.id);
      const entry: EdgeCacheEntry =
        cached &&
        cached.edge === edge &&
        cached.selected === isSelected &&
        cached.sourceHandle === sourceHandle &&
        cached.targetHandle === targetHandle
          ? cached
          : {
              edge,
              selected: isSelected,
              sourceHandle,
              targetHandle,
              flow: {
                id: edge.id,
                type: "wire",
                source: edge.from.node,
                target: edge.to.node,
                sourceHandle,
                targetHandle,
                selected: isSelected,
                data: { edge },
                zIndex: edge.kind === "signal" ? LAYER.signalWire : LAYER.powerWire,
              },
            };
      next.set(edge.id, entry);
      result.push(entry.flow);
    }
    cache = next;
    if (result.length === previous.length && result.every((flow, index) => flow === previous[index])) return previous;
    previous = result;
    return result;
  };
}
