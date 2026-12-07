import { describe, expect, it } from "vitest";
import { isReloadShortcut } from "./reload";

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
