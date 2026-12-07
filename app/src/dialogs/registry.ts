// Which dialog opens for what.
//
// Component dialogs: one per `Component` type, registered by the modules in
// dialogs/components (loaded once from main.tsx through
// dialogs/components/index.ts). A type without a registered dialog opens
// GenericDialog.
//
// Project dialogs: two slots opened from the toolbar, "projectInfo" and
// "studySettings", filled by dialogs/project/index.ts. Until then the
// placeholders below are shown.
import type { ComponentType as ReactComponent } from "react";
import type { Node, Project } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import { GenericDialog } from "./GenericDialog";
import { ProjectInfoPlaceholder, StudySettingsPlaceholder } from "./placeholders";

/**
 * Props of every component property dialog.
 *
 * The dialog edits its own draft of `node` and calls `onCommit` with the
 * complete next node: once for OK (followed by `onClose`), once per Apply.
 * Each commit is one undo step; a commit equal to the stored node is ignored.
 * Cancel calls only `onClose`.
 */
export interface ComponentDialogProps {
  /** The node being edited, as stored (it follows the document after Apply). */
  node: Node;
  /** The whole project, for look-ups (CTs and VTs wired to a relay, bus voltages, names in use). */
  project: Project;
  onCommit(next: Node): void;
  onClose(): void;
}

export type ComponentDialog = ReactComponent<ComponentDialogProps>;

/** Props of the project-level dialogs (same draft / commit-once contract). */
export interface ProjectDialogProps {
  project: Project;
  /** Commit the next project (only `info` and `study` are expected to change). */
  onCommit(next: Project): void;
  onClose(): void;
}

export type ProjectDialog = ReactComponent<ProjectDialogProps>;
export type ProjectDialogSlot = "projectInfo" | "studySettings";

const componentDialogs = new Map<ComponentType, ComponentDialog>();

const projectDialogs: Record<ProjectDialogSlot, ProjectDialog> = {
  projectInfo: ProjectInfoPlaceholder,
  studySettings: StudySettingsPlaceholder,
};

/** Register the property dialog of a component type (replaces an earlier registration). */
export function registerComponentDialog(type: ComponentType, dialog: ComponentDialog): void {
  componentDialogs.set(type, dialog);
}

/** The dialog for a component type: the registered one, or GenericDialog. */
export function getComponentDialog(type: ComponentType): ComponentDialog {
  return componentDialogs.get(type) ?? GenericDialog;
}

export function hasComponentDialog(type: ComponentType): boolean {
  return componentDialogs.has(type);
}

/** Fill a project dialog slot (replaces the placeholder). */
export function registerProjectDialog(slot: ProjectDialogSlot, dialog: ProjectDialog): void {
  projectDialogs[slot] = dialog;
}

export function getProjectDialog(slot: ProjectDialogSlot): ProjectDialog {
  return projectDialogs[slot];
}
