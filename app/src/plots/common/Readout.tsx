// The readout of the point under the pointer, or of the point the keys have
// moved to: what the point belongs to, then its values. The values are the
// strong element; the reader has the point and wants the numbers. It shows
// nothing that the table of the plot does not also hold, and it is
// announced when it changes, so it serves the keyboard as it serves hover.
import type { CSSProperties, ReactNode } from "react";

export interface ReadoutRow {
  readonly label: string;
  readonly value: string;
}

export interface ReadoutContent {
  /** What the point belongs to. */
  readonly title: string;
  /** Further lines about it: option, configuration, place in its line. */
  readonly notes: readonly string[];
  readonly rows: readonly ReadoutRow[];
}

export interface PlotReadoutProps {
  readonly content: ReadoutContent;
  /** Position of the point inside the stage, pixels. */
  readonly x: number;
  readonly y: number;
  readonly stageWidth: number;
  readonly stageHeight: number;
}

/** Distance of the box from its point. */
const OFFSET = 14;

/**
 * Where the box goes: beside the point, on the side with more room, so that
 * it never covers the point and never leaves the stage.
 */
export function readoutPlacement(x: number, y: number, stageWidth: number, stageHeight: number): CSSProperties {
  const style: CSSProperties = {};
  if (x <= stageWidth / 2) style.left = Math.round(x + OFFSET);
  else style.right = Math.round(stageWidth - x + OFFSET);
  if (y <= stageHeight / 2) style.top = Math.round(y + OFFSET);
  else style.bottom = Math.round(stageHeight - y + OFFSET);
  return style;
}

export function PlotReadout({ content, x, y, stageWidth, stageHeight }: PlotReadoutProps): ReactNode {
  return (
    <div className="plot-readout" role="status" aria-live="polite" style={readoutPlacement(x, y, stageWidth, stageHeight)}>
      <div className="plot-readout-title">{content.title}</div>
      {content.notes.map((note, index) => (
        <div key={index} className="plot-readout-note">
          {note}
        </div>
      ))}
      <dl>
        {content.rows.map((row) => (
          <div key={row.label} style={{ display: "contents" }}>
            <dt>{row.label}</dt>
            <dd>{row.value}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
