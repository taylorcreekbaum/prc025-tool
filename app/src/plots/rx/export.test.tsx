import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { standaloneStyleSheet } from "../common/style";
import { classNamesIn, elementsNamed, elementsOf, innerMarkup, xmlFault } from "../testing/svg";
import { RX_ALL_PLOTS, rxTestPlot } from "../testdata/rx";
import { RxDrawing } from "./RxDrawing";
import { rxDiagramSvg } from "./export";
import { RX_LAYER_LABEL, rxLayout, rxScene, type RxLayer } from "./model";

const texts = (svg: string) => elementsNamed(svg, "text").map((element) => element.text);
/** Elements of the document that wear the class; the style sheet of the document names every class, so its text is not searched. */
const wearing = (svg: string, name: string) => elementsOf(svg).filter((element) => (element.attributes.class ?? "").split(" ").includes(name));

describe("the diagram as a standalone SVG document", () => {
  it("is one well-formed document with its own styles and no reference to anything outside it, for every test plot", () => {
    for (const entry of RX_ALL_PLOTS) {
      const { svg, width, height } = rxDiagramSvg(entry.plot, { title: entry.title, selectedOption: entry.selectedOption ?? null });
      expect(svg.startsWith('<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg"'), entry.name).toBe(true);
      expect(svg.trimEnd().endsWith("</svg>")).toBe(true);
      expect(xmlFault(svg), entry.name).toBeNull();
      expect(svg).toContain("<style>");
      expect(svg).not.toContain("var(");
      expect(svg).not.toMatch(/href=|url\(|<script|<foreignObject|<image/);
      expect(svg).not.toMatch(/NaN|Infinity|undefined|\[object/);
      const root = elementsNamed(svg, "svg")[0];
      expect(root?.attributes).toMatchObject({ width: String(width), height: String(height), viewBox: `0 0 ${width} ${height}` });
      expect(width).toBe(640);
      expect(height).toBeGreaterThan(440);
    }
  });

  it("is the same text for the same data and options, every time", () => {
    for (const entry of RX_ALL_PLOTS) {
      const options = { title: entry.title, selectedOption: entry.selectedOption ?? null, unit: "relay" as const };
      expect(rxDiagramSvg(structuredClone(entry.plot), options).svg).toBe(rxDiagramSvg(entry.plot, options).svg);
    }
  });

  it("has a rule in its own style sheet for every class that paints something", () => {
    const sheet = standaloneStyleSheet();
    // Groups and hooks that carry no paint of their own.
    const structural = new Set(["plot-axes", "plot-tick-labels", "plot-data", "plot-key-list", "plot-rx-point", "is-governing", "is-selected"]);
    const used = new Set<string>();
    for (const entry of RX_ALL_PLOTS) {
      for (const name of classNamesIn(rxDiagramSvg(entry.plot, { title: entry.title, selectedOption: entry.selectedOption ?? null }).svg)) used.add(name);
    }
    expect(used.size).toBeGreaterThan(20);
    for (const name of used) {
      if (structural.has(name)) continue;
      expect(sheet.includes(`.${name}{`) || sheet.includes(`.${name} `) || sheet.includes(`.${name}.`) || sheet.includes(`.${name},`), name).toBe(true);
    }
    // The document is drawn on white in fixed colours.
    const embedded = innerMarkup(rxDiagramSvg(rxTestPlot("lens").plot).svg, "style", "");
    expect(embedded).toContain(".plot-surface{fill:#ffffff}");
    expect(embedded).toContain(".plot-rx-characteristic{fill:none;stroke:#0b62c4");
  });

  it("holds the drawing of the page: the same lines and marks at the same places", () => {
    for (const entry of RX_ALL_PLOTS) {
      const hidden: ReadonlySet<RxLayer> = new Set();
      const layout = rxLayout(entry.plot, { width: 640, height: 440, view: null, unit: "primary" });
      const scene = rxScene(entry.plot, layout, { hidden, selectedOption: entry.selectedOption ?? null });
      const onPage = renderToStaticMarkup(
        <svg>
          <RxDrawing layout={layout} scene={scene} />
        </svg>,
      );
      const { svg } = rxDiagramSvg(entry.plot, { selectedOption: entry.selectedOption ?? null });
      expect(innerMarkup(svg, "svg", 'class="plot-data"'), entry.name).toBe(innerMarkup(onPage, "svg", 'class="plot-data"'));
      expect(svg).toContain(innerMarkup(onPage, "g", 'class="plot-axes"'));
    }
  });

  it("writes the title above the drawing, with its special characters escaped, and is lower without one", () => {
    const plot = rxTestPlot("offset-mho").plot;
    const titled = rxDiagramSvg(plot, { title: "Relay 21P & <Unit 1>" });
    const bare = rxDiagramSvg(plot);
    expect(titled.svg).toContain(">Relay 21P &amp; &lt;Unit 1&gt;</text>");
    expect(texts(titled.svg)[0]).toBe("Relay 21P & <Unit 1>");
    expect(wearing(titled.svg, "plot-title-text")).toHaveLength(1);
    expect(wearing(bare.svg, "plot-title-text")).toHaveLength(0);
    expect(titled.height - bare.height).toBe(22);
    expect(rxDiagramSvg(plot, { title: "" }).svg).toBe(bare.svg);
  });

  it("carries a legend of what it shows and the captions of the page", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const { svg } = rxDiagramSvg(plot);
    const keys = elementsOf(svg).filter((element) => element.attributes.class === "plot-key-text").map((element) => element.text);
    expect(keys).toEqual([
      RX_LAYER_LABEL.characteristic,
      RX_LAYER_LABEL.operatingRegion,
      RX_LAYER_LABEL.mtaLine,
      RX_LAYER_LABEL.blinder,
      RX_LAYER_LABEL.limit,
      RX_LAYER_LABEL.loadRay,
      RX_LAYER_LABEL.pointQuiet,
      "Ring: governing configuration of the option",
      "Arrow head: the line continues",
    ]);
    const captions = elementsOf(svg).filter((element) => element.attributes.class === "plot-caption-text").map((element) => element.text);
    expect(captions).toEqual(["R and X in primary ohms. Exported power is at +R."]);
    const forty = rxDiagramSvg(rxTestPlot("forty-configurations").plot).svg;
    expect(forty).toContain(">39 of 240 load points lie outside the view.</text>");
  });

  it("leaves out the layers that are switched off, in the drawing and in the legend", () => {
    const plot = rxTestPlot("mho-with-blinders").plot;
    const { svg } = rxDiagramSvg(plot, { hidden: ["limit", "loadRay", "blinder"] });
    const roles = new Set(elementsOf(svg).map((element) => element.attributes["data-role"]).filter((role) => role !== undefined));
    expect(roles).toEqual(new Set(["characteristic", "operatingRegion", "mtaLine"]));
    expect(svg).not.toContain(RX_LAYER_LABEL.limit);
    expect(svg).not.toContain(RX_LAYER_LABEL.blinder);
    expect(svg).toContain(RX_LAYER_LABEL.characteristic);
    expect(rxDiagramSvg(plot, { hidden: ["limit"] }).height).toBeLessThanOrEqual(rxDiagramSvg(plot).height);
  });

  it("is drawn in the view, the unit, the size and with the emphasis it is asked for", () => {
    const plot = rxTestPlot("offset-mho").plot;
    const relay = rxDiagramSvg(plot, { unit: "relay", width: 800, height: 500, selectedOption: "1b" });
    expect(relay.width).toBe(800);
    expect(relay.svg).toContain("R (ohm sec)");
    expect(relay.svg).toContain(">R and X in relay ohms. Exported power is at +R.</text>");
    expect(relay.svg).toContain('class="plot-rx-limit is-selected"');
    expect(relay.svg).toContain('class="plot-rx-limit is-dimmed"');
    const closer = rxDiagramSvg(plot, { view: { x: { min: 0.1, max: 0.25 }, y: { min: 0.18, max: 0.3 } } });
    expect(closer.svg).not.toBe(rxDiagramSvg(plot).svg);
    const ticks = elementsOf(closer.svg).filter((element) => element.attributes.class === "plot-tick-label").map((element) => Number(element.text));
    expect(Math.min(...ticks)).toBeGreaterThanOrEqual(0.05);
    expect(Math.max(...ticks)).toBeLessThanOrEqual(0.35);
  });

  it("is never smaller than a drawing can be, and does not fail for a size that is none", () => {
    const plot = rxTestPlot("lens").plot;
    const tiny = rxDiagramSvg(plot, { width: 1, height: 1 });
    expect(tiny.width).toBe(160);
    expect(xmlFault(tiny.svg)).toBeNull();
    expect(tiny.height).toBeGreaterThan(120);
  });

  it("says that there is nothing to draw for empty data, and has no legend then", () => {
    const { svg } = rxDiagramSvg(rxTestPlot("empty").plot, { title: "Empty plot data" });
    expect(svg).toContain(">No plot data</text>");
    expect(wearing(svg, "plot-key-text")).toHaveLength(0);
    expect(xmlFault(svg)).toBeNull();
  });
});
