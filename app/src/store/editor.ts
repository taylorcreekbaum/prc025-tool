// The editor store: the engine-format Project is the single source of truth.
// React Flow nodes and edges are derived from it (canvas/derive.ts); nothing
// else keeps a copy of the diagram.
//
// History: every user gesture is exactly one undo step. A step is a whole
// Project (operations share what they do not change, so a step costs only
// what it touched). Drags and other continuous gestures run between
// `beginGesture` and `endGesture` and are recorded once, at the end.
import { useStore } from "zustand";
import { createStore, type StoreApi } from "zustand/vanilla";
import type { Catalog, Component, Evaluation, Node, PortRef, Project } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import { boundsOf, GRID, snap, type Point } from "../model/geometry";
import {
  autoConnect,
  connect as connectOp,
  copyElements,
  deleteElements,
  moveNodes,
  pasteClip,
  placeComponent,
  reconnect as reconnectOp,
  replaceNode,
  resizeBus as resizeBusOp,
  rotateNodes,
  translateNodes,
  type Clip,
  type OpResult,
  type Selection,
} from "../model/ops";
import { setEngineCatalog } from "../model/reference";
import type { FileRef } from "../platform/types";

/** Undo depth. */
export const HISTORY_LIMIT = 200;

export const DEFAULT_FILE_NAME = "Untitled.prc025.json";

export interface FileInfo {
  /** File name shown in the title and status bar. */
  name: string;
  /** Full path (desktop only). */
  path?: string;
  /** Token to overwrite the file without asking where (see platform/files). */
  ref?: FileRef;
}

export interface PlaceResult {
  nodeId: string;
  notice?: string;
}

export interface SelectionState {
  nodes: ReadonlySet<string>;
  edges: ReadonlySet<string>;
}

const NO_IDS: ReadonlySet<string> = new Set<string>();
const EMPTY_SELECTION: SelectionState = { nodes: NO_IDS, edges: NO_IDS };

/**
 * Stand-in document until the engine has supplied the real empty project at
 * start-up (see boot.ts). It is never shown, evaluated or saved; project
 * defaults are defined once, in the engine.
 */
const BOOT_PROJECT = { schemaVersion: 0, nodes: [], edges: [] } as unknown as Project;

export interface EditorData {
  /** The document. Replaced, never mutated. */
  project: Project;
  /** Default-valued component of every kind, from the engine (fetched once). */
  defaults: readonly Component[];
  /**
   * The reference data of the engine (fetched once): the description of
   * every numeric field, the element templates, the choices, the notices.
   * `null` until the engine has answered. Dialogs and pages draw their
   * fields from it.
   */
  catalog: Catalog | null;
  selection: SelectionState;
  /** Undo and redo stacks, oldest first. */
  past: readonly Project[];
  future: readonly Project[];
  /** Project at the start of the gesture in progress, or `null`. */
  gestureBase: Project | null;
  /** Tag of the last step when it may absorb a repeat of itself (held arrow key). */
  coalesceKey: string | null;
  /**
   * The project as last saved or loaded; `project !== cleanProject` means
   * modified. `null` when the document has never matched a file (restored draft).
   */
  cleanProject: Project | null;
  file: FileInfo;
  /**
   * Counts the documents loaded (new, open, example, restore). It tells a
   * document that was loaded again from one that merely stayed the same.
   */
  documentSerial: number;
  /**
   * Latest evaluation of this document. Kept on screen while a newer one is
   * running; dropped when the engine fails or another document is loaded.
   */
  evaluation: Evaluation | null;
  evaluating: boolean;
  /** Why the engine could not evaluate the document as it is now, or `null`. */
  engineError: string | null;
  engineVersion: string;
  clipboard: Clip | null;
  /** Number of pastes of the current clipboard, so repeats do not stack. */
  pasteCount: number;
}

export interface EditorActions {
  /** Engine defaults, version and catalogue, once at start. */
  setEngineInfo(defaults: readonly Component[], engineVersion: string, catalog?: Catalog): void;
  /**
   * Replace the document (new, open, example, restore). Clears history,
   * selection and the results of the previous document. With `modified` the
   * document counts as unsaved from the start.
   */
  loadProject(project: Project, file?: FileInfo, modified?: boolean): void;
  /**
   * Record what is on disk: `saved` is the project that was written (the
   * current one when omitted). Edits made while the file was being written
   * stay marked as unsaved.
   */
  markSaved(file: FileInfo, saved?: Project): void;

  /**
   * Apply a new project as one undo step. Returns false when nothing changed.
   * A gesture that is still open is ended first (as its own step), so a step
   * can never be swallowed by a drag that lost its end.
   */
  commit(next: Project, options?: { select?: Selection; coalesce?: string }): boolean;
  /** Start a continuous gesture (drag, resize). */
  beginGesture(): void;
  /** Update the document inside a gesture without recording a step. */
  transient(next: Project): void;
  /** End the gesture: one undo step if the document changed. `finish` may adjust the result first. */
  endGesture(finish?: (project: Project) => Project): void;
  /** Abandon the gesture and restore the document as it was. */
  cancelGesture(): void;
  undo(): void;
  redo(): void;

  setSelection(nodes: Iterable<string>, edges: Iterable<string>): void;
  /** Apply selected / deselected flags reported by the canvas. */
  changeSelection(kind: "nodes" | "edges", changes: ReadonlyArray<{ id: string; selected: boolean }>): void;
  selectAll(): void;
  clearSelection(): void;

  /**
   * Place a new component at a diagram point (inserting or connecting as it
   * lands). `null` when nothing could be placed; `notice` when the user
   * should be told how it went.
   */
  place(type: ComponentType, pointer: Point): PlaceResult | null;
  /** Move nodes to new top-left positions (inside a gesture: transient). */
  moveTo(positions: ReadonlyMap<string, Point>): void;
  /** Connect what the moved nodes landed on, then end the gesture. */
  endMove(movedIds: ReadonlySet<string>): void;
  nudgeSelection(dx: number, dy: number, repeat?: boolean): void;
  rotateSelection(delta?: number): void;
  deleteSelection(): void;
  connect(from: PortRef, to: PortRef): string | null;
  reconnect(edgeId: string, end: "from" | "to", target: PortRef): string | null;
  /** Replace a node from a property dialog (one step; value-equal commits are ignored). */
  updateNode(next: Node): void;
  /**
   * Replace project-level data from a dialog or a page: the information, the
   * study settings, the operating configurations, the assumptions and notes,
   * the confirmation. One undo step; a value-equal project is ignored.
   */
  updateProject(next: Project): void;
  resizeBus(busId: string, next: { x: number; y: number; size: number }): void;

  copy(): number;
  cut(): number;
  /** Paste the clipboard: at a diagram point, or offset from the originals. */
  paste(at?: Point): number;
  duplicate(): number;

  setEvaluation(evaluation: Evaluation): void;
  setEvaluating(evaluating: boolean): void;
  /**
   * Record that the engine failed on the document as it is now. The results
   * of an earlier state are dropped with it: beside the error they would be
   * read as results of what is on screen.
   */
  setEngineError(message: string | null): void;
}

export type EditorState = EditorData & EditorActions;
export type EditorStore = StoreApi<EditorState>;

function toSet(ids: Iterable<string>): ReadonlySet<string> {
  const set = new Set(ids);
  return set.size === 0 ? NO_IDS : set;
}

function sameSet(a: ReadonlySet<string>, b: ReadonlySet<string>): boolean {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const id of a) if (!b.has(id)) return false;
  return true;
}

/** Keep only ids that still exist in the project. */
function pruneSelection(selection: SelectionState, project: Project): SelectionState {
  if (selection.nodes.size === 0 && selection.edges.size === 0) return selection;
  const nodeIds = new Set(project.nodes.map((node) => node.id));
  const edgeIds = new Set(project.edges.map((edge) => edge.id));
  const nodes = [...selection.nodes].filter((id) => nodeIds.has(id));
  const edges = [...selection.edges].filter((id) => edgeIds.has(id));
  if (nodes.length === selection.nodes.size && edges.length === selection.edges.size) return selection;
  return { nodes: toSet(nodes), edges: toSet(edges) };
}

/** True when two projects hold the same values, key by key: every key of the project counts. */
function sameProject(a: Project, b: Project): boolean {
  if (a === b) return true;
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]) as Set<keyof Project>;
  for (const key of keys) {
    if (a[key] !== b[key] && JSON.stringify(a[key]) !== JSON.stringify(b[key])) return false;
  }
  return true;
}

function pushPast(past: readonly Project[], project: Project): Project[] {
  const next = [...past, project];
  return next.length > HISTORY_LIMIT ? next.slice(next.length - HISTORY_LIMIT) : next;
}

function isError(result: OpResult | { error: string }): result is { error: string } {
  return "error" in result;
}

export function createEditorStore(initial?: Partial<EditorData>): EditorStore {
  return createStore<EditorState>((set, get) => {
    const selectionFrom = (select: Selection | undefined, project: Project, current: SelectionState) =>
      select ? { nodes: toSet(select.nodes), edges: toSet(select.edges) } : pruneSelection(current, project);

    return {
      project: BOOT_PROJECT,
      defaults: [],
      catalog: null,
      selection: EMPTY_SELECTION,
      past: [],
      future: [],
      gestureBase: null,
      coalesceKey: null,
      cleanProject: BOOT_PROJECT,
      file: { name: DEFAULT_FILE_NAME },
      documentSerial: 0,
      evaluation: null,
      evaluating: false,
      engineError: null,
      engineVersion: "",
      clipboard: null,
      pasteCount: 0,
      ...initial,

      setEngineInfo(defaults, engineVersion, catalog) {
        // The drawing code reads the same catalogue (model/reference.ts).
        if (catalog) setEngineCatalog(catalog);
        set(catalog ? { defaults, engineVersion, catalog } : { defaults, engineVersion });
      },

      loadProject(project, file, modified = false) {
        set({
          project,
          documentSerial: get().documentSerial + 1,
          cleanProject: modified ? null : project,
          file: file ?? { name: DEFAULT_FILE_NAME },
          selection: EMPTY_SELECTION,
          past: [],
          future: [],
          gestureBase: null,
          coalesceKey: null,
          // Results belong to a document: nothing of the previous one stays on screen.
          evaluation: null,
          engineError: null,
        });
      },

      markSaved(file, saved) {
        set((state) => ({ cleanProject: saved ?? state.project, file }));
      },

      commit(next, options) {
        if (get().gestureBase) {
          // A step requested while a gesture is open (a key pressed during a
          // drag, or a drag whose end never arrived): close the gesture as
          // its own step first. `next` was derived from the project as it is
          // now, so it applies on top unchanged.
          get().endGesture();
        }
        const state = get();
        if (next === state.project) {
          if (options?.select) set({ selection: selectionFrom(options.select, next, state.selection) });
          return false;
        }
        const absorb = options?.coalesce != null && options.coalesce === state.coalesceKey && state.past.length > 0;
        set({
          project: next,
          past: absorb ? state.past : pushPast(state.past, state.project),
          future: [],
          coalesceKey: options?.coalesce ?? null,
          selection: selectionFrom(options?.select, next, state.selection),
        });
        return true;
      },

      beginGesture() {
        if (get().gestureBase) return;
        set((state) => ({ gestureBase: state.project }));
      },

      transient(next) {
        const state = get();
        if (!state.gestureBase) {
          // No gesture is open (it was closed by a step taken mid-drag): the
          // rest of the drag is one more step, not one per frame.
          state.commit(next, { coalesce: "transient" });
          return;
        }
        if (next !== state.project) set({ project: next });
      },

      endGesture(finish) {
        const state = get();
        const base = state.gestureBase;
        if (!base) return;
        const result = finish ? finish(state.project) : state.project;
        if (sameProject(result, base)) {
          // Nothing changed (a click, or a drag back to where it started).
          set({ project: base, gestureBase: null });
          return;
        }
        set({
          project: result,
          gestureBase: null,
          past: pushPast(state.past, base),
          future: [],
          coalesceKey: null,
          selection: pruneSelection(state.selection, result),
        });
      },

      cancelGesture() {
        const base = get().gestureBase;
        if (base) set({ project: base, gestureBase: null });
      },

      undo() {
        const state = get();
        if (state.gestureBase || state.past.length === 0) return;
        const previous = state.past[state.past.length - 1] as Project;
        set({
          project: previous,
          past: state.past.slice(0, -1),
          future: [...state.future, state.project],
          coalesceKey: null,
          selection: pruneSelection(state.selection, previous),
        });
      },

      redo() {
        const state = get();
        if (state.gestureBase || state.future.length === 0) return;
        const next = state.future[state.future.length - 1] as Project;
        set({
          project: next,
          past: pushPast(state.past, state.project),
          future: state.future.slice(0, -1),
          coalesceKey: null,
          selection: pruneSelection(state.selection, next),
        });
      },

      setSelection(nodes, edges) {
        const next = { nodes: toSet(nodes), edges: toSet(edges) };
        const current = get().selection;
        if (sameSet(current.nodes, next.nodes) && sameSet(current.edges, next.edges)) return;
        set({ selection: next, coalesceKey: null });
      },

      changeSelection(kind, changes) {
        if (changes.length === 0) return;
        const current = get().selection;
        const ids = new Set(current[kind]);
        for (const change of changes) {
          if (change.selected) ids.add(change.id);
          else ids.delete(change.id);
        }
        if (sameSet(ids, current[kind])) return;
        set({ selection: { ...current, [kind]: toSet(ids) }, coalesceKey: null });
      },

      selectAll() {
        const { project } = get();
        get().setSelection(
          project.nodes.map((node) => node.id),
          project.edges.map((edge) => edge.id),
        );
      },

      clearSelection() {
        get().setSelection([], []);
      },

      place(type, pointer) {
        const state = get();
        if (state.defaults.length === 0) return null;
        const result = placeComponent(state.project, state.defaults, type, pointer);
        state.commit(result.project, { select: result.select });
        const nodeId = result.select?.nodes[0];
        return nodeId ? { nodeId, notice: result.notice } : null;
      },

      moveTo(positions) {
        const state = get();
        state.transient(moveNodes(state.project, positions));
      },

      endMove(movedIds) {
        get().endGesture((project) => autoConnect(project, movedIds));
      },

      nudgeSelection(dx, dy, repeat = false) {
        const state = get();
        if (state.selection.nodes.size === 0) return;
        const next = translateNodes(state.project, state.selection.nodes, dx, dy);
        // A held key repeats: all repeats of one press are a single step.
        const key = `nudge:${dx},${dy}`;
        if (!repeat && state.coalesceKey === key) set({ coalesceKey: null });
        get().commit(next, { coalesce: key });
      },

      rotateSelection(delta = 90) {
        const state = get();
        state.commit(rotateNodes(state.project, state.selection.nodes, delta));
      },

      deleteSelection() {
        const state = get();
        state.commit(deleteElements(state.project, state.selection.nodes, state.selection.edges), {
          select: { nodes: [], edges: [] },
        });
      },

      connect(from, to) {
        const state = get();
        const result = connectOp(state.project, from, to);
        if (isError(result)) return result.error;
        state.commit(result.project);
        return null;
      },

      reconnect(edgeId, end, target) {
        const state = get();
        const result = reconnectOp(state.project, edgeId, end, target);
        if (isError(result)) return result.error;
        state.commit(result.project);
        return null;
      },

      updateNode(next) {
        const state = get();
        state.commit(replaceNode(state.project, next));
      },

      updateProject(next) {
        const state = get();
        if (sameProject(next, state.project)) return;
        state.commit(next);
      },

      resizeBus(busId, next) {
        const state = get();
        state.transient(resizeBusOp(state.project, busId, next));
      },

      copy() {
        const state = get();
        const clip = copyElements(state.project, state.selection.nodes);
        if (!clip) return 0;
        set({ clipboard: clip, pasteCount: 0 });
        return clip.nodes.length;
      },

      cut() {
        const state = get();
        const clip = copyElements(state.project, state.selection.nodes);
        if (!clip) return 0;
        // The originals are gone, so the first paste lands where they were.
        set({ clipboard: clip, pasteCount: -1 });
        get().deleteSelection();
        return clip.nodes.length;
      },

      paste(at) {
        const state = get();
        const clip = state.clipboard;
        if (!clip) return 0;
        let offset: Point;
        let pasteCount = state.pasteCount;
        if (at) {
          const bounds = boundsOf(clip.nodes);
          offset = bounds ? { x: snap(at.x - bounds.x), y: snap(at.y - bounds.y) } : { x: 0, y: 0 };
        } else {
          pasteCount += 1;
          offset = { x: pasteCount * 2 * GRID, y: pasteCount * 2 * GRID };
        }
        const result = pasteClip(state.project, clip, offset);
        set({ pasteCount });
        get().commit(result.project, { select: result.select });
        return clip.nodes.length;
      },

      duplicate() {
        const state = get();
        const clip = copyElements(state.project, state.selection.nodes);
        if (!clip) return 0;
        const result = pasteClip(state.project, clip, { x: 2 * GRID, y: 2 * GRID });
        state.commit(result.project, { select: result.select });
        return clip.nodes.length;
      },

      setEvaluation(evaluation) {
        set({ evaluation, evaluating: false, engineError: null });
      },
      setEvaluating(evaluating) {
        if (get().evaluating !== evaluating) set({ evaluating });
      },
      setEngineError(message) {
        if (message === null) set({ engineError: null, evaluating: false });
        else set({ engineError: message, evaluating: false, evaluation: null });
      },
    };
  });
}

/** The application's editor store. */
export const editorStore: EditorStore = createEditorStore();

/** React hook over the editor store. */
export function useEditor<T>(selector: (state: EditorState) => T): T {
  return useStore(editorStore, selector);
}

/** Shorthand for actions outside React. */
export const editor = (): EditorState => editorStore.getState();

export const selectDirty = (state: Pick<EditorData, "project" | "cleanProject">): boolean =>
  state.cleanProject === null || state.project !== state.cleanProject;
export const selectCanUndo = (state: EditorState): boolean => state.past.length > 0;
export const selectCanRedo = (state: EditorState): boolean => state.future.length > 0;

/** Project file text: pretty-printed JSON, two spaces, trailing newline. */
export function serializeProject(project: Project): string {
  return `${JSON.stringify(project, null, 2)}\n`;
}
