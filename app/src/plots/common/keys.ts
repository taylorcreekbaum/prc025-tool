// What the keys do on a plot that has the keyboard focus. Every action of
// the pointer has a key: wheel and drag (zoom, pan), double click (fit) and
// hover (the readout, which the keys move from point to point).

export type PlotKeyAction =
  | { readonly type: "zoom"; readonly factor: number }
  /** Move the view by this share of its width and height; +x is right, +y is up. */
  | { readonly type: "pan"; readonly x: number; readonly y: number }
  | { readonly type: "fit" }
  /** Move the readout by this many points, or by this many lines and marks (`item`). */
  | { readonly type: "step"; readonly by: 1 | -1; readonly unit: "point" | "item" }
  | { readonly type: "dismiss" };

/** Magnification of one press of plus, and of one notch of the wheel. */
export const ZOOM_STEP = 1.25;
/** Share of the view one press of an arrow key moves it. */
export const PAN_STEP = 0.1;

export interface KeyPress {
  readonly key: string;
  readonly shiftKey?: boolean;
  readonly ctrlKey?: boolean;
  readonly metaKey?: boolean;
  readonly altKey?: boolean;
}

/** The action of a key, or `null` for a key the plot leaves alone. */
export function keyAction(press: KeyPress): PlotKeyAction | null {
  if (press.ctrlKey || press.metaKey || press.altKey) return null;
  const fine = press.shiftKey === true;
  const pan = fine ? PAN_STEP / 5 : PAN_STEP;
  switch (press.key) {
    case "+":
    case "=":
      return { type: "zoom", factor: ZOOM_STEP };
    case "-":
    case "_":
      return { type: "zoom", factor: 1 / ZOOM_STEP };
    case "ArrowLeft":
      return { type: "pan", x: -pan, y: 0 };
    case "ArrowRight":
      return { type: "pan", x: pan, y: 0 };
    case "ArrowUp":
      return { type: "pan", x: 0, y: pan };
    case "ArrowDown":
      return { type: "pan", x: 0, y: -pan };
    case "0":
    case "Home":
      return { type: "fit" };
    case ".":
      return { type: "step", by: 1, unit: "point" };
    case ",":
      return { type: "step", by: -1, unit: "point" };
    case "PageDown":
      return { type: "step", by: 1, unit: "item" };
    case "PageUp":
      return { type: "step", by: -1, unit: "item" };
    case "Escape":
      return { type: "dismiss" };
    default:
      return null;
  }
}

/** The keys in words, for the description of the plot. */
export const KEY_HELP =
  "Keys: plus and minus zoom, the arrow keys move the view, 0 shows everything, " +
  "period and comma move the readout to the next and the previous point, " +
  "Page Down and Page Up to the next and the previous line or mark, Escape closes the readout.";
