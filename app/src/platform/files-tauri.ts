// Desktop file access: native dialogs from the Tauri dialog plugin, file
// contents through the read/write commands of the desktop shell. The logic
// is in files-tauri-core.ts.
import { invoke } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { createDesktopFiles, toBase64 } from "./files-tauri-core";
import { baseName, type PlatformFiles } from "./types";

export const files: PlatformFiles = createDesktopFiles({
  async openDialog(filters) {
    const path = await open({ multiple: false, directory: false, filters });
    return typeof path === "string" ? path : null;
  },
  saveDialog: (defaultPath, filters) => save({ defaultPath, filters }),
  confirmReplace: (path) =>
    ask(`"${baseName(path)}" already exists in this folder. Replace it?`, {
      title: "Save",
      kind: "warning",
      okLabel: "Replace",
      cancelLabel: "Cancel",
    }),
  exists: (path) => invoke<boolean>("path_exists", { path }),
  readText: (path) => invoke<string>("read_text_file", { path }),
  writeText: (path, contents) => invoke("write_text_file", { path, contents }),
  // Base64, not an array of numbers: a report of a few megabytes would
  // otherwise cross the boundary as several times its size in JSON.
  writeBinary: (path, bytes) => invoke("write_binary_file", { path, contentsBase64: toBase64(bytes) }),
});
