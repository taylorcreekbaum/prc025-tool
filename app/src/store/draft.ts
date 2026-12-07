// Crash-recovery draft. While the document has unsaved changes a copy is kept
// in localStorage; it is removed when the document is saved or replaced. At
// start-up, drafts that no open window is working on are offered for
// restoring.
//
// Every window (browser tab, desktop window) keeps its draft under its own
// key, so two windows never overwrite or delete each other's draft. A window
// holds a Web Lock for as long as it lives; a draft whose window no longer
// holds its lock was left behind by a window that closed or crashed.
import type { Project } from "../engine/bindings";
import { selectDirty, serializeProject, type EditorStore } from "./editor";

/**
 * Prefix of all draft keys. Used alone it is the key of versions that kept a
 * single draft for all windows; such a draft is still offered.
 */
export const DRAFT_KEY = "prc025.draft.v1";
export const DRAFT_DELAY_MS = 800;
const WINDOW_ID_KEY = "prc025.window";

export interface Draft {
  fileName: string;
  savedAt: string;
  /** The project file text (not yet normalised by the engine). */
  projectJson: string;
}

/** A draft together with the key it is stored under. */
export interface StoredDraft extends Draft {
  key: string;
}

export interface DraftStorage {
  readonly length: number;
  key(index: number): string | null;
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

/** Who else is alive: one named lock per window. */
export interface WindowLocks {
  /** Take the lock for the life of this window. False when another window holds it. */
  hold(name: string): Promise<boolean>;
  /** Names of the locks held right now, or `null` when that cannot be told. */
  held(): Promise<ReadonlySet<string> | null>;
}

function storage(): DraftStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** The key of a window's draft. */
export function draftKey(windowId: string): string {
  return `${DRAFT_KEY}.${windowId}`;
}

function lockName(key: string): string {
  return `lock.${key}`;
}

/** Web Locks of the browser, or `null` where they do not exist (old browsers, pages not served over HTTPS). */
export function browserLocks(): WindowLocks | null {
  if (typeof navigator === "undefined" || !("locks" in navigator) || !navigator.locks) return null;
  const locks = navigator.locks;
  return {
    hold: (name) =>
      new Promise<boolean>((resolve) => {
        locks
          .request(name, { ifAvailable: true }, (lock) => {
            resolve(lock !== null);
            // Keep the lock until the page goes away.
            return lock === null ? undefined : new Promise<void>(() => undefined);
          })
          .catch(() => resolve(false));
      }),
    held: async () => {
      try {
        const state = await locks.query();
        return new Set((state.held ?? []).map((lock) => lock.name ?? ""));
      } catch {
        return null;
      }
    },
  };
}

function randomId(): string {
  const random =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
  return random.replace(/-/g, "").slice(0, 16);
}

/**
 * The draft key of this window. The window id lives in sessionStorage, so a
 * reload keeps it (and finds its own draft again). A duplicated tab starts
 * with a copy of the id: the lock tells, and the copy takes a new one.
 */
export async function claimDraftKey(
  session: Pick<Storage, "getItem" | "setItem"> | null,
  locks: WindowLocks | null,
  newId: () => string = randomId,
): Promise<string> {
  let id: string | null = null;
  try {
    id = session?.getItem(WINDOW_ID_KEY) ?? null;
  } catch {
    id = null;
  }
  const remember = (value: string) => {
    try {
      session?.setItem(WINDOW_ID_KEY, value);
    } catch {
      // Without sessionStorage a reload starts a new window id; its old draft is then offered as left behind.
    }
  };
  if (!id || !/^[\w-]{1,64}$/.test(id)) {
    id = newId();
    remember(id);
  }
  if (locks && !(await locks.hold(lockName(draftKey(id))))) {
    id = newId();
    remember(id);
    await locks.hold(lockName(draftKey(id)));
  }
  return draftKey(id);
}

function parseDraft(raw: string | null): Draft | null {
  if (!raw) return null;
  try {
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

/** The draft stored under a key, or `null` when there is none or it cannot be read. */
export function readDraft(key: string, store: DraftStorage | null = storage()): Draft | null {
  if (!store) return null;
  try {
    return parseDraft(store.getItem(key));
  } catch {
    return null;
  }
}

export function clearDraft(key: string, store: DraftStorage | null = storage()): void {
  try {
    store?.removeItem(key);
  } catch {
    // Storage may be unavailable (private mode); a draft is best effort.
  }
}

export function writeDraft(
  project: Project,
  fileName: string,
  key: string,
  store: DraftStorage | null = storage(),
): void {
  if (!store) return;
  const draft: Draft = { fileName, savedAt: new Date().toISOString(), projectJson: serializeProject(project) };
  try {
    store.setItem(key, JSON.stringify(draft));
  } catch {
    // Quota exceeded or storage unavailable: nothing useful to do.
  }
}

/** Every stored draft, newest first. Unreadable entries are removed. */
export function listDrafts(store: DraftStorage | null = storage()): StoredDraft[] {
  if (!store) return [];
  const keys: string[] = [];
  try {
    for (let index = 0; index < store.length; index++) {
      const key = store.key(index);
      if (key !== null && (key === DRAFT_KEY || key.startsWith(`${DRAFT_KEY}.`))) keys.push(key);
    }
  } catch {
    return [];
  }
  const drafts: StoredDraft[] = [];
  for (const key of keys) {
    const draft = readDraft(key, store);
    if (draft) drafts.push({ ...draft, key });
    else clearDraft(key, store);
  }
  return drafts.sort((a, b) => b.savedAt.localeCompare(a.savedAt));
}

/**
 * The drafts to offer in this window, newest first: its own (a reload), and
 * those no living window is working on. Where it cannot be told which
 * windows are alive, every draft is offered: showing work that is open
 * elsewhere is better than never showing work that was lost.
 */
export async function abandonedDrafts(
  ownKey: string,
  store: DraftStorage | null = storage(),
  locks: WindowLocks | null = null,
): Promise<StoredDraft[]> {
  const drafts = listDrafts(store);
  if (drafts.length === 0) return drafts;
  const held = locks ? await locks.held() : null;
  if (!held) return drafts;
  return drafts.filter((draft) => draft.key === ownKey || !held.has(lockName(draft.key)));
}

/** True when a project has no content worth restoring. */
export function isBlankProject(project: Project, empty: Project): boolean {
  return JSON.stringify(project) === JSON.stringify(empty);
}

export interface DraftAutosave {
  /** Stop keeping the draft (the stored draft stays as it is). */
  stop(): void;
  /**
   * Bring the stored draft up to date now. Called when the window is about
   * to go away, where a pending timer would never run.
   */
  flush(): void;
  /**
   * The user chose to lose the changes: remove the draft and write none
   * until the document changes again.
   */
  discard(): void;
}

/** Keep the draft under `key` in step with the document. */
export function startDraftAutosave(
  editorStore: EditorStore,
  key: string,
  store: DraftStorage | null = storage(),
  delayMs: number = DRAFT_DELAY_MS,
): DraftAutosave {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let discarded = false;

  const cancelTimer = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };

  const write = () => {
    const state = editorStore.getState();
    if (discarded) return;
    if (selectDirty(state)) writeDraft(state.project, state.file.name, key, store);
    else clearDraft(key, store);
  };

  const onTimer = () => {
    timer = null;
    if (editorStore.getState().gestureBase) {
      // Mid-drag: wait for the gesture to end rather than store every frame.
      timer = setTimeout(onTimer, delayMs);
      return;
    }
    write();
  };

  const unsubscribe = editorStore.subscribe((state, previous) => {
    if (state.project === previous.project && state.cleanProject === previous.cleanProject) return;
    discarded = false;
    cancelTimer();
    if (!selectDirty(state)) {
      // Saved or replaced: the draft is obsolete right away.
      clearDraft(key, store);
      return;
    }
    timer = setTimeout(onTimer, delayMs);
  });

  return {
    stop() {
      unsubscribe();
      cancelTimer();
    },
    flush() {
      if (timer === null) return; // already up to date
      cancelTimer();
      write();
    },
    discard() {
      cancelTimer();
      discarded = true;
      clearDraft(key, store);
    },
  };
}

/**
 * The question a closing window asks about unsaved changes, with what the
 * answer means for the draft. Resolves true when the window may close.
 *
 * "Do not save" is a decision to lose the changes: the draft goes with them,
 * or the next start would offer work back that was thrown away on purpose.
 * After "Cancel" everything stays; after a save the draft is gone already.
 */
export async function confirmClose(
  resolveUnsaved: () => Promise<"clean" | "saved" | "discarded" | "cancelled">,
  autosave: Pick<DraftAutosave, "discard">,
): Promise<boolean> {
  const outcome = await resolveUnsaved();
  if (outcome === "cancelled") return false;
  if (outcome === "discarded") autosave.discard();
  return true;
}
