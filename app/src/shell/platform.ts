// Keyboard conventions of the platform the application runs on.

export const IS_MAC =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/**
 * Text of a shortcut for tooltips and menus. Write shortcuts with "Mod" for
 * the main modifier: "Mod+Shift+S" reads "Ctrl+Shift+S", or "⇧⌘S" on macOS.
 */
export function shortcutLabel(shortcut: string): string {
  const keys = shortcut.split("+");
  if (!IS_MAC) return keys.map((key) => (key === "Mod" ? "Ctrl" : key)).join("+");
  const symbols: Record<string, string> = { Mod: "⌘", Shift: "⇧", Alt: "⌥", Delete: "⌫" };
  const order = ["Alt", "Shift", "Mod"];
  const modifiers = order.filter((key) => keys.includes(key)).map((key) => symbols[key]);
  const rest = keys.filter((key) => !order.includes(key)).map((key) => symbols[key] ?? key);
  return [...modifiers, ...rest].join("");
}

/** Value for `aria-keyshortcuts`. */
export function ariaShortcut(shortcut: string): string {
  return shortcut
    .split("+")
    .map((key) => (key === "Mod" ? (IS_MAC ? "Meta" : "Control") : key))
    .join("+");
}
