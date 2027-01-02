// The R-X diagram of a distance element on the page: the drawing with its
// tool bar, legend, readout and table. It is given the plot data of the
// evaluation (`ElementResult.rxPlot`) and draws them; see model.ts for what
// that means. The option selected on the screen around it is a property:
// its limit, its load ray and its load points are emphasised and those of
// the other options are dimmed.
//
// The state kept here is the view (zoom and pan), the layers the legend has
// switched off, the unit of the ohms, whether the table is open and the
// point the readout is on. All of it starts at the fitted view with
// everything shown.
import { useCallback, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { RxPlot } from "../../engine/bindings";
import { PlotDataTable } from "../common/DataTable";
import { PlotFrame } from "../common/Frame";
import { keyAction } from "../common/keys";
import { PlotLegend } from "../common/Legend";
import { px, type ScreenPoint } from "../common/path";
import { PlotReadout } from "../common/Readout";
import { PointerLayer } from "../common/PointerLayer";
import { usePlotStyles } from "../common/style";
import { useElementWidth } from "../common/useElementWidth";
import type { View } from "../common/view";
import { rxLegendEntries } from "./legend";
import {
  RX_LAYERS,
  place,
  pointOf,
  relayFactor,
  rxHitTargets,
  rxLayout,
  rxReadout,
  rxScene,
  rxStops,
  rxSummary,
  rxTable,
  sameRef,
  translateTo,
  type RxLabels,
  type RxLayer,
  type RxPointRef,
  type RxUnit,
} from "./model";
import { RxDrawing } from "./RxDrawing";
import { draggedView, hoveredRef, movedView, steppedTo, toggledLayer, zoomedView } from "./state";

/** Size of the drawing until the page has said how wide the plot is, and its height unless one is given. */
export const RX_DEFAULT_WIDTH = 640;
export const RX_DEFAULT_HEIGHT = 440;

/** State a diagram starts in, for a screen that wants something other than the fitted view with everything shown. */
export interface RxInitialState {
  readonly view?: View | null;
  readonly hidden?: readonly RxLayer[];
  readonly unit?: RxUnit;
  readonly tableOpen?: boolean;
  readonly active?: RxPointRef | null;
}

export interface RxDiagramProps {
  /** The plot data of the element, as the evaluation gives them. */
  readonly plot: RxPlot;
  /** The option to emphasise (`OptionResult.option`); `null` or absent: none. */
  readonly selectedOption?: string | null;
  /** Name of the plot, shown above it and read out for it. */
  readonly title?: string;
  /** Width of the drawing in pixels. Absent: the width of the place the plot is put in. */
  readonly width?: number;
  /** Height of the drawing in pixels. */
  readonly height?: number;
  /** Names for the option and configuration ids of the data. */
  readonly labels?: RxLabels;
  /** Present: the tool bar has a button that hands the drawing over as a standalone SVG document. */
  onExport?(svg: string): void;
  readonly initial?: RxInitialState;
}

const LAYER_SET: ReadonlySet<string> = new Set<string>(RX_LAYERS);

function isLayer(key: string): key is RxLayer {
  return LAYER_SET.has(key);
}

const UNIT_CAPTION: Record<RxUnit, string> = {
  primary: "R and X in primary ohms. Power flowing toward the Transmission system is at +R.",
  relay: "R and X in relay ohms. Power flowing toward the Transmission system is at +R.",
};

export function RxDiagram(props: RxDiagramProps): ReactNode {
  const { plot, labels, onExport } = props;
  const title = props.title ?? "R-X diagram";
  const selectedOption = props.selectedOption ?? null;
  usePlotStyles();

  const [view, setView] = useState<View | null>(props.initial?.view ?? null);
  const [hidden, setHidden] = useState<ReadonlySet<RxLayer>>(() => new Set(props.initial?.hidden ?? []));
  const [unit, setUnit] = useState<RxUnit>(props.initial?.unit ?? "primary");
  const [tableOpen, setTableOpen] = useState(props.initial?.tableOpen ?? false);
  const [active, setActive] = useState<RxPointRef | null>(props.initial?.active ?? null);

  const stage = useRef<HTMLDivElement>(null);
  const measured = useElementWidth(stage);
  const width = props.width ?? measured ?? RX_DEFAULT_WIDTH;
  const height = props.height ?? RX_DEFAULT_HEIGHT;

  const layout = useMemo(() => rxLayout(plot, { width, height, view, unit }), [plot, width, height, view, unit]);
  const scene = useMemo(() => rxScene(plot, layout, { hidden, selectedOption }), [plot, layout, hidden, selectedOption]);
  const targets = useMemo(() => rxHitTargets(plot, layout, hidden), [plot, layout, hidden]);
  const legend = useMemo(() => rxLegendEntries(plot, hidden), [plot, hidden]);
  const hasRelayOhms = relayFactor(plot) !== null;

  const onHover = useCallback((at: ScreenPoint | null) => setActive((previous) => hoveredRef(targets, at, previous)), [targets]);
  const onZoomAt = useCallback((factor: number, at: ScreenPoint) => setView(zoomedView(layout, factor, at)), [layout]);
  const onPan = useCallback((dx: number, dy: number) => setView(draggedView(layout, dx, dy)), [layout]);
  const onFit = useCallback(() => setView(null), []);
  const onZoom = useCallback((factor: number) => setView(zoomedView(layout, factor, null)), [layout]);
  const onToggle = useCallback((key: string) => {
    if (isLayer(key)) setHidden((previous) => toggledLayer(previous, key));
  }, []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    // Keys pressed in a control inside the stage belong to that control.
    if (event.target !== event.currentTarget) return;
    const action = keyAction(event);
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    switch (action.type) {
      case "zoom":
        setView(zoomedView(layout, action.factor, null));
        break;
      case "pan":
        setView(movedView(layout, action.x, action.y));
        break;
      case "fit":
        setView(null);
        break;
      case "step": {
        const next = steppedTo(plot, layout, view, rxStops(plot, hidden), active, action.by, action.unit);
        setActive(next.active);
        setView(next.view);
        break;
      }
      case "dismiss":
        setActive(null);
        break;
    }
  };

  // The readout: only for a point that is drawn, which is a point the data
  // still hold, of a layer that is shown, inside the view.
  const shown = active !== null && targets.some((target) => sameRef(target.ref, active));
  const activePoint = active && shown ? pointOf(plot, active) : null;
  const readout = active && activePoint ? rxReadout(plot, active, layout, labels) : null;
  const activeAt = activePoint ? place(layout, activePoint) : null;

  const captions = [UNIT_CAPTION[layout.unit]];
  if (scene.pointsOutside > 0) {
    captions.push(
      scene.pointsOutside === 1
        ? `1 of ${scene.pointsShown} load points lies outside the view.`
        : `${scene.pointsOutside} of ${scene.pointsShown} load points lie outside the view.`,
    );
  }

  // The export is loaded when it is asked for: it brings the renderer for
  // static markup with it, which a plot on the page does not need.
  const exportNow = onExport
    ? () => {
        void import("./export").then((module) =>
          onExport(module.rxDiagramSvg(plot, { width, height, view, unit: layout.unit, hidden, selectedOption, title, labels }).svg),
        );
      }
    : undefined;

  return (
    <PlotFrame
      kind="plot-rx"
      title={title}
      summary={rxSummary(plot)}
      captions={captions}
      fitted={layout.fitted}
      onZoom={onZoom}
      onFit={onFit}
      tableOpen={tableOpen}
      onToggleTable={() => setTableOpen((open) => !open)}
      table={(id) => <PlotDataTable id={id} label={`${title}: data`} sections={rxTable(plot, layout, labels)} />}
      onExport={exportNow}
      stageRef={stage}
      onKeyDown={onKeyDown}
      legend={<PlotLegend entries={legend} onToggle={onToggle} />}
      controls={
        <div className="plot-group" role="radiogroup" aria-label="Ohms shown">
          <button
            type="button"
            role="radio"
            className="plot-button"
            aria-checked={layout.unit === "primary"}
            data-plot-unit="primary"
            onClick={() => setUnit("primary")}
          >
            Primary ohms
          </button>
          <button
            type="button"
            role="radio"
            className="plot-button"
            aria-checked={layout.unit === "relay"}
            disabled={!hasRelayOhms}
            title={hasRelayOhms ? "Ohms at the relay, by the installed ratios" : "The plot data give no factor to relay ohms"}
            data-plot-unit="relay"
            onClick={() => setUnit("relay")}
          >
            Relay ohms
          </button>
        </div>
      }
    >
      <svg
        className="plot-svg"
        width={px(layout.width)}
        height={px(layout.height)}
        viewBox={`0 0 ${px(layout.width)} ${px(layout.height)}`}
        role="img"
        aria-label={`${title}. ${rxSummary(plot)}`}
      >
        <RxDrawing layout={layout} scene={scene} />
        {activeAt && (
          <svg
            x={px(layout.rect.x)}
            y={px(layout.rect.y)}
            width={px(layout.rect.width)}
            height={px(layout.rect.height)}
            overflow="hidden"
            aria-hidden="true"
          >
            <circle className="plot-highlight" r={9} transform={translateTo(activeAt)} />
          </svg>
        )}
        <PointerLayer rect={layout.rect} onHover={onHover} onZoom={onZoomAt} onPan={onPan} onFit={onFit} />
      </svg>
      {readout && activeAt && (
        <PlotReadout
          content={readout}
          x={layout.rect.x + activeAt.x}
          y={layout.rect.y + activeAt.y}
          stageWidth={layout.width}
          stageHeight={layout.height}
        />
      )}
    </PlotFrame>
  );
}
