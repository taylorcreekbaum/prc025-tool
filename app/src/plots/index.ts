// The plots of an evaluation. A plot draws the plot data of the evaluation
// (architecture 17.5) and nothing else; see rx/model.ts.
//
//   <RxDiagram plot={element.rxPlot} selectedOption={option} />
//
// The export of a drawing as a standalone SVG document (`rxDiagramSvg` of
// rx/export.tsx) brings the renderer for static markup with it; import it
// from its own module where it is needed, so that it is loaded only then.
export { RxDiagram, type RxDiagramProps, type RxInitialState } from "./rx/RxDiagram";
export type { RxLabels, RxLayer, RxPointRef, RxUnit } from "./rx/model";
export type { View } from "./common/view";
