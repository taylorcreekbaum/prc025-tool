import type { PlatformWindow } from "./types";

export const platformWindow: PlatformWindow = {
  isDesktop: false,

  setTitle(title: string): void {
    document.title = title;
  },

  installCloseGuard({ isDirty }): () => void {
    // Browsers only allow their own generic prompt here.
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (!isDirty()) return;
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  },
};
