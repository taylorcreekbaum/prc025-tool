// Keys that reload the page of a web view. In the desktop application a
// reload starts the program again without asking about unsaved changes, so
// the desktop build swallows them (see window-tauri.ts).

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
