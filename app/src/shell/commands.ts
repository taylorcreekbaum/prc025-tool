// Application commands: what the toolbar, the menus and the keyboard
// shortcuts do. File commands guard unsaved changes and never leave a
// half-loaded document behind.
import { APP_NAME, APP_VERSION } from "../app-info";
import { fitToWindow, focusCanvas, resetView } from "../canvas/bridge";
import { engine, type ReportFormat } from "../engine/api";
import type { ExampleProject, LoadedProject, Project } from "../engine/bindings";
import { checkProjectIntegrity } from "../model/integrity";
import { files, withProjectExtension, type OpenedFile } from "../platform/files";
import { editor, selectDirty, serializeProject, type FileInfo } from "../store/editor";
import { ui } from "../store/ui";
import { describeLoad } from "./loadReport";
import { writeReport } from "./report";

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/** Show an error box and wait until it is dismissed. The text can be copied from it. */
export async function showError(title: string, message: string, detail?: string): Promise<void> {
  await ui().ask({
    title,
    message,
    detail,
    copyText: [title, message, ...(detail ? [detail] : [])].join("\n"),
    tone: "error",
    buttons: [{ id: "ok", label: "OK", primary: true }],
    cancelId: "ok",
    testId: "error-dialog",
  });
}

// One file command at a time (a second Ctrl+O while the picker is open is ignored).
let running: Promise<void> | null = null;
const commandRunning = (): Promise<void> | null => running;

async function exclusive<T>(fallback: T, action: () => Promise<T>): Promise<T> {
  const before = commandRunning();
  if (before) {
    // A command can wait for one thing the page may never hear the end of:
    // the browser's file window, closed without a choice in a browser that
    // does not report it. A new file command means that window is no longer
    // in the way, so that wait is over; without this, New, Open and Save
    // would do nothing until the page is loaded again.
    if (!files.abandonPendingOpen?.()) return fallback;
    await before;
    // Another command may have started in the meantime.
    if (commandRunning()) return fallback;
  }
  let release: () => void = () => undefined;
  running = new Promise<void>((resolve) => {
    release = resolve;
  });
  try {
    return await action();
  } finally {
    running = null;
    release();
  }
}

/** "expected value at line 1" -> "Expected value at line 1": engine messages start in lower case. */
function sentence(message: string): string {
  return message.charAt(0).toUpperCase() + message.slice(1);
}

/**
 * How a save ended. "downloaded": the browser was handed the file as a
 * download, so it is not known whether, or where, it was written. The
 * document is recorded as saved only when `accept` is called.
 */
type WriteResult =
  | { outcome: "saved" | "cancelled" | "failed" }
  | { outcome: "downloaded"; name: string; accept(): void };

/**
 * The text of the project file: the project in the current format, with the
 * application and version that wrote it (`savedBy`; rules, section 20.1,
 * item 4). The document itself keeps the `savedBy` it was opened with.
 */
export function projectFileText(project: Project): string {
  return serializeProject({ ...project, savedBy: { application: APP_NAME, version: APP_VERSION } });
}

async function write(askWhere: boolean): Promise<WriteResult> {
  const { project, file } = editor();
  const text = projectFileText(project);

  // The engine must be able to read the file back. It always can for what
  // the dialogs produce; if it cannot, say so before a file is written that
  // would not open again.
  try {
    await engine.loadProject(text);
  } catch (cause) {
    const answer = await ui().ask({
      title: "The project has a problem",
      message:
        "The engine cannot read this project back as it is now, so the saved file would not open again. " +
        "Undo the last change, or save anyway to keep a copy.",
      detail: sentence(messageOf(cause)),
      tone: "error",
      buttons: [
        { id: "cancel", label: "Cancel", primary: true },
        { id: "save", label: "Save anyway" },
      ],
      cancelId: "cancel",
      testId: "save-check-dialog",
    });
    if (answer !== "save") return { outcome: "cancelled" };
  }

  const existing = askWhere ? undefined : (file.ref ?? file.path);
  try {
    const saved = await files.saveProjectFile(text, withProjectExtension(file.name), existing);
    if (!saved) return { outcome: "cancelled" };
    const accept = () => editor().markSaved({ name: saved.name, path: saved.path, ref: saved.ref }, project);
    if (saved.unconfirmed) {
      ui().notify(`Downloaded ${saved.name}. The browser decides where the file is kept.`);
      return { outcome: "downloaded", name: saved.name, accept };
    }
    accept();
    ui().notify(`Saved ${saved.name}.`);
    return { outcome: "saved" };
  } catch (cause) {
    await showError("The project could not be saved", `"${file.name}" was not written.`, sentence(messageOf(cause)));
    return { outcome: "failed" };
  }
}

/** The Save and Save as commands take a download for a save: there is nothing more to ask. */
async function save(askWhere: boolean): Promise<boolean> {
  const result = await write(askWhere);
  if (result.outcome === "downloaded") result.accept();
  return result.outcome === "saved" || result.outcome === "downloaded";
}

/** Save to the current file; asks where when the document has no file yet. */
export function saveProject(): Promise<boolean> {
  return exclusive(false, () => save(false));
}

export function saveProjectAs(): Promise<boolean> {
  return exclusive(false, () => save(true));
}

/** What happened to the unsaved changes before the document is replaced or the window closes. */
export type UnsavedOutcome = "clean" | "saved" | "discarded" | "cancelled";

/**
 * Ask what to do with unsaved changes. Anything but "cancelled" means it is
 * safe to go on.
 */
export async function resolveUnsavedChanges(): Promise<UnsavedOutcome> {
  const state = editor();
  if (!selectDirty(state)) return "clean";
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
  if (answer === "discard") return "discarded";
  if (answer !== "save") return "cancelled";
  const result = await write(false);
  if (result.outcome === "saved") return "saved";
  if (result.outcome !== "downloaded") return "cancelled";
  // A download may still be waiting for the user (where to keep it, or
  // whether to keep it at all). The document is let go, and counts as saved,
  // only once the user says the file is there; until then it stays as it
  // is, changes, modified mark, recovery copy and all.
  const go = await ui().ask({
    title: "Check the download",
    message:
      `"${result.name}" was handed to the browser as a download. Continue when the file has been saved. ` +
      "If it was not, choose Cancel: the document stays open and its changes stay marked as not saved.",
    buttons: [
      { id: "continue", label: "Continue", primary: true },
      { id: "cancel", label: "Cancel" },
    ],
    cancelId: "cancel",
    testId: "download-dialog",
  });
  if (go !== "continue") return "cancelled";
  result.accept();
  return "saved";
}

/** Resolves true when it is safe to replace the document (saved, or discarded on purpose). */
export async function confirmDiscardChanges(): Promise<boolean> {
  return (await resolveUnsavedChanges()) !== "cancelled";
}

function show(project: Project, file?: FileInfo, modified = false): void {
  editor().loadProject(project, file, modified);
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
      await showError("A new project could not be created", "The engine reported an error.", sentence(messageOf(cause)));
    }
  });
}

/**
 * Load project file text through the loader of the engine (rules, section
 * 20.2): it converts a file of an older format and says what it converted,
 * left out or reset. A file it refuses is not opened: its reason is shown
 * and the current document is left untouched. What the loader does not
 * check (that the diagram hangs together) is checked here; everything that
 * was found is shown in one list the user can read and copy.
 */
export async function loadProjectText(text: string, file: FileInfo): Promise<boolean> {
  let loaded: LoadedProject;
  try {
    loaded = await engine.loadProject(text);
  } catch (cause) {
    await showError("The file could not be opened", `"${file.name}" could not be opened.`, sentence(messageOf(cause)));
    return false;
  }
  const integrity = checkProjectIntegrity(loaded.project);
  const report = describeLoad(file.name, loaded, integrity);
  show(integrity.project, file, report?.modified ?? false);
  if (report) {
    await ui().ask({
      title: report.title,
      message: report.message,
      items: report.items,
      copyText: report.copyText,
      buttons: [{ id: "ok", label: "OK", primary: true }],
      cancelId: "ok",
      testId: "load-report-dialog",
    });
  }
  return true;
}

/** A file picker refused because the click that asked for it was used up (by a save dialog before it). */
function needsNewClick(cause: unknown): boolean {
  return cause instanceof DOMException && (cause.name === "NotAllowedError" || cause.name === "SecurityError");
}

async function pickProjectFile(): Promise<OpenedFile | null> {
  try {
    return await files.openProjectFile();
  } catch (cause) {
    if (!needsNewClick(cause)) throw cause;
  }
  // Browsers open a file picker only in answer to a click. This button is that click.
  const answer = await ui().ask({
    title: "Open a project",
    message: "Choose the file to open.",
    buttons: [
      { id: "choose", label: "Choose file", primary: true },
      { id: "cancel", label: "Cancel" },
    ],
    cancelId: "cancel",
    testId: "open-again-dialog",
  });
  return answer === "choose" ? files.openProjectFile() : null;
}

export function openProject(): Promise<void> {
  return exclusive(undefined, async () => {
    if (!(await confirmDiscardChanges())) return;
    let opened: OpenedFile | null;
    try {
      opened = await pickProjectFile();
    } catch (cause) {
      await showError("The file could not be opened", "The file could not be read.", sentence(messageOf(cause)));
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

/**
 * Write the evidence report in `format` (one of `engine.reportFormats()`)
 * and ask where to keep it. Resolves true when a file was written; what went
 * wrong is shown in an error box.
 */
export function exportReport(format: ReportFormat): Promise<boolean> {
  return exclusive(false, async () => {
    const { project, file } = editor();
    try {
      // Loaded when first needed: drawing the diagram as a document is not part of start-up.
      const { diagramSvg } = await import("../canvas/export");
      const saved = await writeReport(project, file.name, format, {
        engine,
        files,
        diagramSvg: (drawn) => diagramSvg(drawn).svg,
      });
      if (!saved) return false;
      ui().notify(
        saved.unconfirmed ? `Downloaded ${saved.name}. The browser decides where the file is kept.` : `Saved ${saved.name}.`,
      );
      return true;
    } catch (cause) {
      await showError("The report could not be written", `No ${format.label} was written.`, sentence(messageOf(cause)));
      return false;
    }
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
