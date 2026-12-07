// Moving the selection over the diagram with the keyboard: which component
// is "the next one" in a direction, and the order components are read in.
import type { Edge, Node } from "../engine/bindings";
import type { Side } from "./catalog";
import { nodeSize } from "./geometry";

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
  cx: number;
  cy: number;
}

function boxOf(node: Node): Box {
  const size = nodeSize(node);
  return {
    left: node.x,
    top: node.y,
    right: node.x + size.w,
    bottom: node.y + size.h,
    cx: node.x + size.w / 2,
    cy: node.y + size.h / 2,
  };
}

/** Components from top to bottom, and from left to right where they start at the same height. */
export function readingOrder(nodes: readonly Node[]): Node[] {
  return [...nodes].sort((a, b) => a.y - b.y || a.x - b.x || a.name.localeCompare(b.name));
}

/** Gap between two ranges; 0 when they overlap. */
function gap(aLow: number, aHigh: number, bLow: number, bHigh: number): number {
  return Math.max(0, bLow - aHigh, aLow - bHigh);
}

/**
 * The nearest component in a direction from `current`: the one whose centre
 * lies furthest "that way" the least, with sideways offset counting double,
 * so a component straight below wins over a nearer one off to the side. A
 * long bus counts by its nearest part, not by its centre. `null` when
 * nothing lies in that direction.
 */
export function neighbourInDirection(nodes: readonly Node[], current: Node, direction: Side): Node | null {
  const from = boxOf(current);
  let best: Node | null = null;
  let bestScore = Number.POSITIVE_INFINITY;
  for (const node of nodes) {
    if (node === current || node.id === current.id) continue;
    const to = boxOf(node);
    let along: number;
    let across: number;
    switch (direction) {
      case "bottom":
        along = to.cy - from.cy;
        across = gap(from.left, from.right, to.left, to.right);
        break;
      case "top":
        along = from.cy - to.cy;
        across = gap(from.left, from.right, to.left, to.right);
        break;
      case "right":
        along = to.cx - from.cx;
        across = gap(from.top, from.bottom, to.top, to.bottom);
        break;
      case "left":
        along = from.cx - to.cx;
        across = gap(from.top, from.bottom, to.top, to.bottom);
        break;
    }
    if (along <= 0) continue;
    const score = along + 2 * across;
    if (score < bestScore - 1e-9) {
      best = node;
      bestScore = score;
    }
  }
  return best;
}

/** The wires attached to a component, in the order they are stored. */
export function wiresOf(edges: readonly Edge[], nodeId: string): Edge[] {
  return edges.filter((edge) => edge.from.node === nodeId || edge.to.node === nodeId);
}
