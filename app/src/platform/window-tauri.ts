import { getCurrentWindow } from "@tauri-apps/api/window";
import { isReloadShortcut, wantsNativeContextMenu } from "./reload";
import type { PlatformWindow } from "./types";

export const platformWindow: PlatformWindow = {
  isDesktop: true,

  setTitle(title: string): void {
    document.title = title;
    void getCurrentWindow()
      .setTitle(title)
      .catch(() => undefined);
  },

  installCloseGuard({ isDirty, confirmDiscard }): () => void {
    const current = getCurrentWindow();
    let asking = false;
    const unlisten = current.onCloseRequested(async (event) => {
      if (!isDirty()) return;
      event.preventDefault();
      if (asking) return;
      asking = true;
      try {
        if (await confirmDiscard()) await current.destroy();
      } finally {
        asking = false;
      }
    });

    // The web view would reload the page on F5 or Ctrl+R, and from the
    // "Reload" entry of its own context menu: the application would start
    // again and the document would be gone without a question. Neither is
    // offered. (Capture phase, so it also holds while a dialog is open.)
    const onKeyDown = (event: KeyboardEvent) => {
      if (isReloadShortcut(event)) event.preventDefault();
    };
    const onContextMenu = (event: MouseEvent) => {
      if (!wantsNativeContextMenu(event.target)) event.preventDefault();
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("contextmenu", onContextMenu);

    return () => {
      void unlisten.then((off) => off());
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("contextmenu", onContextMenu);
    };
  },
};
