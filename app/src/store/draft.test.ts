import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULTS, emptyProject, node, project } from "../test/fixtures";
import { createEditorStore } from "./editor";
import {
  abandonedDrafts,
  claimDraftKey,
  confirmClose,
  DRAFT_DELAY_MS,
  DRAFT_KEY,
  draftKey,
  isBlankProject,
  listDrafts,
  readDraft,
  startDraftAutosave,
  writeDraft,
  type DraftStorage,
  type WindowLocks,
} from "./draft";

function memoryStorage(): DraftStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    get length() {
      return data.size;
    },
    key: (index) => [...data.keys()][index] ?? null,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => void data.set(key, value),
    removeItem: (key) => void data.delete(key),
  };
}

/** Locks shared by the "windows" of a test: a name can be held once. */
function sharedLocks(): { forWindow(): WindowLocks; release(name: string): void; names: Set<string> } {
  const names = new Set<string>();
  return {
    names,
    release: (name) => void names.delete(name),
    forWindow: () => ({
      hold: async (name) => {
        if (names.has(name)) return false;
        names.add(name);
        return true;
      },
      held: async () => new Set(names),
    }),
  };
}

const KEY = draftKey("w1");

function editing(file = "plant.prc025.json") {
  const store = createEditorStore();
  store.getState().setEngineInfo(DEFAULTS, "test");
  store.getState().loadProject(emptyProject(), { name: file });
  return store;
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("crash-recovery draft", () => {
  it("is written (debounced) while there are unsaved changes and removed on save", () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);

    store.getState().place("bus", { x: 0, y: 0 });
    store.getState().place("grid", { x: 0, y: 200 });
    expect(storage.data.has(KEY)).toBe(false);
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    const draft = readDraft(KEY, storage);
    expect(draft?.fileName).toBe("plant.prc025.json");
    expect(JSON.parse(draft!.projectJson)).toEqual(store.getState().project);

    store.getState().markSaved({ name: "plant.prc025.json" });
    expect(storage.data.has(KEY)).toBe(false);

    store.getState().place("load", { x: 300, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(true);
    store.getState().loadProject(emptyProject()); // New: the draft is obsolete
    expect(storage.data.has(KEY)).toBe(false);
    autosave.stop();
  });

  it("is removed again when the changes are undone", () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);
    store.getState().place("bus", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(true);
    store.getState().undo();
    expect(storage.data.has(KEY)).toBe(false);
    autosave.stop();
  });

  it("is brought up to date at once when the window is about to go away", () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);
    store.getState().place("bus", { x: 0, y: 0 });
    expect(storage.data.has(KEY)).toBe(false); // the timer has not run yet
    autosave.flush();
    expect(JSON.parse(readDraft(KEY, storage)!.projectJson)).toEqual(store.getState().project);
    // Nothing pending: a second flush writes nothing new and a clean document stays without a draft.
    store.getState().markSaved({ name: "plant.prc025.json" });
    autosave.flush();
    expect(storage.data.has(KEY)).toBe(false);
    autosave.stop();
  });

  it("is written even when a drag never reported its end", () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);
    const placed = store.getState().place("bus", { x: 0, y: 0 })!;
    store.getState().beginGesture();
    store.getState().moveTo(new Map([[placed.nodeId, { x: 100, y: 100 }]]));
    // The end of the drag is lost; the next step closes it.
    store.getState().place("grid", { x: 300, y: 300 });
    expect(store.getState().gestureBase).toBeNull();
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(JSON.parse(readDraft(KEY, storage)!.projectJson)).toEqual(store.getState().project);
    autosave.stop();
  });

  it("stays away after the user chose not to save, until the document changes again", () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);
    store.getState().place("bus", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(true);

    autosave.discard();
    expect(storage.data.has(KEY)).toBe(false);
    autosave.flush();
    vi.advanceTimersByTime(10 * DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(false);

    // The window did not close after all and the user went on working.
    store.getState().place("grid", { x: 0, y: 200 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(true);
    autosave.stop();
  });

  it("goes with the changes when a closing window is told not to save them, and only then", async () => {
    const storage = memoryStorage();
    const store = editing();
    const autosave = startDraftAutosave(store, KEY, storage);
    store.getState().place("bus", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(KEY)).toBe(true);

    // Cancel: the window stays open, and so does the draft.
    expect(await confirmClose(async () => "cancelled", autosave)).toBe(false);
    expect(storage.data.has(KEY)).toBe(true);
    // Do not save: the window may close, and the next start has nothing to offer.
    expect(await confirmClose(async () => "discarded", autosave)).toBe(true);
    expect(storage.data.has(KEY)).toBe(false);
    // The window going away brings the draft up to date one last time: still nothing.
    autosave.flush();
    expect(storage.data.has(KEY)).toBe(false);

    // Nothing unsaved, or saved in answer to the question: the window may close, nothing to throw away.
    const discard = vi.fn();
    expect(await confirmClose(async () => "clean", { discard })).toBe(true);
    expect(await confirmClose(async () => "saved", { discard })).toBe(true);
    expect(discard).not.toHaveBeenCalled();
    autosave.stop();
  });

  it("ignores unreadable drafts", () => {
    const storage = memoryStorage();
    expect(readDraft(KEY, storage)).toBeNull();
    storage.setItem(KEY, "not json");
    expect(readDraft(KEY, storage)).toBeNull();
    storage.setItem(KEY, JSON.stringify({ fileName: "x" }));
    expect(readDraft(KEY, storage)).toBeNull();
    expect(readDraft(KEY, null)).toBeNull();
    // Listing removes what cannot be read.
    expect(listDrafts(storage)).toEqual([]);
    expect(storage.data.size).toBe(0);
  });

  it("tells a blank project from one worth restoring", () => {
    expect(isBlankProject(emptyProject(), emptyProject())).toBe(true);
    expect(isBlankProject(project([node("g", "syncGenerator", 0, 0)]), emptyProject())).toBe(false);
    const withInfo = emptyProject();
    withInfo.info.facilityName = "Plant A";
    expect(isBlankProject(withInfo, emptyProject())).toBe(false);
  });
});

describe("drafts of several windows", () => {
  it("are kept apart: one window neither overwrites nor removes the draft of another", () => {
    const storage = memoryStorage();
    const first = editing("first.prc025.json");
    const second = editing("second.prc025.json");
    const a = startDraftAutosave(first, draftKey("a"), storage);
    const b = startDraftAutosave(second, draftKey("b"), storage);

    first.getState().place("bus", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    second.getState().place("grid", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(readDraft(draftKey("a"), storage)?.fileName).toBe("first.prc025.json");
    expect(readDraft(draftKey("b"), storage)?.fileName).toBe("second.prc025.json");

    // The second window saves: only its own draft goes.
    second.getState().markSaved({ name: "second.prc025.json" });
    expect(storage.data.has(draftKey("b"))).toBe(false);
    expect(readDraft(draftKey("a"), storage)?.fileName).toBe("first.prc025.json");
    a.stop();
    b.stop();
  });

  it("gives a duplicated tab its own key", async () => {
    const locks = sharedLocks();
    const session = new Map<string, string>();
    const sessionStorage = {
      getItem: (key: string) => session.get(key) ?? null,
      setItem: (key: string, value: string) => void session.set(key, value),
    };
    let next = 0;
    const newId = () => `id${++next}`;
    const first = await claimDraftKey(sessionStorage, locks.forWindow(), newId);
    expect(first).toBe(draftKey("id1"));
    // A reload of the same tab (its lock was released with the old page) keeps the key.
    locks.names.clear();
    expect(await claimDraftKey(sessionStorage, locks.forWindow(), newId)).toBe(first);
    // A duplicate starts with a copy of the session storage while the original still lives.
    const copy = { ...sessionStorage, setItem: (_key: string, _value: string) => undefined };
    const second = await claimDraftKey(copy, locks.forWindow(), newId);
    expect(second).not.toBe(first);
    // Without locks and without session storage there is still a key.
    expect(await claimDraftKey(null, null, newId)).toBe(draftKey("id3"));
  });

  it("offers this window's own draft and the drafts no living window holds, newest first", async () => {
    const storage = memoryStorage();
    const locks = sharedLocks();
    const own = await claimDraftKey(null, locks.forWindow(), () => "own");
    const other = await claimDraftKey(null, locks.forWindow(), () => "other"); // a window that is open
    const g = project([node("g", "syncGenerator", 0, 0)]);

    vi.setSystemTime(new Date("2026-01-01T10:00:00Z"));
    writeDraft(g, "legacy.prc025.json", DRAFT_KEY, storage); // written by a version with one shared draft
    vi.setSystemTime(new Date("2026-01-01T11:00:00Z"));
    writeDraft(g, "crashed.prc025.json", draftKey("gone"), storage);
    vi.setSystemTime(new Date("2026-01-01T12:00:00Z"));
    writeDraft(g, "open-elsewhere.prc025.json", other, storage);
    vi.setSystemTime(new Date("2026-01-01T13:00:00Z"));
    writeDraft(g, "own.prc025.json", own, storage);

    const offered = await abandonedDrafts(own, storage, locks.forWindow());
    expect(offered.map((draft) => draft.fileName)).toEqual([
      "own.prc025.json",
      "crashed.prc025.json",
      "legacy.prc025.json",
    ]);
    // Where it cannot be told who is alive, nothing is held back.
    expect((await abandonedDrafts(own, storage, null)).length).toBe(4);
    expect(storage.data.size).toBe(4); // looking does not remove anything
  });
});
