// Working on the diagram without a pointer: moving the selection from
// component to component, stepping through the wires of a component, and
// connecting two components. Every step is also said to screen readers.
import type { Edge, Node } from "../engine/bindings";
import { catalogEntry, type Side } from "../model/catalog";
import { indexNodes } from "../model/geometry";
import { neighbourInDirection, readingOrder, wiresOf } from "../model/navigate";
import { connectNearest } from "../model/ops";
import { editor } from "../store/editor";
import { ui } from "../store/ui";
import { ensureVisible } from "./bridge";

/** The component the keyboard is on, and which of its wires is selected (-1: the component itself). */
let cursor: { nodeId: string; wire: number } | null = null;

const WAY: Record<Side, string> = { top: "above", bottom: "below", left: "to the left of", right: "to the right of" };

const plural = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

/** "Grid GRID1": what a component is and what it is called. */
function describeNode(node: Node): string {
  return `${catalogEntry(node.component.type).label} ${node.name}`;
}

/** "2 wires attached" or "not connected": what W would step through. */
function describeWires(node: Node, edges: readonly Edge[]): string {
  const wires = wiresOf(edges, node.id).length;
  return wires === 0 ? "not connected" : `${plural(wires, "wire", "wires")} attached`;
}

/** The component the next keyboard step starts from, or `null` when nothing gives a starting point. */
function currentNode(): Node | null {
  const { project, selection } = editor();
  const nodes = indexNodes(project.nodes);
  if (cursor) {
    const node = nodes.get(cursor.nodeId);
    const stillThere =
      node && (selection.nodes.has(node.id) || (cursor.wire >= 0 && selection.edges.size === 1 && selection.nodes.size === 0));
    if (node && stillThere) return node;
    cursor = null;
  }
  if (selection.nodes.size > 0) {
    return readingOrder(project.nodes.filter((node) => selection.nodes.has(node.id)))[0] ?? null;
  }
  if (selection.edges.size === 1) {
    const [edgeId] = [...selection.edges];
    const edge = project.edges.find((candidate) => candidate.id === edgeId);
    return edge ? (nodes.get(edge.from.node) ?? null) : null;
  }
  return null;
}

function selectNode(target: Node, extend: boolean): void {
  const { project, selection } = editor();
  if (extend) editor().setSelection([...selection.nodes, target.id], selection.edges);
  else editor().setSelection([target.id], []);
  cursor = { nodeId: target.id, wire: -1 };
  ensureVisible(target.id);
  const count = editor().selection.nodes.size;
  const attached = describeWires(target, project.edges);
  ui().announce(
    extend && count > 1
      ? `${describeNode(target)} added to the selection, ${attached}. ${count} components selected.`
      : `${describeNode(target)} selected, ${attached}.`,
  );
}

/**
 * Move the selection to the nearest component in a direction (Alt+arrow);
 * with `extend` the component is added to the selection. With nothing
 * selected the first component of the diagram is selected.
 */
export function selectInDirection(direction: Side, extend: boolean): void {
  const { project } = editor();
  if (project.nodes.length === 0) {
    ui().announce("The diagram is empty.");
    return;
  }
  const from = currentNode();
  if (!from) {
    const first = readingOrder(project.nodes)[0];
    if (first) selectNode(first, false);
    return;
  }
  const target = neighbourInDirection(project.nodes, from, direction);
  if (!target) {
    ui().announce(`Nothing ${WAY[direction]} ${from.name}.`);
    return;
  }
  selectNode(target, extend);
}

/** Select the first or the last component in reading order (Home, End). */
export function selectAtEnd(which: "first" | "last"): void {
  const ordered = readingOrder(editor().project.nodes);
  const target = which === "first" ? ordered[0] : ordered[ordered.length - 1];
  if (target) selectNode(target, false);
  else ui().announce("The diagram is empty.");
}

/**
 * Step through the wires of the component the keyboard is on (W, Shift+W):
 * each of its wires in turn, then the component itself again.
 */
export function cycleWires(backwards: boolean): void {
  const node = currentNode();
  if (!node) {
    ui().announce("Select a component first.");
    return;
  }
  const { project } = editor();
  const wires = wiresOf(project.edges, node.id);
  if (wires.length === 0) {
    ui().announce(`${node.name} has no wires.`);
    return;
  }
  const at = cursor && cursor.nodeId === node.id ? cursor.wire : -1;
  // Positions: -1 (the component), 0 .. n-1 (its wires).
  const next = ((at + 1 + (backwards ? -1 : 1) + (wires.length + 1)) % (wires.length + 1)) - 1;
  cursor = { nodeId: node.id, wire: next };
  if (next < 0) {
    editor().setSelection([node.id], []);
    ui().announce(`${describeNode(node)} selected, ${describeWires(node, project.edges)}.`);
    return;
  }
  const wire = wires[next] as Edge;
  const nodes = indexNodes(project.nodes);
  const otherId = wire.from.node === node.id ? wire.to.node : wire.from.node;
  editor().setSelection([], [wire.id]);
  ui().announce(
    `Wire ${next + 1} of ${wires.length} of ${node.name}, to ${nodes.get(otherId)?.name ?? "a missing component"}, selected. Delete removes it.`,
  );
}

/**
 * Connect the two selected components by their nearest free terminals (C):
 * the keyboard way of drawing a wire. Says what was connected, or why not.
 */
export function connectSelectedPair(): void {
  const { project, selection } = editor();
  if (selection.nodes.size !== 2) {
    ui().notify("Select exactly two components to connect them.", "error");
    return;
  }
  const [firstId, secondId] = [...selection.nodes] as [string, string];
  const result = connectNearest(project, firstId, secondId);
  if ("error" in result) {
    ui().notify(result.error, "error");
    ui().announce(result.error);
    return;
  }
  editor().commit(result.project);
  const nodes = indexNodes(project.nodes);
  const text = `Connected ${nodes.get(firstId)?.name ?? "the first component"} to ${nodes.get(secondId)?.name ?? "the second"}.`;
  ui().notify(text);
  ui().announce(text);
}
