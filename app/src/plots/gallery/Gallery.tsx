// The plot gallery: every test plot, on the page as the application would
// show it and as the exported drawing, in the light and the dark theme and
// in grey. It exists to look at the plots; nothing of the application uses
// it. The address carries the settings, so a view can be opened again:
//
//   ?theme=dark        the dark theme (root attribute `data-theme`)
//   ?grey=1            everything in grey, as a print without colour
//   ?only=offset-mho   one plot only
//   ?show=export       the exported drawings in place of the live plots
//   ?show=parts        the shared parts: axes with logarithmic scales
//   ?width=480         width of a plot in pixels
//   ?unit=relay        start in relay ohms;  ?table=1  start with the table open
import { useEffect, useState, type ReactNode } from "react";
import { PlotAxes, type AxisTick } from "../common/Axes";
import { BOTTOM_MARGIN, leftMargin, plotRect, rightMargin, textWidth } from "../common/layout";
import { logScale, type Scale } from "../common/scale";
import { usePlotStyles } from "../common/style";
import { logTicks } from "../common/ticks";
import { rxDiagramSvg } from "../rx/export";
import { rxOptions, type RxUnit } from "../rx/model";
import { RxDiagram } from "../rx/RxDiagram";
import { RX_EDGE_PLOTS, RX_TEST_PLOTS, type RxTestPlot } from "../testdata/rx";

type Show = "plots" | "export" | "parts";

interface Settings {
  readonly theme: "light" | "dark";
  readonly grey: boolean;
  readonly only: string | null;
  readonly show: Show;
  readonly width: number;
  readonly unit: RxUnit;
  readonly table: boolean;
}

function readSettings(search: string): Settings {
  const params = new URLSearchParams(search);
  const show = params.get("show");
  const width = Number(params.get("width"));
  return {
    theme: params.get("theme") === "dark" ? "dark" : "light",
    grey: params.get("grey") === "1",
    only: params.get("only"),
    show: show === "export" || show === "parts" ? show : "plots",
    width: Number.isFinite(width) && width >= 200 ? Math.min(1600, Math.round(width)) : 640,
    unit: params.get("unit") === "relay" ? "relay" : "primary",
    table: params.get("table") === "1",
  };
}

function writeSettings(settings: Settings): string {
  const params = new URLSearchParams();
  if (settings.theme === "dark") params.set("theme", "dark");
  if (settings.grey) params.set("grey", "1");
  if (settings.only !== null) params.set("only", settings.only);
  if (settings.show !== "plots") params.set("show", settings.show);
  if (settings.width !== 640) params.set("width", String(settings.width));
  if (settings.unit === "relay") params.set("unit", "relay");
  if (settings.table) params.set("table", "1");
  const text = params.toString();
  return text === "" ? window.location.pathname : `${window.location.pathname}?${text}`;
}

function svgAddress(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function PlotCard({ entry, settings }: { entry: RxTestPlot; settings: Settings }): ReactNode {
  const [selected, setSelected] = useState<string>(entry.selectedOption ?? "");
  const [exported, setExported] = useState<string | null>(null);
  const options = rxOptions(entry.plot);
  const selectedOption = selected === "" ? null : selected;
  const drawing =
    settings.show === "export"
      ? rxDiagramSvg(entry.plot, { width: settings.width, selectedOption, unit: settings.unit, title: entry.title })
      : null;
  return (
    <section className="gallery-card" data-plot={entry.name} style={{ width: settings.width + 26 }}>
      <header>
        <h3>{entry.name}</h3>
        {options.length > 0 && (
          <label>
            Selected option
            <select value={selected} onChange={(event) => setSelected(event.target.value)}>
              <option value="">none</option>
              {options.map((option) => (
                <option key={option} value={option}>
                  {option}
                </option>
              ))}
            </select>
          </label>
        )}
      </header>
      <p className="gallery-note">{entry.description}</p>
      {drawing ? (
        <img
          className="gallery-export"
          src={svgAddress(drawing.svg)}
          width={drawing.width}
          height={drawing.height}
          alt={`${entry.title}, exported drawing`}
        />
      ) : (
        <RxDiagram
          key={`${settings.unit}:${settings.table}`}
          plot={entry.plot}
          selectedOption={selectedOption}
          title={entry.title}
          initial={{ unit: settings.unit, tableOpen: settings.table }}
          onExport={setExported}
        />
      )}
      {exported !== null && (
        <>
          <p className="gallery-note">The exported drawing, shown as an image: it cannot read the styles of this page.</p>
          <img className="gallery-export" src={svgAddress(exported)} alt={`${entry.title}, exported drawing`} />
        </>
      )}
    </section>
  );
}

function axisTicks(scale: Scale, lengthPx: number): AxisTick[] {
  return logTicks(scale.domain[0], scale.domain[1], lengthPx).map((tick) => ({
    at: scale.toPixel(tick.value),
    label: tick.label,
    major: tick.major,
  }));
}

/** Frame and grid of a plot with two logarithmic axes, as a time-current plot has them. No data. */
function LogAxes({ current, time, width, height }: { current: [number, number]; time: [number, number]; width: number; height: number }) {
  usePlotStyles();
  const longest = textWidth("0.000001");
  const rect = plotRect(width, height, { top: 10, right: rightMargin(longest), bottom: BOTTOM_MARGIN, left: leftMargin(longest) });
  const x = logScale(current, [0, rect.width]);
  const y = logScale(time, [rect.height, 0]);
  return (
    <figure className="plot">
      <svg className="plot-svg" width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label="Logarithmic axes">
        <PlotAxes
          rect={rect}
          xTicks={axisTicks(x, rect.width)}
          yTicks={axisTicks(y, rect.height)}
          xTitle="Current (A)"
          yTitle="Time (s)"
        />
      </svg>
    </figure>
  );
}

function Parts({ settings }: { settings: Settings }): ReactNode {
  const cases: { name: string; note: string; current: [number, number]; time: [number, number]; height: number }[] = [
    { name: "five-decades", note: "Decades with minor lines at 2 to 9.", current: [100, 100000], time: [0.01, 1000], height: 440 },
    { name: "one-decade", note: "One decade fills the axis: the minor lines carry numbers too.", current: [1000, 10000], time: [1, 10], height: 440 },
    { name: "narrow", note: "Thirty decades on a small axis: no minor lines, every n-th decade labelled.", current: [1e-12, 1e18], time: [1e-9, 1e9], height: 260 },
    { name: "deep-zoom", note: "Between two minor lines: round linear ticks, so that the axis is never without numbers.", current: [810, 880], time: [2.1, 2.6], height: 260 },
  ];
  return (
    <div className="gallery-grid">
      {cases.map((entry) => (
        <section key={entry.name} className="gallery-card" data-plot={`log-${entry.name}`} style={{ width: settings.width + 26 }}>
          <header>
            <h3>log-{entry.name}</h3>
          </header>
          <p className="gallery-note">{entry.note}</p>
          <LogAxes current={entry.current} time={entry.time} width={settings.width} height={entry.height} />
        </section>
      ))}
    </div>
  );
}

export function Gallery(): ReactNode {
  const [settings, setSettings] = useState<Settings>(() => readSettings(window.location.search));

  useEffect(() => {
    if (settings.theme === "dark") document.documentElement.dataset.theme = "dark";
    else delete document.documentElement.dataset.theme;
    window.history.replaceState(null, "", writeSettings(settings));
  }, [settings]);

  const change = (part: Partial<Settings>) => setSettings((previous) => ({ ...previous, ...part }));
  const shown = (list: readonly RxTestPlot[]) => list.filter((entry) => settings.only === null || entry.name === settings.only);
  const plots = shown(RX_TEST_PLOTS);
  const edges = shown(RX_EDGE_PLOTS);

  return (
    <div className={settings.grey ? "gallery gallery-grey" : "gallery"}>
      <div className="gallery-bar">
        <h1>Plot gallery</h1>
        <label>
          Show
          <select value={settings.show} onChange={(event) => change({ show: readSettings(`?show=${event.target.value}`).show })}>
            <option value="plots">the plots</option>
            <option value="export">the exported drawings</option>
            <option value="parts">the shared parts</option>
          </select>
        </label>
        <label>
          Theme
          <select value={settings.theme} onChange={(event) => change({ theme: event.target.value === "dark" ? "dark" : "light" })}>
            <option value="light">light</option>
            <option value="dark">dark</option>
          </select>
        </label>
        <label>
          <input type="checkbox" checked={settings.grey} onChange={(event) => change({ grey: event.target.checked })} />
          Grey
        </label>
        <label>
          Width
          <select value={settings.width} onChange={(event) => change({ width: readSettings(`?width=${event.target.value}`).width })}>
            {[320, 480, 640, 800, 1100].map((width) => (
              <option key={width} value={width}>
                {width}
              </option>
            ))}
            {![320, 480, 640, 800, 1100].includes(settings.width) && <option value={settings.width}>{settings.width}</option>}
          </select>
        </label>
      </div>
      {settings.show === "parts" ? (
        <Parts settings={settings} />
      ) : (
        <>
          {plots.length > 0 && (
            <>
              <h2>R-X diagrams</h2>
              <div className="gallery-grid">
                {plots.map((entry) => (
                  <PlotCard key={entry.name} entry={entry} settings={settings} />
                ))}
              </div>
            </>
          )}
          {edges.length > 0 && (
            <>
              <h2>R-X diagrams of data that no element should give</h2>
              <div className="gallery-grid">
                {edges.map((entry) => (
                  <PlotCard key={entry.name} entry={entry} settings={settings} />
                ))}
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}
