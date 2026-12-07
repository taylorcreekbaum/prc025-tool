import { getCurrentWindow } from "@tauri-apps/api/window";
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
    return () => {
      void unlisten.then((off) => off());
    };
  },
};
