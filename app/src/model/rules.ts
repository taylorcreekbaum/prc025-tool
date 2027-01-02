// Connection rules. Enforced while a wire is being dragged (invalid targets
// are refused) and again by the store when the connection is made.
//
//  - power connects to power
//  - a CT or VT secondary connects only to an input of a relay: a CT to a
//    current input, a VT to a voltage input (the ports of a relay are its
//    inputs, `Relay.inputs`)
//  - no connection from a component to itself
//  - no second wire between the same two ports (every port of a bus counts
//    as the same port: a bus is one electrical node)
//  - several wires may share one port
import type { Edge, EdgeKind, Node, PortRef, Project } from "../engine/bindings";
import { BUS_ZONE } from "./catalog";
import { indexNodes, isBus, portKindOf } from "./geometry";

export type ConnectionCheck =
  | { ok: true; kind: EdgeKind; from: PortRef; to: PortRef }
  | { ok: false; reason: string; /** True when the only objection is that the wire exists already. */ duplicate?: boolean };

const refuse = (reason: string): ConnectionCheck => ({ ok: false, reason });

/** Key of a wire end for duplicate detection (all ports of a bus are one). */
function endKey(node: Node, port: string): string {
  return isBus(node) ? `${node.id}|*` : `${node.id}|${port}`;
}

/** Order-independent key of the two ends of a wire. */
export function pairKey(a: string, b: string): string {
  return a < b ? `${a}~${b}` : `${b}~${a}`;
}

/**
 * Check a proposed connection. On success the ends are returned in storage
 * order: signal wires always run from the instrument transformer to the relay.
 * `ignoreEdgeId` leaves one existing wire out of the duplicate check (the
 * wire being reconnected).
 */
export function checkConnection(
  project: Project,
  from: PortRef,
  to: PortRef,
  ignoreEdgeId?: string,
): ConnectionCheck {
  const nodes = indexNodes(project.nodes);
  const a = nodes.get(from.node);
  const b = nodes.get(to.node);
  if (!a || !b) return refuse("The component no longer exists.");
  if (a.id === b.id) return refuse("A component cannot be connected to itself.");
  const kindA = portKindOf(a, from.port);
  const kindB = portKindOf(b, to.port);
  if (!kindA || !kindB) return refuse("The component has no such terminal.");
  if (kindA !== kindB) {
    return refuse("A power terminal cannot be wired to an instrument transformer secondary or a relay input.");
  }

  let kind: EdgeKind = "power";
  let first = from;
  let second = to;
  if (kindA === "signal") {
    kind = "signal";
    const relayEnd = a.component.type === "relay" ? from : b.component.type === "relay" ? to : null;
    const sourceEnd = relayEnd === from ? to : from;
    const source = relayEnd === from ? b : a;
    if (!relayEnd || source.component.type === "relay") {
      return refuse("A CT or VT secondary connects only to a relay input.");
    }
    const expected = source.component.type === "ct" ? "current" : source.component.type === "vt" ? "voltage" : null;
    if (!expected) return refuse("Only CT and VT secondaries connect to relay inputs.");
    const relay = relayEnd === from ? a : b;
    const input =
      relay.component.type === "relay" ? relay.component.inputs.find((candidate) => candidate.id === relayEnd.port) : null;
    if (input?.config.type !== expected) {
      return refuse(
        expected === "current"
          ? "A CT secondary connects to a current input of the relay."
          : "A VT secondary connects to a voltage input of the relay.",
      );
    }
    first = sourceEnd;
    second = relayEnd;
  }

  const wanted = pairKey(endKey(a, from.port), endKey(b, to.port));
  for (const edge of project.edges) {
    if (edge.id === ignoreEdgeId) continue;
    const ea = nodes.get(edge.from.node);
    const eb = nodes.get(edge.to.node);
    if (!ea || !eb) continue;
    if (pairKey(endKey(ea, edge.from.port), endKey(eb, edge.to.port)) === wanted) {
      return { ok: false, reason: "These two terminals are already connected.", duplicate: true };
    }
  }
  return { ok: true, kind, from: first, to: second };
}

/** The lowest free port name `pN` on a bus. */
export function nextBusPort(edges: readonly Edge[], busId: string, ignoreEdgeId?: string): string {
  const used = new Set<string>();
  for (const edge of edges) {
    if (edge.id === ignoreEdgeId) continue;
    if (edge.from.node === busId) used.add(edge.from.port);
    if (edge.to.node === busId) used.add(edge.to.port);
  }
  let index = 0;
  while (used.has(`p${index}`)) index++;
  return `p${index}`;
}

/**
 * Replace the bus zone handle by a concrete port name: every new bus
 * connection gets the next free `pN`. Ends that are not on a bus, and bus
 * port names that are still free, are returned unchanged.
 */
export function resolveBusPort(project: Project, ref: PortRef, ignoreEdgeId?: string): PortRef {
  const node = indexNodes(project.nodes).get(ref.node);
  if (!node || !isBus(node)) return ref;
  if (ref.port !== BUS_ZONE && /^p\d+$/.test(ref.port)) {
    const clash = project.edges.some(
      (edge) =>
        edge.id !== ignoreEdgeId &&
        ((edge.from.node === ref.node && edge.from.port === ref.port) ||
          (edge.to.node === ref.node && edge.to.port === ref.port)),
    );
    if (!clash) return ref;
  }
  return { node: ref.node, port: nextBusPort(project.edges, ref.node, ignoreEdgeId) };
}
