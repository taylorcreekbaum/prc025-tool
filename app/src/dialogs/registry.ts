// Which dialog opens for what.
//
// Component dialogs: one per `Component` type, registered by the modules in
// dialogs/components (loaded once from main.tsx through
// dialogs/components/index.ts). A type without a registered dialog opens
// GenericDialog.
//
// Project dialogs: any number of named slots, filled by
// dialogs/project/index.ts. Two slots have a fixed place in the toolbar,
// "projectInfo" and "studySettings"; until they are filled the placeholders
// below are shown. A slot registered under another name with a `button`
// gets a toolbar button after those two.
import type { ComponentType as ReactComponent, ReactNode } from "react";
import type { Node, Project } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import type { DialogFocus } from "../store/ui";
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
  /**
   * Where to put the focus when the dialog opens: set when the dialog was
   * opened from a finding in the results. Pass it to `<Dialog initialFocus>`;
   * a dialog that shows one protection element at a time first selects
   * `focus.elementId`.
   */
  focus?: DialogFocus;
  onCommit(next: Node): void;
  onClose(): void;
}

export type ComponentDialog = ReactComponent<ComponentDialogProps>;

/** Props of the project-level dialogs (same draft / commit-once contract). */
export interface ProjectDialogProps {
  project: Project;
  /** Where to put the focus when the dialog opens (see `ComponentDialogProps.focus`). */
  focus?: DialogFocus;
  /** Commit the next project (only `info` and `study` are expected to change). */
  onCommit(next: Project): void;
  onClose(): void;
}

export type ProjectDialog = ReactComponent<ProjectDialogProps>;
/** The two slots with a fixed toolbar button. Other slots are named freely. */
export type ProjectDialogSlot = "projectInfo" | "studySettings";

/** Toolbar button of a project dialog registered under a name of its own. */
export interface ProjectDialogButton {
  /** Accessible name, tooltip and text of the button. */
  label: string;
  icon?: ReactNode;
}

export interface ProjectDialogEntry {
  slot: string;
  dialog: ProjectDialog;
  button?: ProjectDialogButton;
}

const componentDialogs = new Map<ComponentType, ComponentDialog>();

const projectDialogs = new Map<string, ProjectDialogEntry>([
  ["projectInfo", { slot: "projectInfo", dialog: ProjectInfoPlaceholder }],
  ["studySettings", { slot: "studySettings", dialog: StudySettingsPlaceholder }],
]);

const FIXED_SLOTS: ReadonlySet<string> = new Set<ProjectDialogSlot>(["projectInfo", "studySettings"]);
let extraSlots: readonly ProjectDialogEntry[] = [];
const listeners = new Set<() => void>();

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

/**
 * Fill a project dialog slot (replaces what was registered under the name,
 * the placeholder included). With `button`, a slot other than the two fixed
 * ones gets a toolbar button; open any slot from code with
 * `ui().openDialog({ kind: "project", slot })`.
 */
export function registerProjectDialog(slot: string, dialog: ProjectDialog, button?: ProjectDialogButton): void {
  projectDialogs.set(slot, { slot, dialog, button });
  extraSlots = [...projectDialogs.values()].filter((entry) => !FIXED_SLOTS.has(entry.slot) && entry.button);
  for (const listener of listeners) listener();
}

/** The dialog registered for a slot, or `undefined` for a name nothing was registered under. */
export function getProjectDialog(slot: string): ProjectDialog | undefined {
  return projectDialogs.get(slot)?.dialog;
}

/** Project dialogs with a toolbar button of their own, in registration order. The array changes only when the list does. */
export function extraProjectDialogs(): readonly ProjectDialogEntry[] {
  return extraSlots;
}

/** Be told when `extraProjectDialogs()` changes (for `useSyncExternalStore`). */
export function subscribeProjectDialogs(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
