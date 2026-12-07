import { getCurrentWindow } from "@tauri-apps/api/window";
import { installReloadGuard } from "./reload";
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

    // The web view would reload the page on F5 or Ctrl+R and from the
    // "Reload" entry of its own context menu, and it would open a file
    // dropped on the window in place of the page: the application would
    // start again, or be gone, and the document with it, without a question.
    // None of these is offered.
    const removeReloadGuard = installReloadGuard(window);

    return () => {
      void unlisten.then((off) => off());
      removeReloadGuard();
    };
  },
};
