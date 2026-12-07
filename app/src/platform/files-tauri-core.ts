// Desktop file access without the desktop: the logic of open and save, with
// the native dialogs and the file commands passed in. files-tauri.ts supplies
// the real ones; the unit tests supply fakes.
import { baseName, type FileFilter, type FileRef, type OpenedFile, type PlatformFiles, type SavedFile } from "./types";

export const PROJECT_FILTERS: FileFilter[] = [
  { name: "PRC-025 Loadability Studio project", extensions: ["prc025.json", "json"] },
];

/** What the desktop shell provides. */
export interface DesktopIo {
  /** Native open dialog; `null` when cancelled. */
  openDialog(filters: FileFilter[]): Promise<string | null>;
  /** Native save dialog; `null` when cancelled. It asks about replacing the file the user named. */
  saveDialog(defaultPath: string, filters: FileFilter[]): Promise<string | null>;
  /** Ask whether an existing file may be replaced. */
  confirmReplace(path: string): Promise<boolean>;
  exists(path: string): Promise<boolean>;
  readText(path: string): Promise<string>;
  writeText(path: string, contents: string): Promise<void>;
  writeBinary(path: string, bytes: Uint8Array): Promise<void>;
}

/**
 * The path to write when the user typed a name without a known extension:
 * the first extension of the first filter is added ("plant" becomes
 * "plant.prc025.json"). A name that already ends in one of the extensions is
 * kept as typed, and one that ends in the first part of a two-part extension
 * gets the rest ("plant.prc025" becomes "plant.prc025.json").
 */
export function completePath(path: string, filters: readonly FileFilter[]): string {
  const extensions = filters.flatMap((filter) => filter.extensions).filter((extension) => extension !== "");
  const first = extensions[0];
  if (first === undefined) return path;
  const name = baseName(path).toLowerCase();
  if (extensions.some((extension) => name.endsWith(`.${extension.toLowerCase()}`))) return path;
  const parts = first.split(".");
  for (let typed = parts.length - 1; typed > 0; typed--) {
    const begun = `.${parts.slice(0, typed).join(".").toLowerCase()}`;
    if (name.endsWith(begun) && name.length > begun.length) return `${path}.${parts.slice(typed).join(".")}`;
  }
  return `${path}.${first}`;
}

/**
 * Ask where to save. The save dialog has already asked about replacing the
 * name the user typed; when an extension is added, the file that will really
 * be written is another one, and nobody has been asked about that one yet.
 * Then the question is put here, and "no" goes back to the dialog.
 */
async function askSavePath(io: DesktopIo, suggestedName: string, filters: FileFilter[]): Promise<string | null> {
  let proposal = suggestedName;
  for (;;) {
    const chosen = await io.saveDialog(proposal, filters);
    if (!chosen) return null;
    const path = completePath(chosen, filters);
    if (path === chosen) return path;
    if (!(await io.exists(path))) return path;
    if (await io.confirmReplace(path)) return path;
    proposal = path;
  }
}

export function createDesktopFiles(io: DesktopIo): PlatformFiles {
  return {
    async openProjectFile(): Promise<OpenedFile | null> {
      const path = await io.openDialog(PROJECT_FILTERS);
      if (!path) return null;
      const text = await io.readText(path);
      return { name: baseName(path), path, ref: path, text };
    },

    async saveProjectFile(text: string, suggestedName: string, existing?: FileRef): Promise<SavedFile | null> {
      const path = typeof existing === "string" ? existing : await askSavePath(io, suggestedName, PROJECT_FILTERS);
      if (!path) return null;
      await io.writeText(path, text);
      return { name: baseName(path), path, ref: path };
    },

    async saveBinaryFile(bytes: Uint8Array, suggestedName: string, filters: FileFilter[]): Promise<SavedFile | null> {
      const path = await askSavePath(io, suggestedName, filters);
      if (!path) return null;
      await io.writeBinary(path, bytes);
      return { name: baseName(path), path, ref: path };
    },
  };
}

/** Bytes as base64, for the one command argument that carries a binary file. */
export function toBase64(bytes: Uint8Array): string {
  let binary = "";
  const CHUNK = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + CHUNK));
  }
  return btoa(binary);
}
