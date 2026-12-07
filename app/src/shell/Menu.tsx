// A pop-up menu: used for the canvas context menus and the toolbar drop-downs.
// Arrow keys move, Enter or Space chooses, Escape or a click elsewhere closes.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";

export type MenuEntry =
  | {
      kind?: "item";
      id: string;
      label: string;
      icon?: ReactNode;
      /** Shortcut text shown at the right (already formatted). */
      shortcut?: string;
      /** Second line under the label. */
      description?: string;
      disabled?: boolean;
      onSelect(): void;
    }
  | { kind: "separator"; id: string };

export interface MenuProps {
  /** Accessible name of the menu. */
  label: string;
  testId: string;
  /** Preferred position of the top-left corner (viewport coordinates). */
  x: number;
  y: number;
  entries: MenuEntry[];
  onClose(): void;
  /** Minimum width in px. */
  minWidth?: number;
}

export function Menu({ label, testId, x, y, entries, onClose, minWidth = 180 }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: x, top: y });

  // Keep the menu inside the window.
  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    const rect = element.getBoundingClientRect();
    const left = Math.max(4, Math.min(x, window.innerWidth - rect.width - 4));
    const top = Math.max(4, Math.min(y, window.innerHeight - rect.height - 4));
    setPosition({ left, top });
  }, [x, y, entries.length]);

  // Focus the first usable item; give focus back when the menu closes.
  useEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const first = menu.current?.querySelector<HTMLElement>('[role="menuitem"]:not([aria-disabled="true"])');
    (first ?? menu.current)?.focus({ preventScroll: true });
    return () => {
      // Give focus back unless something else (a dialog opened by the chosen
      // item, for example) has taken it in the meantime.
      const active = document.activeElement;
      const free = !active || active === document.body || !active.isConnected;
      if (free && previous && previous.isConnected) previous.focus({ preventScroll: true });
    };
  }, []);

  const items = () =>
    Array.from(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not([aria-disabled="true"])') ?? []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.stopPropagation();
    const list = items();
    const index = list.indexOf(document.activeElement as HTMLElement);
    switch (event.key) {
      case "Escape":
      case "Tab":
        event.preventDefault();
        onClose();
        return;
      case "ArrowDown":
        event.preventDefault();
        list[(index + 1) % Math.max(list.length, 1)]?.focus();
        return;
      case "ArrowUp":
        event.preventDefault();
        list[(index - 1 + list.length) % Math.max(list.length, 1)]?.focus();
        return;
      case "Home":
        event.preventDefault();
        list[0]?.focus();
        return;
      case "End":
        event.preventDefault();
        list[list.length - 1]?.focus();
        return;
      default:
    }
  };

  return createPortal(
    <div
      className="menu-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={menu}
        className="menu"
        role="menu"
        aria-label={label}
        data-testid={testId}
        tabIndex={-1}
        style={{ left: position.left, top: position.top, minWidth }}
        onKeyDown={onKeyDown}
      >
        {entries.map((entry) =>
          entry.kind === "separator" ? (
            <div key={entry.id} className="menu-separator" role="separator" />
          ) : (
            <button
              key={entry.id}
              type="button"
              role="menuitem"
              className="menu-item"
              data-testid={`menu-${entry.id}`}
              aria-disabled={entry.disabled ? "true" : undefined}
              tabIndex={-1}
              onClick={() => {
                if (entry.disabled) return;
                onClose();
                entry.onSelect();
              }}
              onMouseEnter={(event) => {
                if (!entry.disabled) event.currentTarget.focus({ preventScroll: true });
              }}
            >
              <span className="menu-icon">{entry.icon}</span>
              <span className="menu-text">
                <span className="menu-label">{entry.label}</span>
                {entry.description && <span className="menu-description">{entry.description}</span>}
              </span>
              {entry.shortcut && <span className="menu-shortcut">{entry.shortcut}</span>}
            </button>
          ),
        )}
      </div>
    </div>,
    document.body,
  );
}
