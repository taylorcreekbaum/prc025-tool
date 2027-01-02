// Test fixtures. The application never hard-codes what the engine holds
// (defaults, the empty project, the catalogue), and the tests do not either:
// they read the copy of the engine's own data in engine-data.json, written
// by `npm run engine-data` (scripts/gen-engine-data.mjs) from the engine. It
// stands in for the engine so that the unit tests run without the
// WebAssembly package; an end-to-end test compares it with the engine.
import { readFileSync } from "node:fs";
import type { Catalog, Component, Edge, Evaluation, Node, Project, ProtectionElement } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import { placeComponent } from "../model/ops";
import type { Point } from "../model/geometry";
import { setEngineCatalog } from "../model/reference";

interface EngineData {
  engineVersion: string;
  defaultComponents: Component[];
  newProject: Project;
  /** What the engine returns for `newProject`. */
  emptyEvaluation: Evaluation;
  catalog: Catalog;
}

export const ENGINE_DATA = JSON.parse(readFileSync(new URL("./engine-data.json", import.meta.url), "utf8")) as EngineData;

export const DEFAULTS: Component[] = ENGINE_DATA.defaultComponents;
export const CATALOG: Catalog = ENGINE_DATA.catalog;

// The drawing code reads units and element labels from the catalogue, as it does in the application.
setEngineCatalog(CATALOG);

export function emptyProject(): Project {
  return structuredClone(ENGINE_DATA.newProject);
}

/** An evaluation as the engine returns it for the empty project, with the parts given replaced. */
export function evaluation(overrides: Partial<Evaluation> = {}): Evaluation {
  return { ...structuredClone(ENGINE_DATA.emptyEvaluation), ...overrides };
}

export function defaultComponent<T extends ComponentType>(type: T): Extract<Component, { type: T }> {
  const found = DEFAULTS.find((component) => component.type === type);
  if (!found) throw new Error(`no default for ${type}`);
  return structuredClone(found) as Extract<Component, { type: T }>;
}

/** A node with explicit id and top-left position. */
export function node(id: string, type: ComponentType, x: number, y: number, extra: Partial<Node> = {}): Node {
  return {
    id,
    name: id.toUpperCase(),
    x,
    y,
    rotation: 0,
    size: type === "bus" ? 200 : null,
    notes: "",
    component: defaultComponent(type),
    ...extra,
  };
}

export function edge(id: string, from: [string, string], to: [string, string], kind: Edge["kind"] = "power"): Edge {
  return { id, kind, from: { node: from[0], port: from[1] }, to: { node: to[0], port: to[1] }, waypoints: [] };
}

export function project(nodes: Node[], edges: Edge[] = []): Project {
  return { ...emptyProject(), nodes, edges };
}

/** Place a component through the same operation the canvas uses; returns the new project and node. */
export function place(base: Project, type: ComponentType, pointer: Point): { project: Project; node: Node } {
  const result = placeComponent(base, DEFAULTS, type, pointer);
  const id = result.select?.nodes[0];
  const placed = result.project.nodes.find((candidate) => candidate.id === id);
  if (!placed) throw new Error("nothing placed");
  return { project: result.project, node: placed };
}

/**
 * A protective element as the engine makes a new one: its template of the
 * catalogue (`timeOvercurrent` unless another is named) with the id given.
 */
export function element(id: string, overrides: Partial<ProtectionElement> = {}, template = "timeOvercurrent"): ProtectionElement {
  const found = CATALOG.elementTemplates.find((candidate) => candidate.id === template);
  if (!found) throw new Error(`no element template ${template}`);
  return { ...structuredClone(found.element), id, ...overrides };
}
