// Transient interface state: tools, open dialogs, menus, theme and layout.
// Nothing here is part of the document.
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";
import type { ExampleProject } from "../engine/bindings";
import type { ComponentType, PortKind } from "../model/catalog";
import type { Point } from "../model/geometry";

export type Theme = "light" | "dark";

/**
 * Where a dialog puts the keyboard focus when it opens, so that a finding in
 * the results can lead straight to the value it is about (shell/goto.ts).
 * The names follow `InputRef` of the engine.
 */
export interface DialogFocus {
  /**
   * Field path (rules, section 19), matched against the `field` of the
   * dialog's inputs: on the node in a component dialog
   * (`component.nominalKv`), on the protective element when `elementId` is
   * given (`function.pickup`), on the project in a project dialog
   * (`study.capabilitySum`).
   */
  field?: string;
  /** Protective element of the relay or trip unit the path is on. */
  elementId?: string;
  /** Id of the tab to show first, when no field is named or the field is not found. */
  tab?: string;
}

/** Which property dialog is open. */
export type DialogRequest =
  | { kind: "component"; nodeId: string; focus?: DialogFocus }
  | { kind: "projectInfo"; focus?: DialogFocus }
  | { kind: "studySettings"; focus?: DialogFocus }
  /** A project dialog registered under a name of its own (see dialogs/registry.ts). */
  | { kind: "project"; slot: string; focus?: DialogFocus };

export interface PromptButton {
  id: string;
  label: string;
  primary?: boolean;
}

/** One entry of a list shown in a message box (what a file held that the user should know about). */
export interface PromptItem {
  /** What kind of entry this is, in a word or two ("Converted", "Not read"). */
  kind: string;
  /** Where in the file or the project it is, as a path; "" when it has no place. */
  path: string;
  message: string;
}

/** A message box with a few buttons (unsaved changes, errors, restore draft). */
export interface PromptRequest {
  title: string;
  message: string;
  /** Extra text shown in a monospace block (an engine message, a file name). */
  detail?: string;
  /** A list the user can read through and copy (the report of a file that was opened). */
  items?: readonly PromptItem[];
  /**
   * Text a "Copy" button puts on the clipboard: the message with its detail
   * or its list, as plain text. The button is shown when this is given.
   */
  copyText?: string;
  tone?: "info" | "error";
  buttons: PromptButton[];
  /** Button id reported when the box is dismissed with Escape. */
  cancelId: string;
  testId: string;
  resolve(id: string): void;
}

export type ContextTarget = { kind: "node"; id: string } | { kind: "edge"; id: string } | { kind: "pane" };

export interface ContextMenuState {
  /** Screen position of the menu. */
  x: number;
  y: number;
  /** The same position in diagram coordinates (for Paste). */
  flow: Point;
  target: ContextTarget;
}

export interface Notice {
  id: number;
  text: string;
  tone: "info" | "error";
}

interface Preferences {
  theme?: Theme;
  minimap?: boolean;
  resultsOpen?: boolean;
  resultsHeight?: number;
}

const PREFERENCES_KEY = "prc025.ui.v1";
export const RESULTS_MIN_HEIGHT = 96;
export const RESULTS_DEFAULT_HEIGHT = 200;
/** Share of the window height the results panel may take at most. */
export const RESULTS_MAX_SHARE = 0.5;

/** Largest height of the results panel in the window as it is now. */
export function resultsMaxHeight(): number {
  if (typeof window === "undefined") return Number.POSITIVE_INFINITY;
  return Math.max(RESULTS_MIN_HEIGHT, Math.floor(window.innerHeight * RESULTS_MAX_SHARE));
}

function readPreferences(): Preferences {
  try {
    if (typeof localStorage === "undefined") return {};
    const raw = localStorage.getItem(PREFERENCES_KEY);
    return raw ? (JSON.parse(raw) as Preferences) : {};
  } catch {
    return {};
  }
}

function writePreferences(patch: Preferences): void {
  try {
    if (typeof localStorage === "undefined") return;
    localStorage.setItem(PREFERENCES_KEY, JSON.stringify({ ...readPreferences(), ...patch }));
  } catch {
    // Preferences are a convenience; ignore storage failures.
  }
}

function systemTheme(): Theme {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return "light";
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export interface UiState {
  theme: Theme;
  /** False until the user picks a theme: the system setting is followed. */
  themeChosen: boolean;
  /** Component kind being placed with click-to-place, or `null`. */
  placing: ComponentType | null;
  dialog: DialogRequest | null;
  prompt: PromptRequest | null;
  contextMenu: ContextMenuState | null;
  /** Kind of the port a wire is being dragged from, or `null`. */
  connecting: PortKind | null;
  /** Id of the wire whose end is being dragged to another port, or `null`. */
  reconnecting: string | null;
  /** True from the moment Escape abandons a wire drag until that drag has ended. */
  connectCancelled: boolean;
  /** Diagram points where the components being dragged would connect if dropped now. */
  snapPreview: readonly Point[];
  /** Latest message for screen readers (what the keyboard just selected or did). */
  announcement: { id: number; text: string } | null;
  minimap: boolean;
  resultsOpen: boolean;
  resultsHeight: number;
  /** Canvas zoom factor, for the toolbar read-out. */
  zoom: number;
  notice: Notice | null;
  /** Built-in example projects from the engine (fetched once at start). */
  examples: readonly ExampleProject[];
  /** False until the engine has answered at start-up. */
  ready: boolean;
  /** Message when the application could not start. */
  fatal: string | null;

  setTheme(theme: Theme): void;
  toggleTheme(): void;
  followSystemTheme(theme: Theme): void;
  setPlacing(type: ComponentType | null): void;
  openDialog(request: DialogRequest): void;
  closeDialog(): void;
  /** Show a message box; resolves with the id of the button chosen. */
  ask(request: Omit<PromptRequest, "resolve">): Promise<string>;
  answerPrompt(id: string): void;
  openContextMenu(menu: ContextMenuState): void;
  closeContextMenu(): void;
  setConnecting(kind: PortKind | null): void;
  setReconnecting(edgeId: string | null): void;
  setConnectCancelled(cancelled: boolean): void;
  setSnapPreview(points: readonly Point[]): void;
  /** Say something to screen readers without showing it. */
  announce(text: string): void;
  toggleMinimap(): void;
  setResultsOpen(open: boolean): void;
  setResultsHeight(height: number): void;
  setZoom(zoom: number): void;
  notify(text: string, tone?: Notice["tone"]): void;
  clearNotice(id?: number): void;
  setExamples(examples: readonly ExampleProject[]): void;
  setReady(): void;
  setFatal(message: string): void;
}

const NO_POINTS: readonly Point[] = [];
let announcementCounter = 0;
let noticeCounter = 0;
let noticeTimer: ReturnType<typeof setTimeout> | null = null;

export const uiStore = createStore<UiState>((set, get) => {
  const preferences = readPreferences();
  return {
    theme: preferences.theme ?? systemTheme(),
    themeChosen: preferences.theme !== undefined,
    placing: null,
    dialog: null,
    prompt: null,
    contextMenu: null,
    connecting: null,
    reconnecting: null,
    connectCancelled: false,
    snapPreview: NO_POINTS,
    announcement: null,
    minimap: preferences.minimap ?? false,
    resultsOpen: preferences.resultsOpen ?? true,
    resultsHeight: Math.max(RESULTS_MIN_HEIGHT, preferences.resultsHeight ?? RESULTS_DEFAULT_HEIGHT),
    zoom: 1,
    notice: null,
    examples: [],
    ready: false,
    fatal: null,

    setTheme(theme) {
      writePreferences({ theme });
      set({ theme, themeChosen: true });
    },
    toggleTheme() {
      get().setTheme(get().theme === "dark" ? "light" : "dark");
    },
    followSystemTheme(theme) {
      if (!get().themeChosen) set({ theme });
    },
    setPlacing(type) {
      if (get().placing !== type) set({ placing: type });
    },
    openDialog(request) {
      set({ dialog: request, contextMenu: null, placing: null });
    },
    closeDialog() {
      set({ dialog: null });
    },
    ask(request) {
      // A new question supersedes one still open (answered as cancelled).
      const open = get().prompt;
      if (open) open.resolve(open.cancelId);
      return new Promise<string>((resolve) => {
        set({ prompt: { ...request, resolve }, contextMenu: null, placing: null });
      });
    },
    answerPrompt(id) {
      const prompt = get().prompt;
      if (!prompt) return;
      set({ prompt: null });
      prompt.resolve(id);
    },
    openContextMenu(menu) {
      set({ contextMenu: menu });
    },
    closeContextMenu() {
      if (get().contextMenu) set({ contextMenu: null });
    },
    setConnecting(kind) {
      if (get().connecting !== kind) set({ connecting: kind });
    },
    setReconnecting(edgeId) {
      if (get().reconnecting !== edgeId) set({ reconnecting: edgeId });
    },
    setConnectCancelled(cancelled) {
      if (get().connectCancelled !== cancelled) set({ connectCancelled: cancelled });
    },
    setSnapPreview(points) {
      const current = get().snapPreview;
      if (points.length === 0) {
        if (current.length > 0) set({ snapPreview: NO_POINTS });
        return;
      }
      const same =
        points.length === current.length &&
        points.every((point, index) => point.x === current[index]?.x && point.y === current[index]?.y);
      if (!same) set({ snapPreview: points });
    },
    announce(text) {
      set({ announcement: { id: ++announcementCounter, text } });
    },
    toggleMinimap() {
      const minimap = !get().minimap;
      writePreferences({ minimap });
      set({ minimap });
    },
    setResultsOpen(open) {
      writePreferences({ resultsOpen: open });
      set({ resultsOpen: open });
    },
    setResultsHeight(height) {
      const resultsHeight = Math.max(RESULTS_MIN_HEIGHT, Math.min(resultsMaxHeight(), Math.round(height)));
      writePreferences({ resultsHeight });
      set({ resultsHeight });
    },
    setZoom(zoom) {
      if (Math.abs(get().zoom - zoom) > 1e-4) set({ zoom });
    },
    notify(text, tone = "info") {
      const id = ++noticeCounter;
      if (noticeTimer !== null) clearTimeout(noticeTimer);
      set({ notice: { id, text, tone } });
      noticeTimer = setTimeout(() => get().clearNotice(id), tone === "error" ? 8000 : 4000);
    },
    clearNotice(id) {
      const notice = get().notice;
      if (notice && (id === undefined || notice.id === id)) set({ notice: null });
    },
    setExamples(examples) {
      set({ examples });
    },
    setReady() {
      set({ ready: true, fatal: null });
    },
    setFatal(message) {
      set({ fatal: message });
    },
  };
});

export function useUi<T>(selector: (state: UiState) => T): T {
  return useStore(uiStore, selector);
}

export const ui = (): UiState => uiStore.getState();

/** True while any modal dialog is on screen (ours or one a later module opens). */
export function isModalOpen(): boolean {
  const state = uiStore.getState();
  if (state.dialog || state.prompt) return true;
  return typeof document !== "undefined" && document.querySelector('[role="dialog"][aria-modal="true"]') !== null;
}
