// File access as the UI sees it. Two implementations, picked at build time
// through the `@backend/files` alias: files-web.ts and files-tauri.ts.

/** Extension of project files. */
export const PROJECT_EXTENSION = ".prc025.json";

export interface FileFilter {
  /** Shown in the dialog, e.g. "PDF document". */
  name: string;
  /** Extensions without the leading dot, e.g. ["pdf"]. */
  extensions: string[];
}

/**
 * Token that lets a file be written again without asking where: a path in the
 * desktop app, a `FileSystemFileHandle` in browsers that have the File System
 * Access API. Opaque to the rest of the UI.
 */
export type FileRef = string | FileSystemFileHandle;

export interface OpenedFile {
  /** File name without directories. */
  name: string;
  /** Full path, when the platform exposes one (desktop only). */
  path?: string;
  /** Pass back to `saveProjectFile` to overwrite without a dialog. */
  ref?: FileRef;
  text: string;
}

export interface SavedFile {
  name: string;
  path?: string;
  ref?: FileRef;
  /**
   * True when the file was only handed to the browser as a download: it is
   * not known whether, or where, it was written.
   */
  unconfirmed?: boolean;
}

export interface PlatformFiles {
  /** Let the user pick a project file. `null` when cancelled. */
  openProjectFile(): Promise<OpenedFile | null>;
  /**
   * Write a project file. With `existing` the file is overwritten in place;
   * without it the user is asked where to save. `null` when cancelled.
   */
  saveProjectFile(text: string, suggestedName: string, existing?: FileRef): Promise<SavedFile | null>;
  /** Write a binary export (PDF, spreadsheet). `null` when cancelled. */
  saveBinaryFile(bytes: Uint8Array, suggestedName: string, filters: FileFilter[]): Promise<SavedFile | null>;
  /**
   * End an `openProjectFile` that may wait for ever, as cancelled: true when
   * there was one. Only the browser's file-input fallback has such a wait
   * (a browser that does not say when its file window was closed without a
   * choice); platforms whose dialogs always answer leave this out.
   */
  abandonPendingOpen?(): boolean;
}

/** Window integration, picked through the `@backend/window` alias. */
export interface PlatformWindow {
  /** True in the desktop (Tauri) build. */
  readonly isDesktop: boolean;
  /** Set the window / tab title. */
  setTitle(title: string): void;
  /**
   * Guard against losing work when the window closes or its page is about
   * to be reloaded. `isDirty` is asked at that time; `confirmDiscard`
   * (desktop only) shows the in-app prompt and resolves true when the user
   * chooses to close anyway. The desktop build also keeps the keys and the
   * menu that would reload the page from doing so: a reload there starts
   * the application again without asking. Returns a function that removes
   * the guard.
   */
  installCloseGuard(guard: { isDirty(): boolean; confirmDiscard(): Promise<boolean> }): () => void;
}

/** "plant" -> "plant.prc025.json"; names that already carry it are kept. */
export function withProjectExtension(name: string): string {
  const trimmed = name.trim() || "untitled";
  if (trimmed.toLowerCase().endsWith(PROJECT_EXTENSION)) return trimmed;
  if (trimmed.toLowerCase().endsWith(".json")) return trimmed;
  return trimmed + PROJECT_EXTENSION;
}

/** Last path segment, for either separator. */
export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}
