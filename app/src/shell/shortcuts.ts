// Keyboard shortcuts of the editor. They do not fire while typing in a field
// or while a dialog is open; plain keys (Delete, R, arrows, Enter) are left
// to the focused control when a button or menu has the focus.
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

function onKeyDown(event: KeyboardEvent): void {
  if (event.defaultPrevented || event.isComposing) return;
  if (isModalOpen() || isTypingTarget(event.target)) return;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const mod = IS_MAC ? event.metaKey : event.ctrlKey;

  if (key === "Escape") {
    if (ui().placing) ui().setPlacing(null);
    else if (ui().contextMenu) ui().closeContextMenu();
    else if (!isControlTarget(event.target)) editor().clearSelection();
    else return;
    event.preventDefault();
    return;
  }

  if (mod && !event.altKey) {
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

  if (event.altKey || event.ctrlKey || event.metaKey) return;
  if (isControlTarget(event.target)) return;

  switch (key) {
    case "Delete":
    case "Backspace":
      editor().deleteSelection();
      break;
    case "r":
      editor().rotateSelection(event.shiftKey ? -90 : 90);
      break;
    case "ArrowLeft":
      editor().nudgeSelection(-GRID, 0, event.repeat);
      break;
    case "ArrowRight":
      editor().nudgeSelection(GRID, 0, event.repeat);
      break;
    case "ArrowUp":
      editor().nudgeSelection(0, -GRID, event.repeat);
      break;
    case "ArrowDown":
      editor().nudgeSelection(0, GRID, event.repeat);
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
  window.addEventListener("keydown", onKeyDown);
  return () => window.removeEventListener("keydown", onKeyDown);
}
