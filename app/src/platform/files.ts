// File access singleton. `@backend/files` is a build-time alias:
//   web build      -> ./files-web.ts    (File System Access API, or download + file input)
//   desktop build  -> ./files-tauri.ts  (native dialogs + read/write commands)
import { files as implementation } from "@backend/files";
import type { PlatformFiles } from "./types";

export type { FileFilter, FileRef, OpenedFile, PlatformFiles, SavedFile } from "./types";
export { PROJECT_EXTENSION, baseName, withProjectExtension } from "./types";

export const files: PlatformFiles = implementation;

export const openProjectFile: PlatformFiles["openProjectFile"] = () => files.openProjectFile();
export const saveProjectFile: PlatformFiles["saveProjectFile"] = (text, suggestedName, existing) =>
  files.saveProjectFile(text, suggestedName, existing);
export const saveBinaryFile: PlatformFiles["saveBinaryFile"] = (bytes, suggestedName, filters) =>
  files.saveBinaryFile(bytes, suggestedName, filters);
