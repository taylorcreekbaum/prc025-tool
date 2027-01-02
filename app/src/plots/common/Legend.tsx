// The legend of a plot. Every entry shows its mark as the plot draws it (a
// piece of line with its pattern, a swatch, a marker) beside its name in the
// text colour: the name never wears the colour of the mark. An entry that
// can be switched off is a button; pressed means shown.
//
// `PlotLegend` is the legend on the page. `SvgLegend` writes the same
// entries into an exported drawing, which has no page around it.
import type { ReactNode } from "react";
import { textWidth } from "./layout";
import { px } from "./path";

/** Size of the box a mark of the legend is drawn in. */
export const KEY_WIDTH = 30;
export const KEY_HEIGHT = 14;

export interface LegendEntry {
  readonly key: string;
  readonly label: string;
  /** The mark, drawn inside a box of `KEY_WIDTH` by `KEY_HEIGHT`. */
  readonly swatch: ReactNode;
  /** True when the entry is switched off. */
  readonly hidden: boolean;
  /** False for an entry that only explains a mark and switches nothing. */
  readonly toggle: boolean;
}

export interface PlotLegendProps {
  readonly entries: readonly LegendEntry[];
  onToggle(key: string): void;
}

function Key({ children }: { children: ReactNode }) {
  return (
    <svg className="plot-key" width={KEY_WIDTH} height={KEY_HEIGHT} viewBox={`0 0 ${KEY_WIDTH} ${KEY_HEIGHT}`} aria-hidden="true">
      {children}
    </svg>
  );
}

export function PlotLegend({ entries, onToggle }: PlotLegendProps): ReactNode {
  if (entries.length === 0) return null;
  return (
    <ul className="plot-legend" aria-label="Legend">
      {entries.map((entry) => (
        <li key={entry.key}>
          {entry.toggle ? (
            <button
              type="button"
              className="plot-legend-item"
              aria-pressed={!entry.hidden}
              title={entry.hidden ? `Show: ${entry.label}` : `Hide: ${entry.label}`}
              data-legend={entry.key}
              onClick={() => onToggle(entry.key)}
            >
              <Key>{entry.swatch}</Key>
              <span>{entry.label}</span>
            </button>
          ) : (
            <span className="plot-legend-item" data-legend={entry.key}>
              <Key>{entry.swatch}</Key>
              <span>{entry.label}</span>
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

const ROW_HEIGHT = 18;
const COLUMN_GAP = 18;

/** Height of the legend of an exported drawing that is `width` pixels wide. */
export function svgLegendHeight(entries: readonly LegendEntry[], width: number): number {
  return svgLegendRows(entries, width).rows * ROW_HEIGHT;
}

function svgLegendRows(entries: readonly LegendEntry[], width: number): { columns: number; columnWidth: number; rows: number } {
  const widest = entries.reduce((most, entry) => Math.max(most, textWidth(entry.label)), 0);
  const columnWidth = KEY_WIDTH + 6 + widest + COLUMN_GAP;
  const columns = Math.max(1, Math.floor((width + COLUMN_GAP) / columnWidth));
  return { columns, columnWidth, rows: Math.ceil(entries.length / columns) };
}

/** The legend inside a drawing: the entries that are shown, in columns, row by row. */
export function SvgLegend({ entries, x, y, width }: { entries: readonly LegendEntry[]; x: number; y: number; width: number }): ReactNode {
  if (entries.length === 0) return null;
  const { columns, columnWidth } = svgLegendRows(entries, width);
  return (
    <g className="plot-key-list">
      {entries.map((entry, index) => {
        const left = x + (index % columns) * columnWidth;
        const top = y + Math.floor(index / columns) * ROW_HEIGHT;
        return (
          <g key={entry.key} transform={`translate(${px(left)} ${px(top)})`}>
            {entry.swatch}
            <text className="plot-key-text" x={KEY_WIDTH + 6} y={KEY_HEIGHT / 2} dy="0.32em">
              {entry.label}
            </text>
          </g>
        );
      })}
    </g>
  );
}
