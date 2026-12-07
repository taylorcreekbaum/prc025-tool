// Default values for records a dialog creates.
//
// The interface never writes default values of its own: they are defined
// once, in the engine. `engine.defaultComponents()` gives a default-valued
// component of every kind, with its optional parts absent (a breaker has no
// trip unit, a relay no elements). When a dialog adds such a part it asks
// the engine to complete it:
//
//   // a trip unit for a breaker
//   const breaker = await completeComponent({ ...draft, tripUnit: {} });
//   // a new distance element for a relay (an id and the function type are required)
//   const relay = await completeComponent({
//     ...draft,
//     elements: [...draft.elements, { id: newElementId(project), function: { type: "distance" } }],
//   });
//
// The engine fills in every value that was left out and leaves what is there
// as it is. It rejects (with its message) what it cannot read, for example an
// element without an id.
import { engine } from "../engine/api";
import type { EngineApi } from "../engine/api";
import type { Component } from "../engine/bindings";
import type { ComponentOf, ComponentType } from "../model/catalog";

/** A record with any part of it left out, at any depth. */
export type Incomplete<T> = T extends readonly (infer Item)[]
  ? Incomplete<Item>[]
  : T extends object
    ? { [Key in keyof T]?: Incomplete<T[Key]> }
    : T;

/** A component of a known kind with parts left out for the engine to fill in. */
export type IncompleteComponent<T extends ComponentType> = { type: T } & Incomplete<Omit<ComponentOf<T>, "type">>;

/**
 * The component with every value that was left out filled in by the engine.
 * `api` is the engine to ask (the application's own by default).
 */
export async function completeComponent<T extends ComponentType>(
  partial: IncompleteComponent<T>,
  api: Pick<EngineApi, "newProject" | "normalizeProject"> = engine,
): Promise<ComponentOf<T>> {
  const empty = await api.newProject();
  // The engine completes whole project files; a project with this one
  // component is the smallest file that carries it.
  const carrier = { ...empty, nodes: [{ id: "n", name: "", x: 0, y: 0, rotation: 0, notes: "", component: partial }] };
  const completed = await api.normalizeProject(JSON.stringify(carrier));
  const component: Component | undefined = completed.nodes[0]?.component;
  if (!component || component.type !== partial.type) {
    throw new Error("The engine did not return the component it was asked to complete.");
  }
  return component as ComponentOf<T>;
}
