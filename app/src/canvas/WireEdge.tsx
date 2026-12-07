// A wire. Its route comes from the project through `edgeRoute`, the same
// routing the store uses for hit tests and the export uses for drawing, so
// what is drawn is what is hit. The route object is the same for as long as
// neither the two components the wire joins nor anything near it changes, so
// a wire is redrawn only when its route can have changed.
//
// The grips that move a wire end to another terminal are drawn above the
// components, in canvas/Overlay.tsx.
import type { EdgeProps } from "@xyflow/react";
import { memo } from "react";
import { pathData } from "../model/geometry";
import { edgeRoute } from "../model/routing";
import { useEditor } from "../store/editor";
import { useUi } from "../store/ui";
import type { WireFlowEdge } from "./derive";

function WireEdgeInner({ id, data, selected }: EdgeProps<WireFlowEdge>) {
  const edge = data?.edge;
  const route = useEditor((state) => (edge ? edgeRoute(state.project.nodes, edge) : null));
  const reconnecting = useUi((state) => state.reconnecting === id);

  if (!edge || !route) return null;
  const d = pathData(route.points);

  return (
    <g
      className={`wire wire-${edge.kind}${selected ? " is-selected" : ""}${reconnecting ? " is-reconnecting" : ""}`}
      data-testid={`wire-${id}`}
      data-kind={edge.kind}
      data-from={`${edge.from.node}:${edge.from.port}`}
      data-to={`${edge.to.node}:${edge.to.port}`}
      data-selected={selected ? "true" : "false"}
    >
      <path className="wire-path" d={d} />
      <path className="wire-hit react-flow__edge-interaction" d={d} />
    </g>
  );
}

export const WireEdge = memo(WireEdgeInner);
