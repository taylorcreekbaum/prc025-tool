// The diagram as the page gets it: rendered to markup from its properties
// and its starting state. (The tests run without a browser; what the pointer
// and the keys do to the state is tested in state.test.ts and was looked at
// in a browser through the gallery.)
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { RxPlot } from "../../engine/bindings";
import { KEY_HELP } from "../common/keys";
import { classesOf, elementsNamed, elementsOf, innerMarkup, translationOf, verticesOf, type MarkupElement } from "../testing/svg";
import { RX_ALL_PLOTS, RX_TEST_PLOTS, rxTestPlot } from "../testdata/rx";
import { RX_DEFAULT_HEIGHT, RX_DEFAULT_WIDTH, RxDiagram, type RxDiagramProps } from "./RxDiagram";
import { rxLayersPresent, rxLegendEntries } from "./legend";
import { RX_LAYERS, RX_LAYER_LABEL, rxLayout, type RxLayer } from "./model";

const page = (props: RxDiagramProps) => renderToStaticMarkup(<RxDiagram {...props} />);
const dataOf = (markup: string) => innerMarkup(markup, "svg", 'class="plot-data"');
const byAttribute = (markup: string, name: string) => elementsOf(markup).filter((element) => element.attributes[name] !== undefined);
const button = (markup: string, attribute: string, value: string) =>
  elementsNamed(markup, "button").find((element) => element.attributes[attribute] === value);
const cellsOf = (markup: string, table: string): string[][] => {
  const body = innerMarkup(innerMarkup(markup, "table", `data-table="${table}"`), "tbody", "");
  return body
    .split("</tr>")
    .map((row) => elementsNamed(row, "td").map((cell) => cell.text))
    .filter((row) => row.length > 0);
};

describe("the diagram on the page", () => {
  const plot = rxTestPlot("offset-mho").plot;

  it("is drawn for every test plot, with a name, a description and the keys in words", () => {
    for (const entry of RX_ALL_PLOTS) {
      const markup = page({ plot: entry.plot, title: entry.title, selectedOption: entry.selectedOption ?? null });
      const drawing = elementsNamed(markup, "svg").find((element) => classesOf(element).includes("plot-svg"));
      expect(drawing?.attributes.role).toBe("img");
      expect(drawing?.attributes["aria-label"]?.startsWith(`${entry.title}. `)).toBe(true);
      expect(drawing?.attributes).toMatchObject({ width: String(RX_DEFAULT_WIDTH), height: String(RX_DEFAULT_HEIGHT) });
      expect(markup).toContain(KEY_HELP);
      expect(markup).not.toMatch(/NaN|Infinity|undefined|\[object/);
      expect(elementsOf(markup).filter((element) => element.attributes["data-testid"] === "plot-pointer")).toHaveLength(1);
    }
  });

  it("has a title of its own when it is given none", () => {
    expect(page({ plot })).toContain('<div class="plot-title">R-X diagram</div>');
  });

  it("is the same markup for the same data and state, every time", () => {
    for (const entry of RX_ALL_PLOTS) {
      const props: RxDiagramProps = { plot: entry.plot, title: entry.title, selectedOption: entry.selectedOption ?? null, initial: { tableOpen: true } };
      // The ids React makes for the table and the description are the same in two renders of the same tree.
      const copy: RxPlot = structuredClone(entry.plot);
      expect(copy).not.toBe(entry.plot);
      expect(page(props)).toBe(page({ ...props, plot: copy }));
    }
  });

  it("takes the size it is given and keeps the scales equal", () => {
    const markup = page({ plot, width: 900, height: 300 });
    const drawing = elementsNamed(markup, "svg").find((element) => classesOf(element).includes("plot-svg"));
    expect(drawing?.attributes).toMatchObject({ width: "900", height: "300", viewBox: "0 0 900 300" });
    const layout = rxLayout(plot, { width: 900, height: 300, view: null, unit: "primary" });
    const characteristic = byAttribute(dataOf(markup), "data-role").find((element) => element.attributes["data-role"] === "characteristic");
    const vertices = verticesOf(characteristic?.attributes.d ?? "");
    const rs = vertices.map((vertex) => layout.x.toValue(vertex.x));
    const xs = vertices.map((vertex) => layout.y.toValue(vertex.y));
    // The circle of the data is as wide as it is high.
    expect(Math.max(...rs) - Math.min(...rs)).toBeCloseTo(Math.max(...xs) - Math.min(...xs), 3);
    const pixelsWide = Math.max(...vertices.map((vertex) => vertex.x)) - Math.min(...vertices.map((vertex) => vertex.x));
    const pixelsHigh = Math.max(...vertices.map((vertex) => vertex.y)) - Math.min(...vertices.map((vertex) => vertex.y));
    expect(pixelsWide).toBeCloseTo(pixelsHigh, 1);
  });
});

describe("the unit of the ohms", () => {
  const plot = rxTestPlot("relay-ohms-far-from-one").plot;

  it("is primary ohms to begin with, and relay ohms by the switch", () => {
    const primary = page({ plot });
    expect(button(primary, "data-plot-unit", "primary")?.attributes["aria-checked"]).toBe("true");
    expect(button(primary, "data-plot-unit", "relay")?.attributes["aria-checked"]).toBe("false");
    expect(button(primary, "data-plot-unit", "relay")?.attributes.disabled).toBeUndefined();
    expect(primary).toContain("R (ohm pri)");
    expect(primary).toContain("R and X in primary ohms. Exported power is at +R.");
    const relay = page({ plot, initial: { unit: "relay" } });
    expect(button(relay, "data-plot-unit", "relay")?.attributes["aria-checked"]).toBe("true");
    expect(relay).toContain("R (ohm sec)");
    expect(relay).toContain("X (ohm sec)");
    expect(relay).toContain("R and X in relay ohms. Exported power is at +R.");
  });

  it("changes the numbers of the axes by the factor of the data", () => {
    const labels = (markup: string) =>
      elementsOf(markup)
        .filter((element) => classesOf(element).includes("plot-tick-label") && element.attributes["text-anchor"] === "middle")
        .map((element) => Number(element.text));
    const primary = labels(page({ plot }));
    const relay = labels(page({ plot, initial: { unit: "relay" } }));
    expect(Math.max(...primary)).toBeGreaterThanOrEqual(3000);
    expect(Math.max(...relay)).toBeLessThanOrEqual(3000 * 0.002 * 1.5);
    expect(Math.max(...relay)).toBeGreaterThanOrEqual(3000 * 0.002 * 0.5);
  });

  it("cannot be switched where the data give no factor, and the button says why", () => {
    const markup = page({ plot: rxTestPlot("polygon").plot, initial: { unit: "relay" } });
    const relay = button(markup, "data-plot-unit", "relay");
    expect(relay?.attributes.disabled).toBe("");
    expect(relay?.attributes.title).toBe("The plot data give no factor to relay ohms");
    expect(relay?.attributes["aria-checked"]).toBe("false");
    expect(markup).toContain("R (ohm pri)");
  });
});

describe("the legend of the diagram", () => {
  it("lists the layers the data hold, each with a mark of its own, and explains the ring and the arrow head", () => {
    for (const entry of RX_TEST_PLOTS) {
      const markup = page({ plot: entry.plot });
      const listed = byAttribute(markup, "data-legend").map((element) => element.attributes["data-legend"]);
      const present = rxLayersPresent(entry.plot);
      expect(listed, entry.name).toEqual([...present, "governing", "continues"]);
      for (const layer of present) expect(markup).toContain(`<span>${RX_LAYER_LABEL[layer]}</span>`);
    }
  });

  it("does not list what the data do not hold", () => {
    const polygon = rxLayersPresent(rxTestPlot("polygon").plot);
    expect(polygon).not.toContain("mtaLine");
    expect(polygon).not.toContain("blinder");
    expect(rxLegendEntries(rxTestPlot("empty").plot, new Set())).toEqual([]);
    expect(rxLegendEntries(rxTestPlot("on-one-line").plot, new Set()).map((entry) => entry.key)).toEqual(["mtaLine"]);
    expect(page({ plot: rxTestPlot("empty").plot })).not.toContain("plot-legend");
  });

  it("draws every mark of the legend with the class of the marks it stands for", () => {
    const plot = rxTestPlot("mho-with-load-encroachment").plot;
    const markup = page({ plot });
    const legend = innerMarkup(markup, "ul", 'class="plot-legend"');
    for (const name of ["plot-rx-characteristic", "plot-rx-region", "plot-rx-mta", "plot-rx-encroachment", "plot-rx-limit", "plot-rx-ray", "plot-rx-operating"]) {
      expect(legend, name).toContain(name);
      expect(dataOf(markup), name).toContain(name);
    }
  });

  it("switches a layer off: its button is released and its marks are gone, the others stay", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const shown = page({ plot });
    for (const layer of rxLayersPresent(plot)) {
      const markup = page({ plot, initial: { hidden: [layer] } });
      expect(button(markup, "data-legend", layer)?.attributes["aria-pressed"], layer).toBe("false");
      for (const other of rxLayersPresent(plot)) {
        if (other !== layer) expect(button(markup, "data-legend", other)?.attributes["aria-pressed"]).toBe("true");
      }
      const roles = (text: string) => byAttribute(dataOf(text), "data-role").map((element) => element.attributes["data-role"]);
      const marks = (text: string) => byAttribute(dataOf(text), "data-load-point");
      if (layer === "pointQuiet" || layer === "pointOperating") {
        expect(marks(markup).filter((mark) => mark.attributes["data-operates"] === String(layer === "pointOperating"))).toHaveLength(0);
        expect(roles(markup)).toEqual(roles(shown));
      } else {
        expect(roles(markup)).not.toContain(layer);
        expect(roles(markup)).toEqual(roles(shown).filter((role) => role !== layer));
        expect(marks(markup)).toHaveLength(marks(shown).length);
      }
    }
  });

  it("keeps the table complete whatever is switched off", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const all: RxLayer[] = [...RX_LAYERS];
    const markup = page({ plot, initial: { hidden: all, tableOpen: true } });
    expect(byAttribute(dataOf(markup), "data-role")).toHaveLength(0);
    expect(cellsOf(markup, "load-points")).toHaveLength(plot.loadPoints.length);
    expect(cellsOf(markup, "lines")).toHaveLength(plot.shapes.reduce((sum, shape) => sum + shape.points.length, 0));
  });
});

describe("the selected option", () => {
  const plot = rxTestPlot("six-options").plot;
  const emphasis = (element: MarkupElement) => (classesOf(element).includes("is-selected") ? "selected" : classesOf(element).includes("is-dimmed") ? "dimmed" : "normal");

  it("is emphasised and the other options are dimmed; the characteristic is neither", () => {
    const data = dataOf(page({ plot, selectedOption: "7b" }));
    for (const path of byAttribute(data, "data-role")) {
      const option = path.attributes["data-option"];
      if (option === undefined) expect(emphasis(path), path.attributes["data-shape"]).toBe("normal");
      else expect(emphasis(path), path.attributes["data-shape"]).toBe(option === "7b" ? "selected" : "dimmed");
    }
    for (const mark of byAttribute(data, "data-load-point")) {
      expect(emphasis(mark)).toBe(mark.attributes["data-option"] === "7b" ? "selected" : "dimmed");
    }
    for (const label of byAttribute(data, "data-label")) expect(emphasis(label)).toBe(label.text === "7b" ? "selected" : "dimmed");
    const options = new Set(byAttribute(data, "data-option").map((element) => element.attributes["data-option"]));
    expect(options).toEqual(new Set(["1a", "1b", "1c", "7a", "7b", "7a+10"]));
  });

  it("dims nothing when there is none, or when the data do not name it", () => {
    for (const selectedOption of [null, undefined, "5b"]) {
      const data = dataOf(page({ plot, selectedOption }));
      expect(elementsOf(data).every((element) => emphasis(element) === "normal")).toBe(true);
    }
  });

  it("changes only the emphasis: every mark stays where it is", () => {
    const places = (markup: string) => [
      ...byAttribute(dataOf(markup), "data-role").map((element) => element.attributes.d),
      ...byAttribute(dataOf(markup), "data-load-point").map((element) => element.attributes.transform),
    ];
    expect(places(page({ plot, selectedOption: "1c" }))).toEqual(places(page({ plot })));
  });
});

describe("the readout of the diagram", () => {
  const plot = rxTestPlot("offset-mho").plot;

  it("is shown for the point it starts on, with a ring at that point", () => {
    const markup = page({ plot, initial: { active: { kind: "load", index: 0 } } });
    const readout = innerMarkup(markup, "div", 'class="plot-readout"');
    expect(readout).toContain("Load point");
    expect(readout).toContain("The element operates at this point");
    expect(elementsNamed(readout, "dd").map((value) => value.text)).toEqual(["0.1452 ohm pri", "0.2388 ohm pri", "0.2795 ohm pri", "58.70 deg"]);
    const ring = elementsOf(markup).find((element) => classesOf(element).includes("plot-highlight"));
    const mark = byAttribute(dataOf(markup), "data-load-point").find((element) => element.attributes["data-load-point"] === "0");
    expect(translationOf(ring?.attributes.transform)).toEqual(translationOf(mark?.attributes.transform));
  });

  it("is in relay ohms when the diagram is", () => {
    const markup = page({ plot, initial: { active: { kind: "load", index: 0 }, unit: "relay" } });
    const readout = innerMarkup(markup, "div", 'class="plot-readout"');
    expect(elementsNamed(readout, "dd").map((value) => value.text)).toEqual(["3.630 ohm sec", "5.971 ohm sec", "6.988 ohm sec", "58.70 deg"]);
  });

  it("is not shown for a point whose layer is switched off, that is out of view, or that the data do not hold", () => {
    const hiddenLayer = page({ plot, initial: { active: { kind: "load", index: 0 }, hidden: ["pointOperating"] } });
    const outOfView = page({ plot, initial: { active: { kind: "load", index: 0 }, view: { x: { min: 5, max: 6 }, y: { min: 5, max: 6 } } } });
    const unknown = page({ plot, initial: { active: { kind: "load", index: 77 } } });
    for (const markup of [hiddenLayer, outOfView, unknown, page({ plot })]) {
      expect(markup).not.toContain("plot-readout");
      expect(markup).not.toContain("plot-highlight");
    }
  });

  it("uses the names the screen gives", () => {
    const markup = page({
      plot,
      labels: { option: (id) => `Option ${id} (230 kV)`, configuration: () => "Unit 1 & Unit 2" },
      initial: { active: { kind: "load", index: 2 }, tableOpen: true },
    });
    expect(markup).toContain("Option 1c (230 kV)");
    expect(markup).toContain("Unit 1 &amp; Unit 2");
    expect(cellsOf(markup, "load-points")[2]?.slice(0, 2)).toEqual(["Option 1c (230 kV)", "Unit 1 & Unit 2"]);
  });
});

describe("the view of the diagram", () => {
  const plot = rxTestPlot("forty-configurations").plot;

  it("starts fitted: the Fit button has nothing to do", () => {
    expect(button(page({ plot }), "data-plot-action", "fit")?.attributes.disabled).toBe("");
  });

  it("says how many load points lie outside it", () => {
    expect(page({ plot })).toContain("<p>39 of 240 load points lie outside the view.</p>");
    const closer = page({ plot, initial: { view: { x: { min: 0.1, max: 0.2 }, y: { min: 0.2, max: 0.27 } } } });
    const line = /<p>(\d+) of 240 load points lie outside the view\.<\/p>/.exec(closer);
    expect(Number(line?.[1])).toBeGreaterThan(39);
    expect(button(closer, "data-plot-action", "fit")?.attributes.disabled).toBeUndefined();
    expect(page({ plot: rxTestPlot("offset-mho").plot })).not.toContain("outside the view");
  });

  it("says when points of the data cannot be drawn", () => {
    expect(page({ plot: rxTestPlot("extreme").plot })).toContain("<p>2 points of the data are not numbers and are not drawn; the table lists them.</p>");
  });

  it("says that there is nothing to draw when the data are empty", () => {
    const markup = page({ plot: rxTestPlot("empty").plot, initial: { tableOpen: true } });
    expect(dataOf(markup)).toContain(">No plot data<");
    expect(markup).toContain("The plot data hold no load points.");
    expect(markup).toContain("The plot data hold no shapes.");
  });
});

describe("the table against the drawing", () => {
  it("holds, for every load point, the values of the place where its mark is drawn", () => {
    for (const entry of RX_TEST_PLOTS) {
      for (const unit of ["primary", "relay"] as const) {
        const markup = page({ plot: entry.plot, initial: { tableOpen: true, unit } });
        const layout = rxLayout(entry.plot, { width: RX_DEFAULT_WIDTH, height: RX_DEFAULT_HEIGHT, view: null, unit });
        const rows = cellsOf(markup, "load-points");
        expect(rows, entry.name).toHaveLength(entry.plot.loadPoints.length);
        const marks = byAttribute(dataOf(markup), "data-load-point");
        expect(marks, entry.name).toHaveLength(entry.plot.loadPoints.length);
        // A hundredth of a pixel in ohms shown, and half a unit of the last decimal of the table.
        const pixel = (0.0051 / Math.abs(layout.x.toPixel(1) - layout.x.toPixel(0))) * layout.factor;
        const decimals = (text: string) => (text.split(".")[1] ?? "").length;
        for (const mark of marks) {
          const index = Number(mark.attributes["data-load-point"]);
          const row = rows[index];
          if (!row) throw new Error("a mark without its row");
          const at = translationOf(mark.attributes.transform);
          const r = layout.x.toValue(at.x) * layout.factor;
          const x = layout.y.toValue(at.y) * layout.factor;
          expect(Math.abs(Number(row[4]) - r), `${entry.name} R of row ${index}`).toBeLessThanOrEqual(pixel + 0.5 * 10 ** -decimals(row[4] ?? "") + 1e-12);
          expect(Math.abs(Number(row[5]) - x), `${entry.name} X of row ${index}`).toBeLessThanOrEqual(pixel + 0.5 * 10 ** -decimals(row[5] ?? "") + 1e-12);
          expect(row[3]).toBe(mark.attributes["data-operates"] === "true" ? "yes" : "no");
          expect(row[2]).toBe(mark.attributes["data-governing"] === "true" ? "yes" : "no");
        }
      }
    }
  });

  it("holds, for every line, as many rows as the line has points, with the values of its drawn vertices", () => {
    for (const entry of RX_TEST_PLOTS) {
      const markup = page({ plot: entry.plot, initial: { tableOpen: true } });
      const layout = rxLayout(entry.plot, { width: RX_DEFAULT_WIDTH, height: RX_DEFAULT_HEIGHT, view: null, unit: "primary" });
      const rows = cellsOf(markup, "lines");
      const pixel = 0.0051 / Math.abs(layout.x.toPixel(1) - layout.x.toPixel(0));
      for (const path of byAttribute(dataOf(markup), "data-role")) {
        const id = path.attributes["data-shape"] ?? "";
        const own = rows.filter((row) => row[1] === id);
        const shape = entry.plot.shapes[Number(path.attributes["data-index"])];
        expect(own, `${entry.name} ${id}`).toHaveLength(shape?.points.length ?? -1);
        const vertices = verticesOf(path.attributes.d ?? "");
        vertices.forEach((vertex, index) => {
          const row = own[index];
          if (!row) throw new Error("a vertex without its row");
          expect(row[4]).toBe(`${index + 1} of ${own.length}`);
          const places = (text: string) => 0.5 * 10 ** -(text.split(".")[1] ?? "").length;
          expect(Math.abs(Number(row[5]) - layout.x.toValue(vertex.x)), `${entry.name} ${id} R ${index}`).toBeLessThanOrEqual(pixel + places(row[5] ?? "") + 1e-9);
          expect(Math.abs(Number(row[6]) - layout.y.toValue(vertex.y)), `${entry.name} ${id} X ${index}`).toBeLessThanOrEqual(pixel + places(row[6] ?? "") + 1e-9);
        });
      }
    }
  });

  it("is closed to begin with, and the button says whether it is open", () => {
    const plot = rxTestPlot("lens").plot;
    const closed = page({ plot });
    expect(closed).not.toContain("plot-table");
    expect(button(closed, "data-plot-action", "table")?.attributes["aria-expanded"]).toBe("false");
    const open = page({ plot, title: "Relay 21P, Unit 2: lens", initial: { tableOpen: true } });
    expect(button(open, "data-plot-action", "table")?.attributes["aria-expanded"]).toBe("true");
    const region = elementsOf(open).find((element) => element.attributes.role === "region");
    expect(region?.attributes["aria-label"]).toBe("Relay 21P, Unit 2: lens: data");
    expect(region?.attributes.id).toBe(button(open, "data-plot-action", "table")?.attributes["aria-controls"]);
  });
});

describe("export from the page", () => {
  it("is offered only where the screen takes the drawing", () => {
    const plot = rxTestPlot("lens").plot;
    expect(button(page({ plot }), "data-plot-action", "export")).toBeUndefined();
    expect(button(page({ plot, onExport: () => undefined }), "data-plot-action", "export")?.text).toBe("Export SVG");
  });
});
