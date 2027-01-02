// What the editor of a protective element knows about its surroundings.
import type { DeviceKind, ElementResult, Node, Project, ProtectionElement, RelayInput, RelayPreset } from "../../../engine/bindings";
import type { EngineParts } from "../../engineParts";

export interface ElementContext {
  /** What carries the element: a relay, or the trip unit of a breaker. */
  device: DeviceKind;
  project: Project;
  /** The relay or the breaker. */
  node: Node;
  /** The inputs of the relay as they are drafted; none for a trip unit. */
  inputs: readonly RelayInput[];
  /** The preset selected for the relay, if any. */
  preset: RelayPreset | null;
  /** Every element of the device as drafted, the one being edited included. */
  elements: readonly ProtectionElement[];
  /** The empty parts of the engine; `null` until it has answered. */
  parts: EngineParts | null;
  /** The engine's latest result for an element of the stored project, if it has one. */
  resultOf(elementId: string): ElementResult | null;
}

/** The elements a node carries: those of a relay, or of the trip unit of a breaker. */
export function elementsOfNode(node: Node): readonly ProtectionElement[] {
  const component = node.component;
  if (component.type === "relay") return component.elements;
  if (component.type === "breaker" && component.tripUnit) return component.tripUnit.elements;
  return [];
}

/** What an element is called in a list: its label, and its setting group when it has one. */
export function elementName(element: ProtectionElement): string {
  const label = element.label.trim() === "" ? "Element without a label" : element.label.trim();
  return element.settingGroup.trim() === "" ? label : `${label} (group ${element.settingGroup.trim()})`;
}
