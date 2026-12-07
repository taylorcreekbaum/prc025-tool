// Start-up: theme, engine data, evaluation loop, crash-recovery draft, window
// title and close guard, keyboard shortcuts, and the test hook of the web build.
import { engine } from "./engine/api";
import type { Evaluation, ExampleProject, Project } from "./engine/bindings";
import { platformWindow } from "./platform/window";
import { confirmDiscardChanges } from "./shell/commands";
import { installShortcuts } from "./shell/shortcuts";
import { clearDraft, isBlankProject, readDraft, startDraftAutosave } from "./store/draft";
import { DEFAULT_FILE_NAME, editor, editorStore, selectDirty } from "./store/editor";
import { startEvaluation } from "./store/evaluation";
import { ui, uiStore, type Theme } from "./store/ui";

export const APP_NAME = "PRC-025 Loadability Studio";

/** Hook for end-to-end tests (web build only). */
export interface TestHook {
  getProject(): Project;
  /** Replace the document (as "open" does, without the file dialog). */
  loadProject(project: Project): void;
  getEvaluation(): Evaluation | null;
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

/** Offer to restore work that was not saved when the application last closed. */
async function offerDraft(empty: Project): Promise<void> {
  const draft = readDraft();
  if (!draft) return;
  let project: Project;
  try {
    project = await engine.normalizeProject(draft.projectJson);
  } catch {
    clearDraft();
    return;
  }
  if (isBlankProject(project, empty)) {
    clearDraft();
    return;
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
  if (answer === "restore") {
    editor().loadProject(project, { name: draft.fileName || DEFAULT_FILE_NAME }, true);
  } else {
    clearDraft();
  }
}

export async function boot(): Promise<void> {
  try {
    const [version, defaults, empty] = await Promise.all([
      engine.version(),
      engine.defaultComponents(),
      engine.newProject(),
    ]);
    let examples: ExampleProject[] = [];
    try {
      examples = await engine.exampleProjects();
    } catch {
      // The examples are optional; the editor works without them.
    }
    editor().setEngineInfo(defaults, version);
    editor().loadProject(empty);
    ui().setExamples(examples);

    startEvaluation(editorStore, engine);
    syncTitle();
    platformWindow.installCloseGuard({
      isDirty: () => selectDirty(editor()),
      confirmDiscard: confirmDiscardChanges,
    });
    installShortcuts();

    if (import.meta.env.MODE === "web") {
      window.__prc025 = {
        getProject: () => editor().project,
        loadProject: (project) => editor().loadProject(project),
        getEvaluation: () => editor().evaluation,
      };
    }

    ui().setReady();
    await offerDraft(empty);
    startDraftAutosave(editorStore);
  } catch (cause) {
    ui().setFatal(cause instanceof Error ? cause.message : String(cause));
  }
}
