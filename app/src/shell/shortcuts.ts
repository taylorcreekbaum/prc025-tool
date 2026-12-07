// Keyboard shortcuts of the editor. They do not fire while typing in a field
// or while a dialog is open; plain keys (Delete, R, arrows, Enter, W, C, Home,
// End) are left to the focused control when a button or menu has the focus.
import { cancelConnectionDrag } from "../canvas/bridge";
import { connectSelectedPair, cycleWires, selectAtEnd, selectInDirection } from "../canvas/keyboard";
import type { Side } from "../model/catalog";
import { GRID } from "../model/geometry";
import { editor } from "../store/editor";
import { isModalOpen, ui } from "../store/ui";
import {
  copySelection,
  cutSelection,
  newProject,
  openProject,
  openSelectedProperties,
  pasteClipboard,
  saveProject,
  saveProjectAs,
} from "./commands";
import { IS_MAC } from "./platform";

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  if (tag === "TEXTAREA" || tag === "SELECT") return true;
  if (tag !== "INPUT") return false;
  const type = (target as HTMLInputElement).type;
  return type !== "checkbox" && type !== "radio" && type !== "button" && type !== "submit";
}

const CONTROL_SELECTOR =
  'button, a[href], input, summary, [role="button"], [role="menuitem"], [role="tab"], [role="separator"][tabindex]';

function isControlTarget(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(CONTROL_SELECTOR) !== null;
}

function hasTextSelection(): boolean {
  const selection = window.getSelection();
  return selection !== null && !selection.isCollapsed && selection.toString().trim() !== "";
}

/**
 * Combinations the application owns and the browser also acts on (save the
 * page, open a file, new window, bookmark). Without a rule they would reach
 * the browser whenever the editor does not take them.
 */
const BROWSER_ALSO = new Set(["s", "o", "n", "d"]);

/**
 * While a dialog is open or a text field has the focus the editor's file and
 * duplicate shortcuts do nothing; they must not fall through to the browser
 * either (Ctrl+S would offer to save the web page). Runs before everything
 * else; `onKeyDown` then sees the event as handled.
 */
function guardBrowserShortcuts(event: KeyboardEvent): void {
  const mod = IS_MAC ? event.metaKey : event.ctrlKey;
  if (!mod || event.altKey || !BROWSER_ALSO.has(event.key.toLowerCase())) return;
  if (isModalOpen() || isTypingTarget(event.target)) event.preventDefault();
}

const ARROWS: Record<string, { side: Side; dx: number; dy: number }> = {
  ArrowLeft: { side: "left", dx: -GRID, dy: 0 },
  ArrowRight: { side: "right", dx: GRID, dy: 0 },
  ArrowUp: { side: "top", dx: 0, dy: -GRID },
  ArrowDown: { side: "bottom", dx: 0, dy: GRID },
};

function onKeyDown(event: KeyboardEvent): void {
  if (event.defaultPrevented || event.isComposing) return;
  if (isModalOpen() || isTypingTarget(event.target)) return;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const mod = IS_MAC ? event.metaKey : event.ctrlKey;
  // A component is being dragged, a bus resized or a wire drawn with the
  // pointer: the keyboard leaves the diagram alone until the button is
  // released. (A step taken mid-drag would cut the drag in two, or remove
  // what is being dragged or wired.) Escape still abandons a wire.
  const dragging = editor().gestureBase !== null || ui().connecting !== null;

  if (key === "Escape") {
    if (cancelConnectionDrag()) {
      // The wire that was being drawn is dropped; nothing else changes.
    } else if (dragging) return;
    else if (ui().placing) ui().setPlacing(null);
    else if (ui().contextMenu) ui().closeContextMenu();
    else if (!isControlTarget(event.target)) editor().clearSelection();
    else return;
    event.preventDefault();
    return;
  }

  if (mod && !event.altKey) {
    if (dragging) {
      if ("zysoncxvda".includes(key) && key.length === 1) event.preventDefault();
      return;
    }
    switch (key) {
      case "z":
        if (event.shiftKey) editor().redo();
        else editor().undo();
        break;
      case "y":
        editor().redo();
        break;
      case "s":
        void (event.shiftKey ? saveProjectAs() : saveProject());
        break;
      case "o":
        void openProject();
        break;
      case "n":
        void newProject();
        break;
      case "c":
        if (hasTextSelection()) return; // copy the selected text as usual
        copySelection();
        break;
      case "x":
        cutSelection();
        break;
      case "v":
        pasteClipboard();
        break;
      case "d":
        editor().duplicate();
        break;
      case "a":
        editor().selectAll();
        break;
      default:
        return;
    }
    event.preventDefault();
    return;
  }

  if (event.ctrlKey || event.metaKey) return;
  if (isControlTarget(event.target)) return;
  if (dragging) return;

  const arrow = ARROWS[key];
  if (event.altKey) {
    // Alt+arrow: move the selection itself, from component to component.
    if (!arrow) return;
    selectInDirection(arrow.side, event.shiftKey);
    event.preventDefault();
    return;
  }
  if (arrow) {
    editor().nudgeSelection(arrow.dx, arrow.dy, event.repeat);
    event.preventDefault();
    return;
  }

  switch (key) {
    case "Delete":
    case "Backspace":
      editor().deleteSelection();
      break;
    case "r":
      editor().rotateSelection(event.shiftKey ? -90 : 90);
      break;
    case "Home":
      selectAtEnd("first");
      break;
    case "End":
      selectAtEnd("last");
      break;
    case "w":
      cycleWires(event.shiftKey);
      break;
    case "c":
      connectSelectedPair();
      break;
    case "Enter":
      if (!openSelectedProperties()) return;
      break;
    default:
      return;
  }
  event.preventDefault();
}

/** Start listening. Returns a function that stops it. */
export function installShortcuts(): () => void {
  window.addEventListener("keydown", guardBrowserShortcuts, true);
  window.addEventListener("keydown", onKeyDown);
  return () => {
    window.removeEventListener("keydown", guardBrowserShortcuts, true);
    window.removeEventListener("keydown", onKeyDown);
  };
}
