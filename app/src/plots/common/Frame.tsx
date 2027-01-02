// What stands around the drawing of a plot on the page, the same for every
// kind of plot: a tool bar (fit, zoom, the controls of the plot, the table,
// export), the stage with the drawing, the legend, a caption and the table
// of the data. The stage takes the keyboard focus; its keys are in keys.ts.
import { useId, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { KEY_HELP, ZOOM_STEP } from "./keys";

export interface PlotFrameProps {
  /** Class of the kind of plot, beside `plot`: `plot-rx`. */
  readonly kind: string;
  /** Name of the plot: shown in the tool bar and read out for the drawing. */
  readonly title: string;
  /** What the drawing shows, in a sentence, for a reader who cannot see it. */
  readonly summary: string;
  /** Lines under the drawing. */
  readonly captions: readonly string[];
  /** Controls of this kind of plot, between the zoom buttons and the table button. */
  readonly controls?: ReactNode;
  readonly legend?: ReactNode;
  /** True while the view is the fitted one. */
  readonly fitted: boolean;
  onZoom(factor: number): void;
  onFit(): void;
  readonly tableOpen: boolean;
  onToggleTable(): void;
  /** The table of the data; asked for only while it is open. */
  table(id: string): ReactNode;
  /** Present: a button that exports the drawing. */
  readonly onExport?: (() => void) | undefined;
  readonly stageRef: RefObject<HTMLDivElement | null>;
  onKeyDown(event: KeyboardEvent<HTMLDivElement>): void;
  /** The drawing, and the readout over it. */
  readonly children: ReactNode;
}

export function PlotFrame(props: PlotFrameProps): ReactNode {
  const id = useId();
  const helpId = `${id}-keys`;
  const tableId = `${id}-table`;
  return (
    <figure className={`plot ${props.kind}`} aria-label={props.title}>
      <div className="plot-title">{props.title}</div>
      <div className="plot-toolbar" role="toolbar" aria-label={`${props.title}: view`}>
        <div className="plot-group">
          <button
            type="button"
            className="plot-button"
            title="Show everything (0, or a double click on the plot)"
            disabled={props.fitted}
            data-plot-action="fit"
            onClick={props.onFit}
          >
            Fit
          </button>
          <button
            type="button"
            className="plot-button"
            aria-label="Zoom in"
            title="Zoom in (plus, or the wheel)"
            data-plot-action="zoom-in"
            onClick={() => props.onZoom(ZOOM_STEP)}
          >
            +
          </button>
          <button
            type="button"
            className="plot-button"
            aria-label="Zoom out"
            title="Zoom out (minus, or the wheel)"
            data-plot-action="zoom-out"
            onClick={() => props.onZoom(1 / ZOOM_STEP)}
          >
            −
          </button>
        </div>
        {props.controls}
        <button
          type="button"
          className="plot-button"
          aria-expanded={props.tableOpen}
          aria-controls={props.tableOpen ? tableId : undefined}
          title="The data of the plot as a table"
          data-plot-action="table"
          onClick={props.onToggleTable}
        >
          Table
        </button>
        {props.onExport && (
          <button
            type="button"
            className="plot-button"
            title="The drawing as an SVG file"
            data-plot-action="export"
            onClick={props.onExport}
          >
            Export SVG
          </button>
        )}
      </div>
      <div
        className="plot-stage"
        ref={props.stageRef}
        tabIndex={0}
        role="group"
        aria-label={`${props.title}. ${props.summary}`}
        aria-describedby={helpId}
        data-testid="plot-stage"
        onKeyDown={props.onKeyDown}
      >
        {props.children}
      </div>
      <p id={helpId} className="plot-sr-only">
        {KEY_HELP}
      </p>
      {props.legend}
      <figcaption className="plot-caption">
        {props.captions.map((line, index) => (
          <p key={index}>{line}</p>
        ))}
      </figcaption>
      {props.tableOpen && props.table(tableId)}
    </figure>
  );
}
