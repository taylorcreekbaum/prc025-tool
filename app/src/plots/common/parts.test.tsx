import { createRef } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { classesOf, elementsNamed, elementsOf, translationOf } from "../testing/svg";
import { PlotAxes, labelledTicks, type AxisTick } from "./Axes";
import { PlotDataTable, type TableSection } from "./DataTable";
import { PlotFrame } from "./Frame";
import { KEY_HELP } from "./keys";
import { BOTTOM_MARGIN, MIN_PLOT_PX, leftMargin, plotRect, rightMargin, textWidth } from "./layout";
import { PlotLegend, SvgLegend, svgLegendHeight, type LegendEntry } from "./Legend";
import { wheelFactor } from "./PointerLayer";
import { PlotReadout, readoutPlacement } from "./Readout";
import { logScale } from "./scale";
import { logTicks } from "./ticks";

describe("the plot area inside a drawing", () => {
  it("is what the margins leave", () => {
    expect(plotRect(640, 440, { top: 10, right: 14, bottom: 40, left: 50 })).toEqual({ x: 50, y: 10, width: 576, height: 390 });
  });

  it("is never smaller than a few pixels, whatever the size of the drawing", () => {
    for (const [width, height] of [[0, 0], [10, 10], [-5, 300], [Number.NaN, Infinity]] as const) {
      const rect = plotRect(width, height, { top: 10, right: 14, bottom: 40, left: 50 });
      expect(rect.width).toBeGreaterThanOrEqual(MIN_PLOT_PX);
      expect(rect.height).toBeGreaterThanOrEqual(MIN_PLOT_PX);
      expect(Number.isFinite(rect.width) && Number.isFinite(rect.height)).toBe(true);
    }
  });

  it("has margins that grow with the labels they hold", () => {
    expect(leftMargin(textWidth("-1000"))).toBeGreaterThan(leftMargin(textWidth("0.1")));
    expect(rightMargin(textWidth("100000"))).toBeGreaterThan(rightMargin(textWidth("1")));
    expect(rightMargin(0)).toBe(14);
    expect(BOTTOM_MARGIN).toBeGreaterThan(30);
  });
});

describe("axes and grid", () => {
  const rect = { x: 50, y: 10, width: 400, height: 300 };
  const xTicks: AxisTick[] = [0, 100, 200, 300, 400].map((at, index) => ({ at, label: String(index), major: true }));
  const yTicks: AxisTick[] = [
    { at: 0, label: "10", major: true },
    { at: 75, label: null, major: false },
    { at: 150, label: "5", major: true },
    { at: 300, label: "0", major: true },
    { at: 340, label: "out", major: true },
  ];
  const markup = renderToStaticMarkup(
    <svg>
      <PlotAxes rect={rect} xTicks={xTicks} yTicks={yTicks} xTitle="R (ohm pri)" yTitle="X (ohm pri)" zeroX={100} zeroY={300} />
    </svg>,
  );
  const byClass = (name: string) => elementsOf(markup).filter((element) => classesOf(element).includes(name));

  it("draw a grid line at every tick inside the plot area, major and minor apart", () => {
    const major = byClass("plot-grid").find((element) => !classesOf(element).includes("plot-grid-minor"));
    const minor = byClass("plot-grid-minor")[0];
    expect(major?.attributes.d).toBe("M50 10V310M150 10V310M250 10V310M350 10V310M450 10V310M50 10H450M50 160H450M50 310H450");
    expect(minor?.attributes.d).toBe("M50 85H450");
  });

  it("draw the lines through zero and the frame", () => {
    expect(byClass("plot-zero")[0]?.attributes.d).toBe("M150 10V310M50 310H450");
    const frame = byClass("plot-frame")[0];
    expect(frame?.attributes).toMatchObject({ x: "50", y: "10", width: "400", height: "300" });
  });

  it("write the labels of the ticks, and only those of ticks inside the plot area", () => {
    const labels = byClass("plot-tick-label").map((element) => element.text);
    expect(labels).toEqual(["0", "1", "2", "3", "4", "10", "5", "0"]);
    expect(markup).not.toContain(">out<");
  });

  it("write the titles of both axes", () => {
    expect(byClass("plot-axis-title").map((element) => element.text)).toEqual(["R (ohm pri)", "X (ohm pri)"]);
  });

  it("leave a line through zero out when zero is not in view", () => {
    const other = renderToStaticMarkup(
      <svg>
        <PlotAxes rect={rect} xTicks={xTicks} yTicks={yTicks} xTitle="a" yTitle="b" zeroX={-20} zeroY={null} />
      </svg>,
    );
    expect(other).not.toContain("plot-zero");
  });

  it("draw a frame and titles for an axis without ticks", () => {
    const bare = renderToStaticMarkup(
      <svg>
        <PlotAxes rect={rect} xTicks={[]} yTicks={[]} xTitle="Current (A)" yTitle="Time (s)" />
      </svg>,
    );
    expect(bare).toContain("plot-frame");
    expect(bare).toContain("Current (A)");
    expect(bare).not.toContain("plot-grid");
  });

  it("serve a logarithmic axis: the ticks are placed by the scale of the plot", () => {
    const scale = logScale([1, 1000], [0, 300]);
    const ticks = logTicks(1, 1000, 300).map((tick) => ({ at: scale.toPixel(tick.value), label: tick.label, major: tick.major }));
    const log = renderToStaticMarkup(
      <svg>
        <PlotAxes rect={{ x: 0, y: 0, width: 300, height: 300 }} xTicks={ticks} yTicks={[]} xTitle="Current (A)" yTitle="Time (s)" />
      </svg>,
    );
    const labels = elementsOf(log).filter((element) => classesOf(element).includes("plot-tick-label"));
    expect(labels.map((element) => element.text)).toEqual(["1", "10", "100", "1000"]);
    expect(labels.map((element) => Number(element.attributes.x))).toEqual([0, 100, 200, 300]);
    expect(log).toContain("plot-grid-minor");
  });
});

describe("labels along an axis", () => {
  it("are left out where they would run into each other", () => {
    const ticks: AxisTick[] = [0, 10, 20, 30, 40, 50, 60].map((at) => ({ at, label: "1000000", major: true }));
    const kept = labelledTicks(ticks, (label) => textWidth(label));
    expect(kept.length).toBeLessThan(ticks.length);
    for (let index = 1; index < kept.length; index += 1) {
      expect((kept[index]?.at ?? 0) - (kept[index - 1]?.at ?? 0)).toBeGreaterThanOrEqual(textWidth("1000000"));
    }
    expect(kept[0]?.at).toBe(0);
  });

  it("are all kept where there is room, and ticks without a label are passed over", () => {
    const ticks: AxisTick[] = [
      { at: 0, label: "1", major: true },
      { at: 50, label: null, major: false },
      { at: 100, label: "10", major: true },
    ];
    expect(labelledTicks(ticks, (label) => textWidth(label)).map((tick) => tick.label)).toEqual(["1", "10"]);
  });
});

describe("the legend", () => {
  const entries: LegendEntry[] = [
    { key: "one", label: "Characteristic as set", swatch: <path className="plot-rx-characteristic" d="M1 7H29" />, hidden: false, toggle: true },
    { key: "two", label: "Blinder", swatch: <path className="plot-rx-blinder" d="M1 7H29" />, hidden: true, toggle: true },
    { key: "note", label: "Arrow head: the line continues", swatch: <path d="M0 0" />, hidden: false, toggle: false },
  ];

  it("has a button for every entry that can be switched; pressed means shown", () => {
    const markup = renderToStaticMarkup(<PlotLegend entries={entries} onToggle={() => undefined} />);
    const buttons = elementsNamed(markup, "button");
    expect(buttons.map((button) => [button.attributes["data-legend"], button.attributes["aria-pressed"]])).toEqual([
      ["one", "true"],
      ["two", "false"],
    ]);
    expect(buttons.map((button) => button.attributes.title)).toEqual(["Hide: Characteristic as set", "Show: Blinder"]);
    expect(buttons.every((button) => button.attributes.type === "button")).toBe(true);
  });

  it("shows the mark of every entry beside its name, and an explanation as plain text", () => {
    const markup = renderToStaticMarkup(<PlotLegend entries={entries} onToggle={() => undefined} />);
    expect(markup).toContain('class="plot-rx-characteristic"');
    expect(markup).toContain("<span>Blinder</span>");
    expect(markup).toContain('<span class="plot-legend-item" data-legend="note">');
    expect(elementsNamed(markup, "li")).toHaveLength(3);
  });

  it("is nothing at all without entries", () => {
    expect(renderToStaticMarkup(<PlotLegend entries={[]} onToggle={() => undefined} />)).toBe("");
    expect(renderToStaticMarkup(<svg><SvgLegend entries={[]} x={0} y={0} width={300} /></svg>)).toBe("<svg></svg>");
    expect(svgLegendHeight([], 300)).toBe(0);
  });

  it("is written into a drawing in columns that fit its width", () => {
    const wide = renderToStaticMarkup(<svg><SvgLegend entries={entries} x={8} y={100} width={900} /></svg>);
    const narrow = renderToStaticMarkup(<svg><SvgLegend entries={entries} x={8} y={100} width={200} /></svg>);
    const places = (markup: string) =>
      elementsNamed(markup, "g")
        .filter((group) => group.attributes.transform !== undefined)
        .map((group) => translationOf(group.attributes.transform));
    expect(new Set(places(wide).map((place) => place.y)).size).toBe(1);
    expect(places(narrow).map((place) => place.x)).toEqual([8, 8, 8]);
    expect(places(narrow).map((place) => place.y)).toEqual([100, 118, 136]);
    expect(svgLegendHeight(entries, 200)).toBe(54);
    expect(svgLegendHeight(entries, 900)).toBe(18);
    expect(elementsNamed(wide, "text").map((text) => text.text)).toEqual(entries.map((entry) => entry.label));
  });
});

describe("the table of the data", () => {
  const sections: TableSection[] = [
    {
      key: "points",
      caption: "Load points",
      columns: [{ header: "Option" }, { header: "R (ohm pri)", numeric: true }],
      rows: [["Option 1a", "0.1452"], ["Option <1b> & more", "0.1712"]],
      empty: "none",
    },
    { key: "lines", caption: "Lines", columns: [{ header: "Kind" }, { header: "Point" }], rows: [], empty: "The plot data hold no shapes." },
  ];
  const markup = renderToStaticMarkup(<PlotDataTable id="t1" label="Relay 21P: data" sections={sections} />);

  it("is a region with a name that can be scrolled with the keys", () => {
    const region = elementsNamed(markup, "div")[0];
    expect(region?.attributes).toMatchObject({ id: "t1", role: "region", "aria-label": "Relay 21P: data", tabindex: "0" });
  });

  it("has a caption and column headers for every section", () => {
    expect(elementsNamed(markup, "caption").map((caption) => caption.text)).toEqual(["Load points", "Lines"]);
    const headers = elementsNamed(markup, "th");
    expect(headers.map((header) => header.text)).toEqual(["Option", "R (ohm pri)", "Kind", "Point"]);
    expect(headers.every((header) => header.attributes.scope === "col")).toBe(true);
  });

  it("holds every text of every row, and says so when a section has none", () => {
    const cells = elementsNamed(markup, "td").map((cell) => cell.text);
    expect(cells).toEqual(["Option 1a", "0.1452", "Option <1b> & more", "0.1712", "The plot data hold no shapes."]);
    expect(elementsNamed(markup, "td")[4]?.attributes.colSpan).toBe("2");
  });
});

describe("the readout", () => {
  it("names the point and gives its values", () => {
    const markup = renderToStaticMarkup(
      <PlotReadout
        content={{ title: "Load point", notes: ["Option 1a", "Configuration 1"], rows: [{ label: "R", value: "0.1452 ohm pri" }, { label: "Angle", value: "58.70 deg" }] }}
        x={100}
        y={50}
        stageWidth={640}
        stageHeight={440}
      />,
    );
    const box = elementsNamed(markup, "div")[0];
    expect(box?.attributes).toMatchObject({ role: "status", "aria-live": "polite" });
    expect(elementsNamed(markup, "dt").map((term) => term.text)).toEqual(["R", "Angle"]);
    expect(elementsNamed(markup, "dd").map((value) => value.text)).toEqual(["0.1452 ohm pri", "58.70 deg"]);
    expect(markup).toContain("Option 1a");
  });

  it("stands beside its point on the side with more room, never over it and never outside the stage", () => {
    expect(readoutPlacement(100, 50, 640, 440)).toEqual({ left: 114, top: 64 });
    expect(readoutPlacement(600, 400, 640, 440)).toEqual({ right: 54, bottom: 54 });
    expect(readoutPlacement(600, 50, 640, 440)).toEqual({ right: 54, top: 64 });
  });
});

describe("the wheel", () => {
  it("zooms in when turned away from the user and out when turned toward them, one step a notch", () => {
    expect(wheelFactor(-100, 0)).toBeCloseTo(1.25, 12);
    expect(wheelFactor(100, 0)).toBeCloseTo(1 / 1.25, 12);
    expect(wheelFactor(-3, 1)).toBeCloseTo(1.25 ** 0.99, 12);
    expect(wheelFactor(-10, 0)).toBeCloseTo(1.25 ** 0.1, 12);
  });

  it("is held to three steps for one event, and does nothing for no movement", () => {
    expect(wheelFactor(-100000, 0)).toBeCloseTo(1.25 ** 3, 12);
    expect(wheelFactor(5, 2)).toBeCloseTo(1.25 ** -3, 12);
    expect(wheelFactor(0, 0)).toBe(1);
    expect(wheelFactor(Number.NaN, 0)).toBe(1);
  });
});

describe("the frame around a drawing", () => {
  const frame = (tableOpen: boolean, fitted: boolean, withExport: boolean) =>
    renderToStaticMarkup(
      <PlotFrame
        kind="plot-rx"
        title="Relay 21P, Unit 1"
        summary="3 lines and 1 load point."
        captions={["R and X in primary ohms.", "1 of 3 load points lies outside the view."]}
        fitted={fitted}
        onZoom={() => undefined}
        onFit={() => undefined}
        tableOpen={tableOpen}
        onToggleTable={() => undefined}
        table={(id) => <div id={id}>the table</div>}
        onExport={withExport ? () => undefined : undefined}
        stageRef={createRef<HTMLDivElement>()}
        onKeyDown={() => undefined}
        legend={<ul className="plot-legend" />}
      >
        <svg />
      </PlotFrame>,
    );

  it("is a figure with a name, a tool bar, a stage that takes the keyboard, and a caption", () => {
    const markup = frame(false, true, false);
    expect(elementsNamed(markup, "figure")[0]?.attributes).toMatchObject({ class: "plot plot-rx", "aria-label": "Relay 21P, Unit 1" });
    expect(elementsOf(markup).find((element) => element.attributes.role === "toolbar")?.attributes["aria-label"]).toBe("Relay 21P, Unit 1: view");
    const stage = elementsOf(markup).find((element) => element.attributes["data-testid"] === "plot-stage");
    expect(stage?.attributes).toMatchObject({ tabindex: "0", role: "group", "aria-label": "Relay 21P, Unit 1. 3 lines and 1 load point." });
    const help = elementsNamed(markup, "p").find((paragraph) => paragraph.attributes.id === stage?.attributes["aria-describedby"]);
    expect(help?.text).toBe(KEY_HELP);
    expect(elementsNamed(markup, "figcaption")).toHaveLength(1);
    expect(markup).toContain("<p>1 of 3 load points lies outside the view.</p>");
  });

  it("has buttons with names for fit and zoom; fit is off while the view is the fitted one", () => {
    const action = (markup: string, name: string) => elementsNamed(markup, "button").find((button) => button.attributes["data-plot-action"] === name);
    const fitted = frame(false, true, false);
    expect(action(fitted, "fit")?.attributes.disabled).toBe("");
    expect(action(fitted, "zoom-in")?.attributes["aria-label"]).toBe("Zoom in");
    expect(action(fitted, "zoom-out")?.attributes["aria-label"]).toBe("Zoom out");
    expect(action(frame(false, false, false), "fit")?.attributes.disabled).toBeUndefined();
    expect(action(fitted, "export")).toBeUndefined();
    expect(action(frame(false, true, true), "export")?.text).toBe("Export SVG");
  });

  it("shows the table only while it is open, and the button says which", () => {
    const closed = frame(false, true, false);
    const open = frame(true, true, false);
    const button = (markup: string) => elementsNamed(markup, "button").find((entry) => entry.attributes["data-plot-action"] === "table");
    expect(closed).not.toContain("the table");
    expect(button(closed)?.attributes["aria-expanded"]).toBe("false");
    expect(button(closed)?.attributes["aria-controls"]).toBeUndefined();
    expect(open).toContain("the table");
    expect(button(open)?.attributes["aria-expanded"]).toBe("true");
    const table = elementsNamed(open, "div").find((element) => element.text === "the table");
    expect(button(open)?.attributes["aria-controls"]).toBe(table?.attributes.id);
  });
});
