// Renders the property dialog that is open (see ui.dialog) and connects it
// to the store: a commit is one undo step.
import { useCallback, useEffect } from "react";
import { focusCanvas } from "../canvas/bridge";
import type { Node, Project } from "../engine/bindings";
import { indexNodes } from "../model/geometry";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { preloadEngineParts } from "./engineParts";
import { getComponentDialog, getProjectDialog } from "./registry";

export function DialogHost() {
  const request = useUi((state) => state.dialog);
  const project = useEditor((state) => state.project);

  const close = useCallback(() => ui().closeDialog(), []);
  const commitNode = useCallback((next: Node) => editor().updateNode(next), []);
  const commitProject = useCallback((next: Project) => editor().updateProject(next), []);

  // The empty parts of the engine are asked for once, ahead of the first dialog.
  useEffect(preloadEngineParts, []);

  // When a dialog closes and nothing holds the focus (the control that opened
  // it is gone, a context menu item for example), the diagram takes it so the
  // keyboard shortcuts keep working.
  const open = request !== null;
  // A request nothing can show (the component is gone, the slot is empty)
  // must not stay behind as an invisible open dialog.
  const showable =
    request === null ||
    (request.kind === "component"
      ? indexNodes(project.nodes).has(request.nodeId)
      : getProjectDialog(request.kind === "project" ? request.slot : request.kind) !== undefined);
  useEffect(() => {
    if (!showable) close();
  }, [showable, close]);
  useEffect(() => {
    if (open) return;
    const active = document.activeElement;
    if (!active || active === document.body) focusCanvas();
  }, [open]);

  if (!request) return null;

  if (request.kind === "component") {
    const node = indexNodes(project.nodes).get(request.nodeId);
    if (!node) return null;
    const ComponentDialog = getComponentDialog(node.component.type);
    return (
      <ComponentDialog
        key={node.id}
        node={node}
        project={project}
        focus={request.focus}
        onCommit={commitNode}
        onClose={close}
      />
    );
  }

  const slot = request.kind === "project" ? request.slot : request.kind;
  const ProjectDialog = getProjectDialog(slot);
  if (!ProjectDialog) return null;
  return <ProjectDialog key={slot} project={project} focus={request.focus} onCommit={commitProject} onClose={close} />;
}
