// Renders the property dialog that is open (see ui.dialog) and connects it
// to the store: a commit is one undo step.
import { useCallback } from "react";
import type { Node, Project } from "../engine/bindings";
import { indexNodes } from "../model/geometry";
import { editor, useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";
import { getComponentDialog, getProjectDialog } from "./registry";

export function DialogHost() {
  const request = useUi((state) => state.dialog);
  const project = useEditor((state) => state.project);

  const close = useCallback(() => ui().closeDialog(), []);
  const commitNode = useCallback((next: Node) => editor().updateNode(next), []);
  const commitProject = useCallback((next: Project) => editor().updateProject(next), []);

  if (!request) return null;

  if (request.kind === "component") {
    const node = indexNodes(project.nodes).get(request.nodeId);
    if (!node) return null;
    const ComponentDialog = getComponentDialog(node.component.type);
    return <ComponentDialog key={node.id} node={node} project={project} onCommit={commitNode} onClose={close} />;
  }

  const ProjectDialog = getProjectDialog(request.kind);
  return <ProjectDialog key={request.kind} project={project} onCommit={commitProject} onClose={close} />;
}
