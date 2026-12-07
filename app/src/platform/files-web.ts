// Browser file access. Uses the File System Access API where the browser has
// it (Chromium), so "Save" can overwrite the opened file; elsewhere it falls
// back to a hidden file input for opening and a download for saving.
import type { FileFilter, FileRef, OpenedFile, PlatformFiles, SavedFile } from "./types";
import { readFileText } from "./text";

interface PickerType {
  description: string;
  accept: Record<string, string[]>;
}
interface OpenPickerOptions {
  types?: PickerType[];
  multiple?: boolean;
  excludeAcceptAllOption?: boolean;
}
interface SavePickerOptions {
  types?: PickerType[];
  suggestedName?: string;
}
interface PickerWindow {
  showOpenFilePicker?: (options?: OpenPickerOptions) => Promise<FileSystemFileHandle[]>;
  showSaveFilePicker?: (options?: SavePickerOptions) => Promise<FileSystemFileHandle>;
}

const PROJECT_TYPES: PickerType[] = [
  { description: "PRC-025 Loadability Studio project", accept: { "application/json": [".json"] } },
];

const MIME: Record<string, string> = {
  pdf: "application/pdf",
  csv: "text/csv",
  json: "application/json",
  svg: "image/svg+xml",
  png: "image/png",
  xlsx: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  typ: "text/plain",
  txt: "text/plain",
};

function pickers(): PickerWindow {
  return window as unknown as PickerWindow;
}

/** The user closing a picker is not an error. */
function isAbort(cause: unknown): boolean {
  return cause instanceof DOMException && cause.name === "AbortError";
}

async function writeHandle(handle: FileSystemFileHandle, data: string | Uint8Array): Promise<void> {
  const writable = await handle.createWritable();
  try {
    await writable.write(typeof data === "string" ? data : new Blob([data as BlobPart]));
  } finally {
    await writable.close();
  }
}

/** How long after the file dialog has closed a choice may still arrive. */
const CHOICE_GRACE_MS = 1000;

/** Open through a temporary hidden `<input type="file">`. */
function openWithInput(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.style.display = "none";
    input.setAttribute("data-testid", "file-input");
    input.setAttribute("aria-hidden", "true");
    input.tabIndex = -1;
    let settled = false;
    let timer: number | null = null;

    const finish = (file: File | null) => {
      if (settled) return;
      settled = true;
      if (timer !== null) window.clearTimeout(timer);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
      input.remove();
      resolve(file);
    };

    // Browsers without the "cancel" event say nothing when the dialog is
    // closed without a choice, and the Open command would wait for ever.
    // The window loses the focus to the dialog and gets it back when the
    // dialog closes; if no file has arrived a moment later, none was chosen.
    let dialogShown = false;
    const onBlur = () => {
      dialogShown = true;
    };
    const onFocus = () => {
      if (!dialogShown || timer !== null) return;
      timer = window.setTimeout(() => {
        timer = null;
        if ((input.files?.length ?? 0) === 0) finish(null);
      }, CHOICE_GRACE_MS);
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);

    input.addEventListener("change", () => finish(input.files?.[0] ?? null), { once: true });
    input.addEventListener("cancel", () => finish(null), { once: true });
    document.body.appendChild(input);
    input.click();
  });
}

/** Save by downloading. The browser decides where the file goes. */
function download(data: string | Uint8Array, name: string, mime: string): void {
  const blob = new Blob([data as BlobPart], { type: mime });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.style.display = "none";
  document.body.appendChild(link);
  link.click();
  link.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

function isHandle(ref: FileRef | undefined): ref is FileSystemFileHandle {
  return typeof ref === "object" && ref !== null && "createWritable" in ref;
}

function mimeFor(name: string): string {
  const extension = name.split(".").pop()?.toLowerCase() ?? "";
  return MIME[extension] ?? "application/octet-stream";
}

export const files: PlatformFiles = {
  async openProjectFile(): Promise<OpenedFile | null> {
    const open = pickers().showOpenFilePicker;
    if (open) {
      try {
        const [handle] = await open.call(window, { types: PROJECT_TYPES, multiple: false });
        if (!handle) return null;
        const file = await handle.getFile();
        return { name: file.name, ref: handle, text: await readFileText(file) };
      } catch (cause) {
        if (isAbort(cause)) return null;
        throw cause;
      }
    }
    const file = await openWithInput(".json,application/json");
    if (!file) return null;
    return { name: file.name, text: await readFileText(file) };
  },

  async saveProjectFile(text: string, suggestedName: string, existing?: FileRef): Promise<SavedFile | null> {
    if (isHandle(existing)) {
      await writeHandle(existing, text);
      return { name: existing.name, ref: existing };
    }
    const save = pickers().showSaveFilePicker;
    if (save) {
      try {
        const handle = await save.call(window, { types: PROJECT_TYPES, suggestedName });
        await writeHandle(handle, text);
        return { name: handle.name, ref: handle };
      } catch (cause) {
        if (isAbort(cause)) return null;
        throw cause;
      }
    }
    download(text, suggestedName, "application/json");
    return { name: suggestedName, unconfirmed: true };
  },

  async saveBinaryFile(bytes: Uint8Array, suggestedName: string, filters: FileFilter[]): Promise<SavedFile | null> {
    const save = pickers().showSaveFilePicker;
    if (save) {
      try {
        const types = filters
          .filter((filter) => filter.extensions.length > 0)
          .map((filter) => ({
            description: filter.name,
            accept: { [mimeFor(`x.${filter.extensions[0]}`)]: filter.extensions.map((e) => `.${e}`) },
          }));
        const handle = await save.call(window, { types, suggestedName });
        await writeHandle(handle, bytes);
        return { name: handle.name, ref: handle };
      } catch (cause) {
        if (isAbort(cause)) return null;
        throw cause;
      }
    }
    download(bytes, suggestedName, mimeFor(suggestedName));
    return { name: suggestedName, unconfirmed: true };
  },
};
