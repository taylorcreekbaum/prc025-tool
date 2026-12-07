// Application commands: what the toolbar, the menus and the keyboard
// shortcuts do. File commands guard unsaved changes and never leave a
// half-loaded document behind.
import { fitToWindow, focusCanvas, resetView } from "../canvas/bridge";
import { engine } from "../engine/api";
import type { ExampleProject, Project } from "../engine/bindings";
import { files, withProjectExtension } from "../platform/files";
import { editor, selectDirty, serializeProject, type FileInfo } from "../store/editor";
import { ui } from "../store/ui";

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/** Show an error box and wait until it is dismissed. */
export async function showError(title: string, message: string, detail?: string): Promise<void> {
  await ui().ask({
    title,
    message,
    detail,
    tone: "error",
    buttons: [{ id: "ok", label: "OK", primary: true }],
    cancelId: "ok",
    testId: "error-dialog",
  });
}

// One file command at a time (a second Ctrl+O while the picker is open is ignored).
let busy = false;

async function exclusive<T>(fallback: T, action: () => Promise<T>): Promise<T> {
  if (busy) return fallback;
  busy = true;
  try {
    return await action();
  } finally {
    busy = false;
  }
}

async function write(askWhere: boolean): Promise<boolean> {
  const { project, file } = editor();
  const text = serializeProject(project);
  const existing = askWhere ? undefined : (file.ref ?? file.path);
  try {
    const saved = await files.saveProjectFile(text, withProjectExtension(file.name), existing);
    if (!saved) return false;
    editor().markSaved({ name: saved.name, path: saved.path, ref: saved.ref }, project);
    ui().notify(`Saved ${saved.name}.`);
    return true;
  } catch (cause) {
    await showError("The project could not be saved", `"${file.name}" was not written.`, messageOf(cause));
    return false;
  }
}

/** Save to the current file; asks where when the document has no file yet. */
export function saveProject(): Promise<boolean> {
  return exclusive(false, () => write(false));
}

export function saveProjectAs(): Promise<boolean> {
  return exclusive(false, () => write(true));
}

/**
 * Ask what to do with unsaved changes before the document is replaced.
 * Resolves true when it is safe to go on (saved, or discarded on purpose).
 */
export async function confirmDiscardChanges(): Promise<boolean> {
  const state = editor();
  if (!selectDirty(state)) return true;
  const answer = await ui().ask({
    title: "Unsaved changes",
    message: `"${state.file.name}" has changes that are not saved. Save them first?`,
    buttons: [
      { id: "save", label: "Save", primary: true },
      { id: "discard", label: "Do not save" },
      { id: "cancel", label: "Cancel" },
    ],
    cancelId: "cancel",
    testId: "unsaved-dialog",
  });
  if (answer === "save") return write(false);
  return answer === "discard";
}

function show(project: Project, file?: FileInfo): void {
  editor().loadProject(project, file);
  // Let React Flow take in the new nodes before fitting them.
  requestAnimationFrame(() => {
    if (project.nodes.length > 0) fitToWindow();
    else resetView();
    focusCanvas();
  });
}

export function newProject(): Promise<void> {
  return exclusive(undefined, async () => {
    if (!(await confirmDiscardChanges())) return;
    try {
      show(await engine.newProject());
    } catch (cause) {
      await showError("A new project could not be created", "The engine reported an error.", messageOf(cause));
    }
  });
}

/**
 * Load project file text. The engine checks and completes it; on a bad file
 * its message is shown and the current document is left untouched.
 */
export async function loadProjectText(text: string, file: FileInfo): Promise<boolean> {
  let project: Project;
  try {
    project = await engine.normalizeProject(text);
  } catch (cause) {
    await showError("The file could not be opened", `"${file.name}" is not a valid project file.`, messageOf(cause));
    return false;
  }
  show(project, file);
  return true;
}

export function openProject(): Promise<void> {
  return exclusive(undefined, async () => {
    if (!(await confirmDiscardChanges())) return;
    let opened;
    try {
      opened = await files.openProjectFile();
    } catch (cause) {
      await showError("The file could not be opened", "The file could not be read.", messageOf(cause));
      return;
    }
    if (!opened) return;
    await loadProjectText(opened.text, { name: opened.name, path: opened.path, ref: opened.ref });
  });
}

export function openExample(example: ExampleProject): Promise<void> {
  return exclusive(undefined, async () => {
    if (!(await confirmDiscardChanges())) return;
    // Examples are loaded as new, unsaved-to-disk documents with their own name.
    show(structuredClone(example.project), { name: withProjectExtension(example.title) });
  });
}

// --- editing commands ---------------------------------------------------------

/** Open the property dialog of the selected component (exactly one selected). */
export function openSelectedProperties(): boolean {
  const { selection } = editor();
  if (selection.nodes.size !== 1) return false;
  const [nodeId] = [...selection.nodes];
  if (!nodeId) return false;
  ui().openDialog({ kind: "component", nodeId });
  return true;
}

export function copySelection(): void {
  const count = editor().copy();
  if (count > 0) ui().notify(`Copied ${count} component${count === 1 ? "" : "s"}.`);
}

export function cutSelection(): void {
  editor().cut();
}

export function pasteClipboard(at?: { x: number; y: number }): void {
  editor().paste(at);
}
