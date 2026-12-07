// What makes a web view leave the application's page: the keys and the menu
// entry that reload it, and a file dropped on the window, which the web view
// opens in place of the page. In the desktop application each of these starts
// the program again, or replaces it, without asking about unsaved changes, so
// the desktop build takes them away (see window-tauri.ts).

/** The part of a keyboard event the decision needs. */
export interface ReloadKey {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
}

/** True for F5 (with any modifiers) and Ctrl+R / Cmd+R (with or without Shift). */
export function isReloadShortcut(event: ReloadKey): boolean {
  if (event.key === "F5") return true;
  if (event.altKey) return false;
  return (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "r";
}

/** True where the web view's own menu is wanted: in text fields, for copy and paste. */
export function wantsNativeContextMenu(target: EventTarget | null): boolean {
  if (typeof Element === "undefined" || !(target instanceof Element)) return false;
  return target.closest('input, textarea, [contenteditable=""], [contenteditable="true"]') !== null;
}

/** True when what is being dragged over the window comes from outside it and holds files. */
export function carriesFiles(transfer: { types: ArrayLike<string> } | null | undefined): boolean {
  return transfer != null && Array.from(transfer.types).includes("Files");
}

/** Written as an object: Node's `EventTarget` (the unit tests) does not remove a listener by `true`. */
const CAPTURE = { capture: true } as const;

/**
 * Keep the web view on the application's page. On `target` (the window):
 *
 * - F5 and Ctrl/Cmd+R do nothing;
 * - the web view's own context menu, with its "Reload" entry, is not shown
 *   outside text fields (the application's own menus are not affected);
 * - a file dragged in from outside is refused, unless a part of the
 *   application has already accepted it, so the web view does not open the
 *   file in place of the page.
 *
 * Keys and menu are taken in the capture phase: no dialog and no component
 * can keep them from being seen here. Returns a function that removes the
 * guard.
 */
export function installReloadGuard(target: EventTarget): () => void {
  const onKeyDown = (event: Event) => {
    if (isReloadShortcut(event as KeyboardEvent)) event.preventDefault();
  };
  const onContextMenu = (event: Event) => {
    if (!wantsNativeContextMenu(event.target)) event.preventDefault();
  };
  const onFileDrag = (event: Event) => {
    const transfer = (event as DragEvent).dataTransfer;
    if (event.defaultPrevented || !carriesFiles(transfer)) return;
    event.preventDefault();
    // Over the window the pointer shows that the file cannot be dropped here.
    if (transfer && event.type === "dragover") transfer.dropEffect = "none";
  };
  target.addEventListener("keydown", onKeyDown, CAPTURE);
  target.addEventListener("contextmenu", onContextMenu, CAPTURE);
  target.addEventListener("dragover", onFileDrag);
  target.addEventListener("drop", onFileDrag);
  return () => {
    target.removeEventListener("keydown", onKeyDown, CAPTURE);
    target.removeEventListener("contextmenu", onContextMenu, CAPTURE);
    target.removeEventListener("dragover", onFileDrag);
    target.removeEventListener("drop", onFileDrag);
  };
}
