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
//
// A project dialog (a page of the study) also says which inputs of the
// project it holds, as field paths (rules, section 19): `registerProjectPaths`.
// A diagnostic, a missing input or a value of a result that names such a path
// opens that dialog on its field (shell/goto.ts).
import type { ComponentType as ReactComponent, ReactNode } from "react";
import type { Node, Project } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import type { DialogFocus } from "../store/ui";
import { pathAncestors } from "./focus";
import { GenericDialog } from "./GenericDialog";
import {
  BasisRecordPlaceholder,
  OperatingConfigurationsPlaceholder,
  ProjectInfoPlaceholder,
  StudySettingsPlaceholder,
} from "./placeholders";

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
  /** Commit the next project: the part of it this dialog holds changed, the rest as given. One undo step. */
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
  /** What the dialog is called where a link leads to it ("Study settings"). */
  title: string;
}

const componentDialogs = new Map<ComponentType, ComponentDialog>();

/** Slot of the page of the operating configurations (rules, section 7). */
export const OPERATING_CONFIGURATIONS_SLOT = "operatingConfigurations";
/** Slot of the page of the basis record: the assumptions and notes of the user (rules, section 22.4). */
export const BASIS_RECORD_SLOT = "basisRecord";

const projectDialogs = new Map<string, ProjectDialogEntry>([
  ["projectInfo", { slot: "projectInfo", dialog: ProjectInfoPlaceholder, title: "Project information" }],
  ["studySettings", { slot: "studySettings", dialog: StudySettingsPlaceholder, title: "Study settings" }],
  [
    OPERATING_CONFIGURATIONS_SLOT,
    { slot: OPERATING_CONFIGURATIONS_SLOT, dialog: OperatingConfigurationsPlaceholder, title: "Operating configurations" },
  ],
  [BASIS_RECORD_SLOT, { slot: BASIS_RECORD_SLOT, dialog: BasisRecordPlaceholder, title: "Assumptions and notes" }],
]);

/** Field path on the project -> slot of the dialog that holds the inputs at and below it. */
const projectPaths = new Map<string, string>([
  ["info", "projectInfo"],
  ["study", "studySettings"],
  ["operatingConfigurations", OPERATING_CONFIGURATIONS_SLOT],
  ["assumptions", BASIS_RECORD_SLOT],
  ["basisNotes", BASIS_RECORD_SLOT],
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
  // A slot keeps its name when its dialog is replaced; a new one is called as its button is.
  const title = button?.label ?? projectDialogs.get(slot)?.title ?? slot;
  projectDialogs.set(slot, { slot, dialog, button, title });
  extraSlots = [...projectDialogs.values()].filter((entry) => !FIXED_SLOTS.has(entry.slot) && entry.button);
  for (const listener of listeners) listener();
}

/**
 * Say which inputs of the project the dialog of `slot` holds: field paths
 * (rules, section 19, target `project`), each standing for itself and for
 * everything below it (`operatingConfigurations` covers
 * `operatingConfigurations.changes[2].realPower[0].mw`). A path registered
 * before goes to the new slot. Inside the dialog every field carries its own
 * path (`field` of the form fields, see focus.ts).
 */
export function registerProjectPaths(slot: string, paths: readonly string[]): void {
  for (const path of paths) projectPaths.set(path, slot);
}

/**
 * The slot of the dialog that holds the input at a field path of the
 * project: the one registered for the path or for the nearest path it lies
 * within. `undefined` when no dialog holds it.
 */
export function projectSlotForPath(path: string): string | undefined {
  for (const candidate of pathAncestors(path)) {
    const slot = projectPaths.get(candidate);
    if (slot !== undefined) return slot;
  }
  return undefined;
}

/** What the dialog of a slot is called, or `undefined` for a name nothing was registered under. */
export function projectDialogTitle(slot: string): string | undefined {
  return projectDialogs.get(slot)?.title;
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
