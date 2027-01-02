// Start-up: theme, engine data, evaluation loop, crash-recovery draft, window
// title and close guard, keyboard shortcuts, and the test hook of the web build.
import { APP_NAME } from "./app-info";
import type { IncompleteComponent } from "./dialogs/defaults";
import { engine, type ReportFormat } from "./engine/api";
import type { Catalog, Component, Evaluation, ExampleProject, InputRef, Project } from "./engine/bindings";
import { checkProjectIntegrity } from "./model/integrity";
import { platformWindow } from "./platform/window";
import { exportReport, resolveUnsavedChanges } from "./shell/commands";
import { goToInput } from "./shell/goto";
import { installShortcuts } from "./shell/shortcuts";
import {
  abandonedDrafts,
  browserLocks,
  claimDraftKey,
  clearDraft,
  confirmClose,
  isBlankProject,
  startDraftAutosave,
  type DraftAutosave,
} from "./store/draft";
import { DEFAULT_FILE_NAME, editor, editorStore, selectDirty } from "./store/editor";
import { startEvaluation } from "./store/evaluation";
import { ui, uiStore, type DialogRequest, type Theme } from "./store/ui";

export { APP_NAME } from "./app-info";

/** Hook for end-to-end tests (web build only). */
export interface TestHook {
  getProject(): Project;
  /** Replace the document (as "open" does, without the file dialog). */
  loadProject(project: Project): void;
  getEvaluation(): Evaluation | null;
  /** Show an evaluation as if the engine had returned it (until the project changes next). */
  setEvaluation(evaluation: Evaluation): void;
  /** Open a property dialog. */
  openDialog(request: DialogRequest): void;
  /** Go to the place of an input, as a click on a finding does (shell/goto.ts). True when the place exists. */
  goToInput(ref: InputRef): boolean;
  /** The reference data of the engine the editor holds (element templates, field descriptions). */
  catalog(): Catalog | null;
  /** Number of undo steps recorded, and whether a drag is recorded as still going on. */
  history(): { undo: number; redo: number; gestureOpen: boolean };
  /** The diagram as the standalone SVG the report uses. */
  diagramSvg(): Promise<string>;
  /** A component with what was left out filled in by the engine, as a dialog asks for it (dialogs/defaults.ts). */
  completeComponent(partial: { type: Component["type"] } & Record<string, unknown>): Promise<Component>;
  /** The report formats of this build, and the Export report command for one of them (true when a file was written). */
  reportFormats(): Promise<ReportFormat[]>;
  exportReport(format: ReportFormat): Promise<boolean>;
}

declare global {
  interface Window {
    __prc025?: TestHook;
  }
}

function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.colorScheme = theme;
}

/** Theme first, synchronously, so the first paint has the right colours. */
export function startTheme(): void {
  applyTheme(ui().theme);
  uiStore.subscribe((state, previous) => {
    if (state.theme !== previous.theme) applyTheme(state.theme);
  });
  if (typeof window.matchMedia === "function") {
    window
      .matchMedia("(prefers-color-scheme: dark)")
      .addEventListener("change", (event) => ui().followSystemTheme(event.matches ? "dark" : "light"));
  }
}

function syncTitle(): void {
  const title = () => {
    const state = editor();
    return `${state.file.name}${selectDirty(state) ? " (modified)" : ""} – ${APP_NAME}`;
  };
  let current = title();
  platformWindow.setTitle(current);
  editorStore.subscribe(() => {
    const next = title();
    if (next === current) return;
    current = next;
    platformWindow.setTitle(next);
  });
}

function sessionStore(): Pick<Storage, "getItem" | "setItem"> | null {
  try {
    return typeof sessionStorage === "undefined" ? null : sessionStorage;
  } catch {
    return null;
  }
}

/**
 * Offer to restore work that was not saved when a window last closed: this
 * window's own draft (after a reload) and drafts no open window is working on.
 */
async function offerDrafts(empty: Project, ownKey: string, autosave: DraftAutosave): Promise<void> {
  const drafts = await abandonedDrafts(ownKey, undefined, browserLocks());
  for (const draft of drafts) {
    let project: Project;
    try {
      // A draft is read as a file is: through the loader of the engine.
      project = checkProjectIntegrity((await engine.loadProject(draft.projectJson)).project).project;
    } catch {
      clearDraft(draft.key);
      continue;
    }
    if (isBlankProject(project, empty)) {
      clearDraft(draft.key);
      continue;
    }
    const saved = draft.savedAt ? new Date(draft.savedAt) : null;
    const when = saved && !Number.isNaN(saved.getTime()) ? ` from ${saved.toLocaleString()}` : "";
    const answer = await ui().ask({
      title: "Restore unsaved work",
      message: `Unsaved work${when} was found${draft.fileName ? ` ("${draft.fileName}")` : ""}. Restore it?`,
      buttons: [
        { id: "restore", label: "Restore", primary: true },
        { id: "discard", label: "Discard" },
      ],
      cancelId: "discard",
      testId: "restore-dialog",
    });
    if (answer !== "restore") {
      clearDraft(draft.key);
      continue;
    }
    editor().loadProject(project, { name: draft.fileName || DEFAULT_FILE_NAME }, true);
    // The work now belongs to this window: store it under this window's key
    // before the copy it came from is removed.
    autosave.flush();
    if (draft.key !== ownKey) clearDraft(draft.key);
    return; // the other drafts, if any, are offered the next time
  }
}

export async function boot(): Promise<void> {
  try {
    const [version, defaults, empty, catalog] = await Promise.all([
      engine.version(),
      engine.defaultComponents(),
      engine.newProject(),
      engine.catalog(),
    ]);
    let examples: ExampleProject[] = [];
    try {
      examples = await engine.exampleProjects();
    } catch {
      // The examples are optional; the editor works without them.
    }
    editor().setEngineInfo(defaults, version, catalog);
    editor().loadProject(empty);
    ui().setExamples(examples);

    startEvaluation(editorStore, engine);
    syncTitle();

    const draftKey = await claimDraftKey(sessionStore(), browserLocks());
    const autosave = startDraftAutosave(editorStore, draftKey);
    // A window that goes away (closed, reloaded, the tab discarded) gets no
    // chance to run a timer: bring the draft up to date while it still can.
    const flushDraft = () => autosave.flush();
    window.addEventListener("pagehide", flushDraft);
    window.addEventListener("beforeunload", flushDraft);
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") flushDraft();
    });

    platformWindow.installCloseGuard({
      isDirty: () => selectDirty(editor()),
      // "Do not save" means it: the next start must not offer the work again.
      confirmDiscard: () => confirmClose(resolveUnsavedChanges, autosave),
    });
    installShortcuts();

    // A message about something that went wrong is out of date once the
    // diagram has changed again.
    editorStore.subscribe((state, previous) => {
      if (state.past !== previous.past && ui().notice?.tone === "error") ui().clearNotice();
    });

    if (import.meta.env.MODE === "web") {
      window.__prc025 = {
        getProject: () => editor().project,
        loadProject: (project) => editor().loadProject(project),
        getEvaluation: () => editor().evaluation,
        setEvaluation: (evaluation) => editor().setEvaluation(evaluation),
        openDialog: (request) => ui().openDialog(request),
        goToInput: (ref) => goToInput(ref).found,
        catalog: () => editor().catalog,
        history: () => ({
          undo: editor().past.length,
          redo: editor().future.length,
          gestureOpen: editor().gestureBase !== null,
        }),
        diagramSvg: async () => (await import("./canvas/export")).diagramSvg(editor().project).svg,
        completeComponent: async (partial) =>
          (await import("./dialogs/defaults")).completeComponent(partial as IncompleteComponent<Component["type"]>),
        reportFormats: () => engine.reportFormats(),
        exportReport: (format) => exportReport(format),
      };
    }

    ui().setReady();
    await offerDrafts(empty, draftKey, autosave);
  } catch (cause) {
    ui().setFatal(cause instanceof Error ? cause.message : String(cause));
  }
}
