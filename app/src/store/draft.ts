// Crash-recovery draft. While the document has unsaved changes a copy is kept
// in localStorage (debounced); it is removed when the document is saved or
// replaced. At start-up a draft that differs from an empty project is offered
// for restoring.
import type { Project } from "../engine/bindings";
import { selectDirty, serializeProject, type EditorStore } from "./editor";

export const DRAFT_KEY = "prc025.draft.v1";
export const DRAFT_DELAY_MS = 800;

export interface Draft {
  fileName: string;
  savedAt: string;
  /** The project file text (not yet normalised by the engine). */
  projectJson: string;
}

export interface DraftStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

function storage(): DraftStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** The stored draft, or `null` when there is none or it cannot be read. */
export function readDraft(store: DraftStorage | null = storage()): Draft | null {
  if (!store) return null;
  try {
    const raw = store.getItem(DRAFT_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<Draft>;
    if (typeof parsed.projectJson !== "string" || parsed.projectJson.length === 0) return null;
    return {
      fileName: typeof parsed.fileName === "string" ? parsed.fileName : "",
      savedAt: typeof parsed.savedAt === "string" ? parsed.savedAt : "",
      projectJson: parsed.projectJson,
    };
  } catch {
    return null;
  }
}

export function clearDraft(store: DraftStorage | null = storage()): void {
  try {
    store?.removeItem(DRAFT_KEY);
  } catch {
    // Storage may be unavailable (private mode); a draft is best effort.
  }
}

export function writeDraft(project: Project, fileName: string, store: DraftStorage | null = storage()): void {
  if (!store) return;
  const draft: Draft = { fileName, savedAt: new Date().toISOString(), projectJson: serializeProject(project) };
  try {
    store.setItem(DRAFT_KEY, JSON.stringify(draft));
  } catch {
    // Quota exceeded or storage unavailable: nothing useful to do.
  }
}

/** True when a project has no content worth restoring. */
export function isBlankProject(project: Project, empty: Project): boolean {
  return JSON.stringify(project) === JSON.stringify(empty);
}

/**
 * Keep the draft in step with the document. Returns a function that stops it.
 */
export function startDraftAutosave(
  editorStore: EditorStore,
  store: DraftStorage | null = storage(),
  delayMs: number = DRAFT_DELAY_MS,
): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null;

  const flush = () => {
    timer = null;
    const state = editorStore.getState();
    if (state.gestureBase) {
      timer = setTimeout(flush, delayMs);
      return;
    }
    if (selectDirty(state)) writeDraft(state.project, state.file.name, store);
    else clearDraft(store);
  };

  const unsubscribe = editorStore.subscribe((state, previous) => {
    if (state.project === previous.project && state.cleanProject === previous.cleanProject) return;
    if (!selectDirty(state)) {
      // Saved or replaced: the draft is obsolete right away.
      if (timer !== null) clearTimeout(timer);
      timer = null;
      clearDraft(store);
      return;
    }
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(flush, delayMs);
  });

  return () => {
    unsubscribe();
    if (timer !== null) clearTimeout(timer);
  };
}
