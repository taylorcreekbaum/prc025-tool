// The one-line diagram as a standalone SVG document, for the report and for
// export. It is drawn from the project alone, with the same symbols and the
// same wire routes as the canvas, in black on white, and carries its own
// styles: nothing of the application has to be loaded to show it.
import { renderToStaticMarkup } from "react-dom/server";
import type { Node, Project } from "../engine/bindings";
import { summaryLines } from "../model/catalog";
import { busLength, labelSide, nodeSize, normalizeRotation, pathData } from "../model/geometry";
import { edgeRoute, labelRect, symbolRect, type Rect } from "../model/routing";
import { ComponentSymbol } from "./symbols";

/** White space around the drawing, diagram units. */
export const EXPORT_MARGIN = 20;

const INK = "#111111";
const SIGNAL = "#555555";

// The symbol classes of styles/app.css, with fixed colours.
const STYLE = `
.sym{color:${INK};overflow:visible}
.sym *{fill:none;stroke:currentColor;stroke-width:1.5;stroke-linecap:square}
.sym-lead{stroke-width:2}
.sym-line{stroke-width:1.5}
.sym-hair{stroke-width:1}
.sym-signal{stroke:${SIGNAL};stroke-width:1}
.sym .sym-fill{fill:currentColor;stroke:none}
.sym .sym-solid{fill:currentColor}
.sym .sym-paper{fill:#ffffff}
.sym .sym-text{fill:currentColor;stroke:none;font-weight:600;font-family:Helvetica,Arial,sans-serif}
.wire{fill:none;stroke:${INK};stroke-width:2;stroke-linejoin:miter}
.wire-signal{stroke:${SIGNAL};stroke-width:1;stroke-dasharray:5 3}
.tag{font-family:Helvetica,Arial,sans-serif;font-size:11px;fill:${INK}}
.tag-name{font-weight:600}
.tag-summary{fill:#444444}
`.trim();

const LINE_HEIGHT = 13;

function union(a: Rect | null, b: Rect): Rect {
  if (!a) return { ...b };
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y };
}

/** Name and summary lines beside a symbol, placed like the name tag on the canvas. */
function Tag({ node }: { node: Node }) {
  const rect = labelRect(node);
  if (!rect) return null;
  const lines = [node.name, ...summaryLines(node.component)].filter((line) => line !== "");
  const side = labelSide(node);
  const anchor = side === "right" ? "start" : side === "left" ? "end" : "middle";
  const x = side === "right" ? rect.x : side === "left" ? rect.x + rect.w : rect.x + rect.w / 2;
  return (
    <text className="tag" textAnchor={anchor}>
      {lines.map((line, index) => (
        <tspan
          key={index}
          className={index === 0 && node.name !== "" ? "tag-name" : "tag-summary"}
          x={x}
          y={rect.y + index * LINE_HEIGHT + 10}
        >
          {line}
        </tspan>
      ))}
    </text>
  );
}

export interface DiagramSvg {
  /** The SVG document text. */
  svg: string;
  /** Size of the drawing in diagram units (CSS pixels at 100 %). */
  width: number;
  height: number;
}

/**
 * Draw the whole diagram. An empty project gives a small empty drawing.
 * Name tags longer than the canvas shows are written out in full.
 */
export function diagramSvg(project: Project): DiagramSvg {
  let bounds: Rect | null = null;
  for (const node of project.nodes) {
    const size = nodeSize(node);
    bounds = union(bounds, { x: node.x, y: node.y, w: size.w, h: size.h });
    bounds = union(bounds, symbolRect(node));
    const tag = labelRect(node);
    if (tag) bounds = union(bounds, tag);
  }
  const routes = project.edges.map((edge) => ({ edge, route: edgeRoute(project.nodes, edge) }));
  for (const { route } of routes) {
    for (const point of route?.points ?? []) bounds = union(bounds, { x: point.x, y: point.y, w: 0, h: 0 });
  }
  const box = bounds ?? { x: 0, y: 0, w: 0, h: 0 };
  const x = Math.floor(box.x - EXPORT_MARGIN);
  const y = Math.floor(box.y - EXPORT_MARGIN);
  const width = Math.ceil(box.w + 2 * EXPORT_MARGIN);
  const height = Math.ceil(box.h + 2 * EXPORT_MARGIN);

  const markup = renderToStaticMarkup(
    <svg xmlns="http://www.w3.org/2000/svg" width={width} height={height} viewBox={`${x} ${y} ${width} ${height}`}>
      <style>{STYLE}</style>
      <rect x={x} y={y} width={width} height={height} fill="#ffffff" />
      <g>
        {routes.map(({ edge, route }) =>
          route ? (
            <path
              key={edge.id}
              className={edge.kind === "signal" ? "wire wire-signal" : "wire"}
              d={pathData(route.points)}
            />
          ) : null,
        )}
      </g>
      <g>
        {project.nodes.map((node) => (
          <g key={node.id} transform={`translate(${node.x} ${node.y})`}>
            <ComponentSymbol
              component={node.component}
              rotation={normalizeRotation(node.rotation)}
              length={node.component.type === "bus" ? busLength(node) : undefined}
            />
          </g>
        ))}
      </g>
      <g>
        {project.nodes.map((node) => (
          <Tag key={node.id} node={node} />
        ))}
      </g>
    </svg>,
  );
  return { svg: `<?xml version="1.0" encoding="UTF-8"?>\n${markup}\n`, width, height };
}
