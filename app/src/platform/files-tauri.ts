// Desktop file access: native dialogs from the Tauri dialog plugin, file
// contents through the read/write commands of the desktop shell.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { baseName, type FileFilter, type FileRef, type OpenedFile, type PlatformFiles, type SavedFile } from "./types";

const PROJECT_FILTERS: FileFilter[] = [
  { name: "PRC-025 Loadability Studio project", extensions: ["prc025.json", "json"] },
];

export const files: PlatformFiles = {
  async openProjectFile(): Promise<OpenedFile | null> {
    const path = await open({ multiple: false, directory: false, filters: PROJECT_FILTERS });
    if (typeof path !== "string") return null;
    const text = await invoke<string>("read_text_file", { path });
    return { name: baseName(path), path, ref: path, text };
  },

  async saveProjectFile(text: string, suggestedName: string, existing?: FileRef): Promise<SavedFile | null> {
    let path = typeof existing === "string" ? existing : null;
    if (!path) {
      path = await save({ defaultPath: suggestedName, filters: PROJECT_FILTERS });
      if (!path) return null;
      if (!/\.json$/i.test(path)) path += ".prc025.json";
    }
    await invoke("write_text_file", { path, contents: text });
    return { name: baseName(path), path, ref: path };
  },

  async saveBinaryFile(bytes: Uint8Array, suggestedName: string, filters: FileFilter[]): Promise<SavedFile | null> {
    const path = await save({ defaultPath: suggestedName, filters });
    if (!path) return null;
    await invoke("write_binary_file", { path, contents: Array.from(bytes) });
    return { name: baseName(path), path, ref: path };
  },
};
