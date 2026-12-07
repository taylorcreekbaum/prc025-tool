import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULTS, emptyProject, node, project } from "../test/fixtures";
import { createEditorStore } from "./editor";
import { DRAFT_DELAY_MS, DRAFT_KEY, isBlankProject, readDraft, startDraftAutosave, type DraftStorage } from "./draft";

function memoryStorage(): DraftStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => void data.set(key, value),
    removeItem: (key) => void data.delete(key),
  };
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
    const store = createEditorStore();
    store.getState().setEngineInfo(DEFAULTS, "test");
    store.getState().loadProject(emptyProject(), { name: "plant.prc025.json" });
    const stop = startDraftAutosave(store, storage);

    store.getState().place("bus", { x: 0, y: 0 });
    store.getState().place("grid", { x: 0, y: 200 });
    expect(storage.data.has(DRAFT_KEY)).toBe(false);
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    const draft = readDraft(storage);
    expect(draft?.fileName).toBe("plant.prc025.json");
    expect(JSON.parse(draft!.projectJson)).toEqual(store.getState().project);

    store.getState().markSaved({ name: "plant.prc025.json" });
    expect(storage.data.has(DRAFT_KEY)).toBe(false);

    store.getState().place("load", { x: 300, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(DRAFT_KEY)).toBe(true);
    store.getState().loadProject(emptyProject()); // New: the draft is obsolete
    expect(storage.data.has(DRAFT_KEY)).toBe(false);
    stop();
  });

  it("is removed again when the changes are undone", () => {
    const storage = memoryStorage();
    const store = createEditorStore();
    store.getState().setEngineInfo(DEFAULTS, "test");
    store.getState().loadProject(emptyProject());
    const stop = startDraftAutosave(store, storage);
    store.getState().place("bus", { x: 0, y: 0 });
    vi.advanceTimersByTime(DRAFT_DELAY_MS);
    expect(storage.data.has(DRAFT_KEY)).toBe(true);
    store.getState().undo();
    expect(storage.data.has(DRAFT_KEY)).toBe(false);
    stop();
  });

  it("ignores unreadable drafts", () => {
    const storage = memoryStorage();
    expect(readDraft(storage)).toBeNull();
    storage.setItem(DRAFT_KEY, "not json");
    expect(readDraft(storage)).toBeNull();
    storage.setItem(DRAFT_KEY, JSON.stringify({ fileName: "x" }));
    expect(readDraft(storage)).toBeNull();
    expect(readDraft(null)).toBeNull();
  });

  it("tells a blank project from one worth restoring", () => {
    expect(isBlankProject(emptyProject(), emptyProject())).toBe(true);
    expect(isBlankProject(project([node("g", "syncGenerator", 0, 0)]), emptyProject())).toBe(false);
    const withInfo = emptyProject();
    withInfo.info.facilityName = "Plant A";
    expect(isBlankProject(withInfo, emptyProject())).toBe(false);
  });
});
