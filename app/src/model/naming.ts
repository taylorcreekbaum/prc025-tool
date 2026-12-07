// Automatic component names: BUS1, GRID1, G1, IBR1, T1, L1, 52-1, CT1, VT1,
// R1, C1, LD1. A new, pasted or duplicated component gets the lowest number
// not already used with its prefix.
import type { Node } from "../engine/bindings";
import { catalogEntry, type ComponentType } from "./catalog";

export function namePrefix(type: ComponentType): string {
  return catalogEntry(type).prefix;
}

/** The lowest-numbered free name for a component kind; adds it to `taken`. */
export function nextName(type: ComponentType, taken: Set<string>): string {
  const prefix = namePrefix(type);
  let number = 1;
  while (taken.has(`${prefix}${number}`)) number++;
  const name = `${prefix}${number}`;
  taken.add(name);
  return name;
}

export function takenNames(nodes: readonly Node[]): Set<string> {
  return new Set(nodes.map((node) => node.name));
}
