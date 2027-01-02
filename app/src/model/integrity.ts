// Structural check of a project that came from a file.
//
// The loader of the engine reads the file: it migrates an older format,
// refuses values of the wrong type, and brings the display values it cannot
// read to their defaults (rules, section 20.2). It does not check that the
// diagram hangs together. A hand-edited file (or one written by another
// tool) can therefore name a component twice, wire a terminal that does not
// exist, or leave names empty. The canvas cannot show such data as written,
// so it is put right when the file is opened and the user is told what
// changed, in the same list as the loader's own report. Nothing the
// interface itself writes needs repair.
import type { Edge, Node, Project, ProtectionElement } from "../engine/bindings";
import { BUS_DEFAULT_LENGTH, BUS_MIN_LENGTH } from "./catalog";
import { indexNodes, isBus, portKindOf } from "./geometry";
import { EDGE_ID_PREFIX, ELEMENT_ID_PREFIX, NODE_ID_PREFIX, uniqueId } from "./ids";
import { nextName } from "./naming";
import { checkConnection } from "./rules";

export interface IntegrityReport {
  /** The project to show: the one given when nothing had to be changed. */
  project: Project;
  /** What was changed so that the diagram can be shown and edited, one sentence each. */
  repairs: string[];
  /** What was left as it is but deserves a look, one sentence each. */
  warnings: string[];
}

const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "(G1, G2)" - at most five names, then how many more. */
function named(names: readonly string[]): string {
  const shown = names.filter((name) => name !== "").slice(0, 5);
  if (shown.length === 0) return "";
  const more = names.length - shown.length;
  return ` (${shown.join(", ")}${more > 0 ? ` and ${more} more` : ""})`;
}

/**
 * Check a freshly loaded project and repair what the diagram cannot show:
 *
 * - a component or wire id used twice: the later one gets a new id (wires
 *   that name the id stay on the first component);
 * - a wire to a component or terminal that does not exist: removed (the
 *   terminals of a relay are its inputs; every port name is a terminal of a
 *   bus);
 * - a wire whose kind disagrees with the two terminals it joins: corrected;
 * - a bus with an impossible length: reset to the default length;
 * - a component without a name: named with the next free number;
 * - a protection element id used twice, in one relay or trip unit or in two:
 *   the later one gets a new id (results and findings name an element by
 *   its id, so two with the same id could not be told apart).
 *
 * Reported but left alone: names used more than once, wires the connection
 * rules would refuse, and components that lie exactly on top of each other.
 *
 * The format version and the rotation of a symbol are the loader's: it
 * returns the project at the current version with every rotation a quarter
 * turn, and reports what it changed.
 */
export function checkProjectIntegrity(project: Project): IntegrityReport {
  const repairs: string[] = [];
  const warnings: string[] = [];
  let nodes: Node[] = [...project.nodes];
  let edges: Edge[] = [...project.edges];
  let changed = false;

  const ids = new Set<string>();
  for (const node of nodes) ids.add(node.id);
  for (const edge of edges) ids.add(edge.id);

  // --- component ids -----------------------------------------------------------
  {
    const seen = new Set<string>();
    const renamed: string[] = [];
    nodes = nodes.map((node) => {
      if (!seen.has(node.id)) {
        seen.add(node.id);
        return node;
      }
      renamed.push(node.name);
      return { ...node, id: uniqueId(NODE_ID_PREFIX, ids) };
    });
    if (renamed.length > 0) {
      changed = true;
      repairs.push(
        `Gave a new id to ${count(renamed.length, "component", "components")} whose id was already used by another component${named(renamed)}.`,
      );
    }
  }

  // --- bus length, names ---------------------------------------------------------
  {
    const resized: string[] = [];
    nodes = nodes.map((node) => {
      if (isBus(node) && node.size != null && !(Number.isFinite(node.size) && node.size >= BUS_MIN_LENGTH)) {
        resized.push(node.name);
        return { ...node, size: BUS_DEFAULT_LENGTH };
      }
      return node;
    });
    if (resized.length > 0) {
      changed = true;
      repairs.push(`Reset the length of ${count(resized.length, "bus", "buses")} that had an impossible length${named(resized)}.`);
    }

    const taken = new Set(nodes.map((node) => node.name).filter((name) => name.trim() !== ""));
    const given: string[] = [];
    nodes = nodes.map((node) => {
      if (node.name.trim() !== "") return node;
      const name = nextName(node.component.type, taken);
      given.push(name);
      return { ...node, name };
    });
    if (given.length > 0) {
      changed = true;
      repairs.push(`Named ${count(given.length, "component", "components")} that had no name${named(given)}.`);
    }
  }

  // --- wires ---------------------------------------------------------------------
  const byId = indexNodes(nodes);
  {
    const seen = new Set<string>();
    let reidentified = 0;
    let removed = 0;
    let rekinded = 0;
    const kept: Edge[] = [];
    for (const edge of edges) {
      const from = byId.get(edge.from.node);
      const to = byId.get(edge.to.node);
      const fromKind = from ? portKindOf(from, edge.from.port) : null;
      const toKind = to ? portKindOf(to, edge.to.port) : null;
      if (!fromKind || !toKind) {
        removed++;
        continue;
      }
      let next = edge;
      if (seen.has(edge.id)) {
        reidentified++;
        next = { ...next, id: uniqueId(EDGE_ID_PREFIX, ids) };
      }
      seen.add(next.id);
      if (fromKind === toKind && next.kind !== fromKind) {
        rekinded++;
        next = { ...next, kind: fromKind };
      }
      kept.push(next);
    }
    if (removed > 0) {
      changed = true;
      repairs.push(
        removed === 1
          ? "Removed 1 wire that named a component or terminal that does not exist."
          : `Removed ${removed} wires that named components or terminals that do not exist.`,
      );
    }
    if (reidentified > 0) {
      changed = true;
      repairs.push(`Gave a new id to ${count(reidentified, "wire", "wires")} whose id was already in use.`);
    }
    if (rekinded > 0) {
      changed = true;
      repairs.push(`Corrected the kind of ${count(rekinded, "wire", "wires")} to match the terminals it joins.`);
    }
    if (removed > 0 || reidentified > 0 || rekinded > 0) edges = kept;
  }

  // --- protection element ids ----------------------------------------------------
  {
    const seen = new Set<string>();
    const taken = new Set<string>();
    const all = (node: Node): readonly ProtectionElement[] =>
      node.component.type === "relay"
        ? node.component.elements
        : node.component.type === "breaker" && node.component.tripUnit
          ? node.component.tripUnit.elements
          : [];
    for (const node of nodes) for (const element of all(node)) taken.add(element.id);
    let renumbered = 0;
    const devices: string[] = [];
    nodes = nodes.map((node) => {
      const elements = all(node);
      if (elements.length === 0) return node;
      let touched = false;
      const next = elements.map((element) => {
        if (!seen.has(element.id)) {
          seen.add(element.id);
          return element;
        }
        touched = true;
        renumbered++;
        const id = uniqueId(ELEMENT_ID_PREFIX, taken);
        seen.add(id);
        return { ...element, id };
      });
      if (!touched) return node;
      devices.push(node.name);
      const component = node.component;
      if (component.type === "relay") return { ...node, component: { ...component, elements: next } };
      if (component.type === "breaker" && component.tripUnit) {
        return { ...node, component: { ...component, tripUnit: { ...component.tripUnit, elements: next } } };
      }
      return node;
    });
    if (renumbered > 0) {
      changed = true;
      repairs.push(
        `Gave a new id to ${count(renumbered, "protection element", "protection elements")} whose id was already used by another element${named(devices)}.`,
      );
    }
  }

  const result: Project = changed ? { ...project, nodes, edges } : project;

  // --- left alone, but reported --------------------------------------------------
  {
    const uses = new Map<string, number>();
    for (const node of result.nodes) uses.set(node.name, (uses.get(node.name) ?? 0) + 1);
    const repeated = [...uses].filter(([, n]) => n > 1).map(([name]) => name);
    if (repeated.length > 0) {
      warnings.push(
        repeated.length === 1
          ? `The name ${repeated[0]} is used by more than one component.`
          : `${repeated.length} names are used by more than one component${named(repeated)}.`,
      );
    }

    let refused = 0;
    const index = indexNodes(result.nodes);
    for (const edge of result.edges) {
      const check = checkConnection(result, edge.from, edge.to, edge.id);
      if (!check.ok && index.has(edge.from.node) && index.has(edge.to.node)) refused++;
    }
    if (refused > 0) {
      warnings.push(
        `${count(refused, "wire joins", "wires join")} terminals that the diagram would not let you connect (a component to itself, a power terminal to a secondary, or the same two terminals twice). ${refused === 1 ? "It is" : "They are"} drawn as stored.`,
      );
    }

    const places = new Map<string, number>();
    for (const node of result.nodes) {
      const key = `${node.x},${node.y}`;
      places.set(key, (places.get(key) ?? 0) + 1);
    }
    let stacked = 0;
    for (const n of places.values()) if (n > 1) stacked += n - 1;
    if (stacked > 0) {
      warnings.push(
        `${count(stacked, "component lies", "components lie")} exactly on top of another one. Drag them apart to see each of them.`,
      );
    }
  }

  return { project: result, repairs, warnings };
}
