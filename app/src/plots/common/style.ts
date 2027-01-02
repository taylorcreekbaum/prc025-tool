// The look of the plots, in one place. Every mark is painted through a
// class, and every colour of a class is a token. On the page the tokens are
// custom properties that follow the theme of the application (root
// attribute `data-theme`, styles/app.css); in an exported drawing the same
// rules are written out with fixed values, so the export carries its own
// styles and refers to nothing of the page.
//
// Colour is chosen by the job it does:
//   - chrome (surface, grid, frame, text) takes the application's own
//     variables, so a plot sits in a panel like any other content;
//   - the three hues that tell kinds of line apart (series 1 to 3) are the
//     application's accent blue with an orange and a teal. Each set was
//     run through the palette validator of the chart method against the
//     surface it is drawn on, all pairs: lightness band, chroma floor,
//     separation under protanopia and deuteranopia, separation in normal
//     vision, and 3:1 contrast. Light on #ffffff: #0b62c4, #c2570c, #008f74.
//     Dark on #22262c: #559fee, #e76624, #00a888 (the dark accent #5ea6f2
//     lies a hair above the lightness band, so the blue is one step darker);
//   - limits and load are reference marks and wear the text inks;
//   - the status red marks one state only (the element operates at a load
//     point) and always comes with its own shape.
// No kind of line is told from another by colour alone: each has its own
// dash pattern and weight, and the two load marks differ in shape.

import { useInsertionEffect } from "react";

export interface PlotToken {
  /** Name without the `--plot-` prefix. */
  readonly name: string;
  readonly light: string;
  readonly dark: string;
  /** Value in an exported drawing; `null` for a token only the page uses. */
  readonly standalone: string | null;
}

export const PLOT_TOKENS: readonly PlotToken[] = [
  { name: "font", light: "inherit", dark: "inherit", standalone: "Helvetica,Arial,sans-serif" },
  { name: "surface", light: "var(--surface, #ffffff)", dark: "var(--surface, #22262c)", standalone: "#ffffff" },
  { name: "surface-2", light: "var(--surface-2, #f6f7f9)", dark: "var(--surface-2, #1c1f24)", standalone: null },
  { name: "ink", light: "var(--text, #1b1f24)", dark: "var(--text, #e2e5ea)", standalone: "#1b1f24" },
  { name: "ink-muted", light: "var(--text-muted, #5d6673)", dark: "var(--text-muted, #98a1ae)", standalone: "#5d6673" },
  { name: "grid", light: "var(--border, #d3d7de)", dark: "var(--border, #343a44)", standalone: "#d3d7de" },
  { name: "grid-minor", light: "var(--hover, #e6e9ee)", dark: "var(--hover, #2d323a)", standalone: "#e6e9ee" },
  { name: "frame", light: "var(--border-strong, #aeb5c0)", dark: "var(--border-strong, #4d5562)", standalone: "#aeb5c0" },
  { name: "hover", light: "var(--hover, #e6e9ee)", dark: "var(--hover, #2d323a)", standalone: null },
  { name: "focus", light: "var(--focus, #0b62c4)", dark: "var(--focus, #5ea6f2)", standalone: "#0b62c4" },
  {
    name: "accent-soft",
    light: "var(--accent-soft, rgba(11, 98, 196, 0.12))",
    dark: "var(--accent-soft, rgba(94, 166, 242, 0.18))",
    standalone: null,
  },
  { name: "shadow", light: "var(--shadow, 0 4px 16px rgba(20, 24, 30, 0.18))", dark: "var(--shadow, 0 4px 18px rgba(0, 0, 0, 0.5))", standalone: null },
  { name: "danger", light: "var(--danger, #c0262d)", dark: "var(--danger, #f07178)", standalone: "#c0262d" },
  { name: "series-1", light: "#0b62c4", dark: "#559fee", standalone: "#0b62c4" },
  { name: "series-2", light: "#c2570c", dark: "#e76624", standalone: "#c2570c" },
  { name: "series-3", light: "#008f74", dark: "#00a888", standalone: "#008f74" },
  { name: "wash", light: "0.12", dark: "0.2", standalone: "0.12" },
  { name: "dim", light: "0.35", dark: "0.4", standalone: "0.35" },
];

/** The validated hues, for the check of the palette in the tests and in the gallery. */
export const SERIES_HUES = {
  light: { surface: "#ffffff", hues: ["#0b62c4", "#c2570c", "#008f74"] },
  dark: { surface: "#22262c", hues: ["#559fee", "#e76624", "#00a888"] },
} as const;

const v = (name: string) => `var(--plot-${name})`;

/**
 * Rules of the marks inside a drawing. They hold for the page and for an
 * exported drawing alike, and use nothing but classes and tokens.
 */
export const MARK_RULES = `
.plot-svg{font-family:${v("font")};font-size:11px}
.plot-surface{fill:${v("surface")}}
.plot-grid{fill:none;stroke:${v("grid")};stroke-width:1;shape-rendering:crispEdges}
.plot-grid-minor{stroke:${v("grid-minor")}}
.plot-zero{fill:none;stroke:${v("ink-muted")};stroke-opacity:0.6;stroke-width:1;shape-rendering:crispEdges}
.plot-frame{fill:none;stroke:${v("frame")};stroke-width:1;shape-rendering:crispEdges}
.plot-tick{fill:none;stroke:${v("frame")};stroke-width:1;shape-rendering:crispEdges}
.plot-tick-label{fill:${v("ink-muted")};font-size:11px;font-variant-numeric:tabular-nums}
.plot-axis-title{fill:${v("ink-muted")};font-size:11px}
.plot-note{fill:${v("ink-muted")};font-size:12px;stroke:${v("surface")};stroke-width:4;stroke-linejoin:round;paint-order:stroke}
.plot-title-text{fill:${v("ink")};font-size:12px;font-weight:600}
.plot-caption-text{fill:${v("ink-muted")};font-size:11px}
.plot-key-text{fill:${v("ink")};font-size:11px}
.plot-key-neutral{fill:none;stroke:${v("ink-muted")};stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round}
.plot-label{fill:${v("ink")};font-size:11px;font-weight:600;stroke:${v("surface")};stroke-width:3;stroke-linejoin:round;paint-order:stroke}
.plot-label.is-dimmed{font-weight:400}
.plot-highlight{fill:none;stroke:${v("focus")};stroke-width:2}
.is-dimmed{opacity:${v("dim")}}
.plot-rx-region{fill:${v("series-1")};fill-opacity:${v("wash")};stroke:none}
.plot-rx-characteristic{fill:none;stroke:${v("series-1")};stroke-width:2;stroke-linejoin:round;stroke-linecap:round}
.plot-rx-mta{fill:none;stroke:${v("series-1")};stroke-width:1.25;stroke-dasharray:12 3 2 3}
.plot-rx-blinder{fill:none;stroke:${v("series-2")};stroke-width:1.5;stroke-dasharray:14 5}
.plot-rx-encroachment{fill:none;stroke:${v("series-3")};stroke-width:2;stroke-linejoin:round;stroke-dasharray:3 2.5}
.plot-rx-limit{fill:none;stroke:${v("ink-muted")};stroke-width:1.5;stroke-dasharray:7 4}
.plot-rx-limit.is-selected{stroke:${v("ink")};stroke-width:2.5}
.plot-rx-ray{fill:none;stroke:${v("ink-muted")};stroke-width:1.25;stroke-linecap:round;stroke-dasharray:0.1 4}
.plot-rx-ray.is-selected{stroke:${v("ink")};stroke-width:1.75}
.plot-rx-dot{stroke:none}
.plot-rx-dot.plot-rx-characteristic,.plot-rx-dot.plot-rx-mta,.plot-rx-dot.plot-rx-region{fill:${v("series-1")};fill-opacity:1}
.plot-rx-dot.plot-rx-blinder{fill:${v("series-2")}}
.plot-rx-dot.plot-rx-encroachment{fill:${v("series-3")}}
.plot-rx-dot.plot-rx-limit,.plot-rx-dot.plot-rx-ray{fill:${v("ink-muted")}}
.plot-rx-end{fill:none;stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:none}
.plot-rx-quiet .plot-mark{fill:${v("surface")};stroke:${v("ink")};stroke-width:1.5}
.plot-rx-operating .plot-mark{fill:${v("danger")};stroke:${v("surface")};stroke-width:2;paint-order:stroke}
.plot-rx-quiet .plot-ring{fill:none;stroke:${v("ink")};stroke-width:1}
.plot-rx-operating .plot-ring{fill:none;stroke:${v("danger")};stroke-width:1}
`.trim();

/** Rules of what stands around a drawing on the page: tool bar, legend, readout, table. */
export const CHROME_RULES = `
.plot{display:flex;flex-direction:column;gap:6px;min-width:0;margin:0;color:${v("ink")}}
.plot-toolbar{display:flex;flex-wrap:wrap;align-items:center;gap:4px}
.plot-title{font-size:12px;font-weight:600}
.plot-button{height:24px;padding:0 8px;border:1px solid ${v("frame")};border-radius:3px;background:${v("surface")};color:inherit;font:inherit;font-size:12px;white-space:nowrap;cursor:pointer}
.plot-button:hover:not(:disabled){background:${v("hover")}}
.plot-button:disabled{opacity:0.45;cursor:default}
.plot-button[aria-pressed="true"],.plot-button[aria-checked="true"],.plot-button[aria-expanded="true"]{border-color:${v("focus")};background:${v("accent-soft")}}
.plot-group{display:inline-flex}
.plot-group .plot-button{border-radius:0}
.plot-group .plot-button+.plot-button{margin-left:-1px}
.plot-group .plot-button:first-child{border-radius:3px 0 0 3px}
.plot-group .plot-button:last-child{border-radius:0 3px 3px 0}
.plot-gap{width:6px}
.plot-stage{position:relative;align-self:stretch;min-width:0;border-radius:3px;touch-action:none}
.plot-stage:focus-visible{outline:2px solid ${v("focus")};outline-offset:1px}
.plot-svg{display:block;-webkit-user-select:none;user-select:none}
.plot-pointer{fill:transparent;cursor:grab}
.plot-pointer.is-dragging{cursor:grabbing}
.plot-readout{position:absolute;z-index:2;min-width:150px;max-width:260px;padding:6px 8px;border:1px solid ${v("frame")};border-radius:3px;background:${v("surface")};box-shadow:${v("shadow")};font-size:12px;pointer-events:none}
.plot-readout-title{font-weight:600}
.plot-readout-note{color:${v("ink-muted")}}
.plot-readout dl{display:grid;grid-template-columns:auto auto;justify-content:space-between;gap:1px 12px;margin:4px 0 0}
.plot-readout dt{color:${v("ink-muted")}}
.plot-readout dd{margin:0;font-weight:600;text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
.plot-legend{display:flex;flex-wrap:wrap;gap:2px 6px;margin:0;padding:0;list-style:none;font-size:12px}
.plot-legend-item{display:inline-flex;align-items:center;gap:6px;height:22px;padding:0 6px 0 4px;border:1px solid transparent;border-radius:3px;background:none;color:inherit;font:inherit;font-size:12px;white-space:nowrap}
button.plot-legend-item{cursor:pointer}
button.plot-legend-item:hover{background:${v("hover")}}
.plot-legend-item[aria-pressed="false"]{color:${v("ink-muted")};text-decoration:line-through}
.plot-legend-item[aria-pressed="false"] .plot-key{opacity:0.3}
.plot-key{flex:none;overflow:visible}
.plot-caption{font-size:12px;color:${v("ink-muted")};-webkit-user-select:text;user-select:text}
.plot-caption p{margin:0}
.plot-table-wrap{max-height:280px;overflow:auto;border:1px solid ${v("grid")};border-radius:3px;-webkit-user-select:text;user-select:text}
.plot-table{width:100%;border-collapse:collapse;font-size:12px}
.plot-table caption{padding:6px 8px 4px;font-weight:600;text-align:left}
.plot-table th{position:sticky;top:0;padding:3px 10px 3px 8px;border-bottom:1px solid ${v("grid")};background:${v("surface-2")};color:${v("ink-muted")};font-weight:600;text-align:left;white-space:nowrap}
.plot-table td{padding:2px 10px 2px 8px;border-bottom:1px solid ${v("grid")};white-space:nowrap}
.plot-table .is-number{text-align:right;font-variant-numeric:tabular-nums}
.plot-sr-only{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip-path:inset(50%);white-space:nowrap;border:0}
@media print{.plot-toolbar,.plot-pointer,.plot-readout{display:none}}
`.trim();

function declarations(mode: "light" | "dark"): string {
  return PLOT_TOKENS.map((token) => `--plot-${token.name}:${token[mode]}`).join(";");
}

/** Replace every token in `rules` by its fixed value. */
function resolved(rules: string): string {
  return rules.replace(/var\(--plot-([a-z0-9-]+)\)/g, (whole, name: string) => {
    const token = PLOT_TOKENS.find((entry) => entry.name === name);
    return token?.standalone ?? whole;
  });
}

/** The style sheet of the plots on the page: tokens of both themes and all rules. */
export function plotStyleSheet(): string {
  return [
    `.plot{${declarations("light")}}`,
    `:root[data-theme="dark"] .plot{${declarations("dark")}}`,
    MARK_RULES,
    CHROME_RULES,
  ].join("\n");
}

/** The style sheet of an exported drawing: the rules of the marks with every colour written out. */
export function standaloneStyleSheet(): string {
  return resolved(MARK_RULES);
}

/** Id of the style element the plots put into the page. */
export const STYLE_ELEMENT_ID = "prc025-plot-styles";

/** Put the style sheet of the plots into the document, once. */
export function ensurePlotStyles(doc: Document): void {
  const sheet = plotStyleSheet();
  const existing = doc.getElementById(STYLE_ELEMENT_ID);
  if (existing) {
    if (existing.textContent !== sheet) existing.textContent = sheet;
    return;
  }
  const element = doc.createElement("style");
  element.id = STYLE_ELEMENT_ID;
  element.textContent = sheet;
  doc.head.appendChild(element);
}

/** A plot on the page brings its styles with it; nothing has to be added to a style sheet of the application. */
export function usePlotStyles(): void {
  useInsertionEffect(() => {
    ensurePlotStyles(document);
  }, []);
}
