// Transient interface state: tools, open dialogs, menus, theme and layout.
// Nothing here is part of the document.
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";
import type { ExampleProject } from "../engine/bindings";
import type { ComponentType, PortKind } from "../model/catalog";
import type { Point } from "../model/geometry";

export type Theme = "light" | "dark";

/** Which property dialog is open. */
export type DialogRequest =
  | { kind: "component"; nodeId: string }
  | { kind: "projectInfo" }
  | { kind: "studySettings" };

export interface PromptButton {
  id: string;
  label: string;
  primary?: boolean;
}

/** A message box with a few buttons (unsaved changes, errors, restore draft). */
export interface PromptRequest {
  title: string;
  message: string;
  /** Extra text shown in a monospace block (an engine message, a file name). */
  detail?: string;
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
      const resultsHeight = Math.max(RESULTS_MIN_HEIGHT, Math.round(height));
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
