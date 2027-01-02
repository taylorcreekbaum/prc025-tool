// Going to the place of an input.
//
// The engine names an input by an `InputRef` (rules, section 19): the
// project, a node, a protective element or a wire, and a field path on it.
// Diagnostics (`at`, `related`), missing inputs, the values of a result and
// the entries of the basis record all carry one. `goToInput` is the one way
// from such a reference to the place where the user changes the input:
//
//  - a node: the component is selected and brought into view; when the path
//    names a field, its dialog opens on that field;
//  - a protective element: the same on its relay or breaker, with the dialog
//    open on the element and the field;
//  - a wire: it is selected and brought into view;
//  - the project: the dialog that holds the path opens on the field
//    (`registerProjectPaths` of dialogs/registry.ts); the path `nodes` is the
//    diagram itself.
//
// A dialog needs nothing more than to anchor its fields to their paths
// (dialogs/focus.ts). Nothing here knows a field by name.
import { fitToWindow, focusCanvas, revealNode } from "../canvas/bridge";
import { projectDialogTitle, projectSlotForPath } from "../dialogs/registry";
import type { InputRef, Node, Project, ProtectionElement } from "../engine/bindings";
import { indexNodes } from "../model/geometry";
import { editor } from "../store/editor";
import { ui } from "../store/ui";

/** Where `goToInput` brought the user, or why it could not. */
export type GoToResult =
  | { found: true; place: "component" | "element" | "wire" | "page" | "diagram" }
  | { found: false; reason: string };

function elementsOf(node: Node): readonly ProtectionElement[] {
  const component = node.component;
  if (component.type === "relay") return component.elements;
  if (component.type === "breaker" && component.tripUnit) return component.tripUnit.elements;
  return [];
}

/** The relay or breaker that holds a protective element, and the element. */
export function findElement(
  project: Project,
  elementId: string,
  nodeId?: string | null,
): { node: Node; element: ProtectionElement } | null {
  const named = nodeId ? indexNodes(project.nodes).get(nodeId) : undefined;
  for (const node of named ? [named, ...project.nodes] : project.nodes) {
    const element = elementsOf(node).find((candidate) => candidate.id === elementId);
    if (element) return { node, element };
  }
  return null;
}

/** Select a component and bring it to the middle of the canvas. False when it is not on the diagram. */
export function selectAndReveal(nodeId: string): boolean {
  if (!indexNodes(editor().project.nodes).has(nodeId)) return false;
  editor().setSelection([nodeId], []);
  revealNode(nodeId);
  return true;
}

const missing = (reason: string): GoToResult => ({ found: false, reason });

function go(ref: InputRef): GoToResult {
  const project = editor().project;
  switch (ref.target) {
    case "node": {
      if (!ref.nodeId || !selectAndReveal(ref.nodeId)) {
        return missing("The component this is about is no longer on the diagram.");
      }
      if (ref.path === "") {
        focusCanvas();
        return { found: true, place: "component" };
      }
      ui().openDialog({ kind: "component", nodeId: ref.nodeId, focus: { field: ref.path } });
      return { found: true, place: "component" };
    }
    case "element": {
      const holder = ref.elementId ? findElement(project, ref.elementId, ref.nodeId) : null;
      if (!holder || !ref.elementId) return missing("The protective element this is about no longer exists.");
      selectAndReveal(holder.node.id);
      ui().openDialog({
        kind: "component",
        nodeId: holder.node.id,
        focus: { field: ref.path === "" ? undefined : ref.path, elementId: ref.elementId },
      });
      return { found: true, place: "element" };
    }
    case "edge": {
      const edge = project.edges.find((candidate) => candidate.id === ref.edgeId);
      if (!edge) return missing("The wire this is about is no longer on the diagram.");
      // The end the path names (`to`), otherwise the first end, is brought into view.
      const end = ref.path === "to" ? edge.to : edge.from;
      revealNode(indexNodes(project.nodes).has(end.node) ? end.node : (ref.path === "to" ? edge.from : edge.to).node);
      editor().setSelection([], [edge.id]);
      focusCanvas();
      return { found: true, place: "wire" };
    }
    case "project": {
      if (ref.path === "" || ref.path === "nodes") {
        // Something is missing on the diagram as a whole: show all of it.
        if (project.nodes.length > 0) fitToWindow();
        focusCanvas();
        return { found: true, place: "diagram" };
      }
      const slot = projectSlotForPath(ref.path);
      if (slot === undefined) return missing(`This version has no page for this input yet (${ref.path}).`);
      ui().openDialog({ kind: "project", slot, focus: { field: ref.path } });
      return { found: true, place: "page" };
    }
  }
}

/**
 * Bring the user to the place of an input: see the top of this file. When
 * the place no longer exists, or no page holds it, the user is told why and
 * nothing else happens.
 */
export function goToInput(ref: InputRef): GoToResult {
  const result = go(ref);
  if (!result.found) ui().notify(result.reason, "error");
  return result;
}

/**
 * A short name for the place of an input, for a link or a button: the name
 * of the component, the component and the label of the element, "Wire", or
 * the page. `null` when the place no longer exists.
 */
export function describeInput(ref: InputRef, project: Project): string | null {
  switch (ref.target) {
    case "node": {
      const node = ref.nodeId ? indexNodes(project.nodes).get(ref.nodeId) : undefined;
      return node ? node.name || "Component" : null;
    }
    case "element": {
      const holder = ref.elementId ? findElement(project, ref.elementId, ref.nodeId) : null;
      if (!holder) return null;
      const label = holder.element.label.trim();
      return label === "" ? holder.node.name || "Element" : `${holder.node.name} ${label}`.trim();
    }
    case "edge":
      return project.edges.some((edge) => edge.id === ref.edgeId) ? "Wire" : null;
    case "project": {
      if (ref.path === "" || ref.path === "nodes") return "Diagram";
      const slot = projectSlotForPath(ref.path);
      return slot === undefined ? null : (projectDialogTitle(slot) ?? null);
    }
  }
}
