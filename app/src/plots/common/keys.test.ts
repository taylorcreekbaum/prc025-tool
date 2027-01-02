import { describe, expect, it } from "vitest";
import { KEY_HELP, PAN_STEP, ZOOM_STEP, keyAction } from "./keys";

describe("the keys of a plot", () => {
  it("zoom with plus and minus, on either row of the keyboard", () => {
    expect(keyAction({ key: "+" })).toEqual({ type: "zoom", factor: ZOOM_STEP });
    expect(keyAction({ key: "=" })).toEqual({ type: "zoom", factor: ZOOM_STEP });
    expect(keyAction({ key: "-" })).toEqual({ type: "zoom", factor: 1 / ZOOM_STEP });
    expect(keyAction({ key: "_" })).toEqual({ type: "zoom", factor: 1 / ZOOM_STEP });
  });

  it("move the view with the arrows, in small steps with Shift", () => {
    expect(keyAction({ key: "ArrowLeft" })).toEqual({ type: "pan", x: -PAN_STEP, y: 0 });
    expect(keyAction({ key: "ArrowRight" })).toEqual({ type: "pan", x: PAN_STEP, y: 0 });
    expect(keyAction({ key: "ArrowUp" })).toEqual({ type: "pan", x: 0, y: PAN_STEP });
    expect(keyAction({ key: "ArrowDown" })).toEqual({ type: "pan", x: 0, y: -PAN_STEP });
    expect(keyAction({ key: "ArrowUp", shiftKey: true })).toEqual({ type: "pan", x: 0, y: PAN_STEP / 5 });
  });

  it("fit, step through the points and the lines, and close the readout", () => {
    expect(keyAction({ key: "0" })).toEqual({ type: "fit" });
    expect(keyAction({ key: "Home" })).toEqual({ type: "fit" });
    expect(keyAction({ key: "." })).toEqual({ type: "step", by: 1, unit: "point" });
    expect(keyAction({ key: "," })).toEqual({ type: "step", by: -1, unit: "point" });
    expect(keyAction({ key: "PageDown" })).toEqual({ type: "step", by: 1, unit: "item" });
    expect(keyAction({ key: "PageUp" })).toEqual({ type: "step", by: -1, unit: "item" });
    expect(keyAction({ key: "Escape" })).toEqual({ type: "dismiss" });
  });

  it("leave every other key and every shortcut of the application alone", () => {
    expect(keyAction({ key: "a" })).toBeNull();
    expect(keyAction({ key: "Tab" })).toBeNull();
    expect(keyAction({ key: "Enter" })).toBeNull();
    expect(keyAction({ key: "+", ctrlKey: true })).toBeNull();
    expect(keyAction({ key: "0", metaKey: true })).toBeNull();
    expect(keyAction({ key: "ArrowLeft", altKey: true })).toBeNull();
  });

  it("are all named in the description of the plot", () => {
    for (const word of ["plus", "minus", "arrow", "0", "period", "comma", "Page Down", "Page Up", "Escape"]) {
      expect(KEY_HELP).toContain(word);
    }
  });
});
