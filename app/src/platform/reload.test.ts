import { afterEach, describe, expect, it, vi } from "vitest";
import { carriesFiles, installReloadGuard, isReloadShortcut, wantsNativeContextMenu } from "./reload";

const key = (key: string, modifiers: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean }> = {}) => ({
  key,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  ...modifiers,
});

describe("keys that would reload the desktop window", () => {
  it("recognises F5 and Ctrl/Cmd+R, with or without Shift", () => {
    expect(isReloadShortcut(key("F5"))).toBe(true);
    expect(isReloadShortcut(key("F5", { ctrlKey: true }))).toBe(true);
    expect(isReloadShortcut(key("r", { ctrlKey: true }))).toBe(true);
    expect(isReloadShortcut(key("R", { ctrlKey: true }))).toBe(true); // with Shift
    expect(isReloadShortcut(key("r", { metaKey: true }))).toBe(true);
  });

  it("leaves the editor's own keys alone", () => {
    expect(isReloadShortcut(key("r"))).toBe(false); // rotate
    expect(isReloadShortcut(key("R"))).toBe(false); // rotate back
    expect(isReloadShortcut(key("r", { ctrlKey: true, altKey: true }))).toBe(false);
    expect(isReloadShortcut(key("s", { ctrlKey: true }))).toBe(false);
    expect(isReloadShortcut(key("F4"))).toBe(false);
  });
});

/** Stands in for a DOM element: it only has to answer whether it lies in a text field. */
class FakeElement extends EventTarget {
  constructor(private readonly inTextField: boolean) {
    super();
  }
  closest(): FakeElement | null {
    return this.inTextField ? this : null;
  }
}

/** A cancelable event with the given properties, as the web view would send it. */
function send(target: EventTarget, type: string, properties: object = {}): Event {
  const event = Object.assign(new Event(type, { cancelable: true }), properties);
  target.dispatchEvent(event);
  return event;
}

const transfer = (...types: string[]) => ({ types, dropEffect: "copy" });

describe("keeping the desktop web view on the application's page", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("swallows the reload keys and nothing else", () => {
    const window = new EventTarget();
    installReloadGuard(window);
    expect(send(window, "keydown", key("F5")).defaultPrevented).toBe(true);
    expect(send(window, "keydown", key("r", { ctrlKey: true })).defaultPrevented).toBe(true);
    expect(send(window, "keydown", key("R", { ctrlKey: true })).defaultPrevented).toBe(true);
    expect(send(window, "keydown", key("r", { metaKey: true })).defaultPrevented).toBe(true);
    expect(send(window, "keydown", key("r")).defaultPrevented).toBe(false);
    expect(send(window, "keydown", key("s", { ctrlKey: true })).defaultPrevented).toBe(false);
    expect(send(window, "keydown", key("Delete")).defaultPrevented).toBe(false);
  });

  it("takes keys and menu on the way down, where no dialog or component can keep them away", () => {
    const window = new EventTarget();
    const add = vi.spyOn(window, "addEventListener");
    installReloadGuard(window);
    const capture = Object.fromEntries(
      add.mock.calls.map(([type, , options]) => [type, typeof options === "object" && options.capture === true]),
    );
    // Files are looked at on the way up: a part of the application may accept them first.
    expect(capture).toEqual({ keydown: true, contextmenu: true, dragover: false, drop: false });
  });

  it("shows no menu of the web view, except in text fields", () => {
    vi.stubGlobal("Element", FakeElement);
    const toolbar = new FakeElement(false);
    installReloadGuard(toolbar);
    expect(send(toolbar, "contextmenu").defaultPrevented).toBe(true);

    const field = new FakeElement(true);
    installReloadGuard(field);
    expect(send(field, "contextmenu").defaultPrevented).toBe(false);

    expect(wantsNativeContextMenu(toolbar)).toBe(false);
    expect(wantsNativeContextMenu(field)).toBe(true);
    expect(wantsNativeContextMenu(null)).toBe(false);
  });

  it("refuses a file dropped on the window, which the web view would open in place of the page", () => {
    const window = new EventTarget();
    installReloadGuard(window);

    const over = transfer("Files");
    expect(send(window, "dragover", { dataTransfer: over }).defaultPrevented).toBe(true);
    expect(over.dropEffect).toBe("none");
    expect(send(window, "drop", { dataTransfer: transfer("Files") }).defaultPrevented).toBe(true);

    // A component dragged from the palette is none of its business.
    const palette = transfer("application/x-prc025-component");
    expect(send(window, "dragover", { dataTransfer: palette }).defaultPrevented).toBe(false);
    expect(palette.dropEffect).toBe("copy");
    expect(send(window, "drop", { dataTransfer: palette }).defaultPrevented).toBe(false);
    expect(send(window, "drop", { dataTransfer: null }).defaultPrevented).toBe(false);

    expect(carriesFiles(transfer("text/plain", "Files"))).toBe(true);
    expect(carriesFiles(transfer("text/plain"))).toBe(false);
    expect(carriesFiles(null)).toBe(false);
  });

  it("leaves a file alone that a part of the application has accepted", () => {
    const window = new EventTarget();
    // A drop zone further in has taken the file before the event reaches the window.
    window.addEventListener("dragover", (event) => event.preventDefault());
    installReloadGuard(window);
    const over = transfer("Files");
    send(window, "dragover", { dataTransfer: over });
    expect(over.dropEffect).toBe("copy");
  });

  it("is removed again", () => {
    const window = new EventTarget();
    const remove = installReloadGuard(window);
    remove();
    expect(send(window, "keydown", key("F5")).defaultPrevented).toBe(false);
    expect(send(window, "contextmenu").defaultPrevented).toBe(false);
    expect(send(window, "drop", { dataTransfer: transfer("Files") }).defaultPrevented).toBe(false);
  });
});
