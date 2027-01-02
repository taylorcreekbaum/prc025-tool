// One-line diagram symbols as inline SVG.
//
// Every symbol is drawn in the coordinates of its unrotated catalogue box
// (origin top-left, y down, 10 px grid) so the ports of catalog.ts line up
// with the leads drawn here. `ComponentSymbol` turns the drawing in 90 degree
// steps; text and marks that must stay readable are wrapped in `Upright`.
//
// Line weights: power leads are 2 px on whole coordinates (crisp at 100 %),
// outlines 1.5 px, instrument secondaries 1 px in the signal colour.
import { memo, type ReactElement, type ReactNode } from "react";
import type { Component } from "../engine/bindings";
import {
  BUS_DEFAULT_LENGTH,
  BUS_THICKNESS,
  catalogEntry,
  deviceNumbers,
  portsOf,
  RELAY_NUMBERS_IN_SYMBOL,
  type ComponentOf,
  type ComponentType,
  type PortDef,
} from "../model/catalog";
import type { Rotation } from "../model/geometry";

export interface SymbolProps<T extends ComponentType = ComponentType> {
  component: ComponentOf<T>;
  rotation: Rotation;
  /** Bus length (buses only). */
  length: number;
}

type SymbolRenderer<T extends ComponentType> = (props: SymbolProps<T>) => ReactElement;

/** Height of the bar drawn on the centre line of the bus box. */
export const BUS_BAR_HEIGHT = 6;

// --- helpers ----------------------------------------------------------------

/** Keeps its content upright whatever the symbol rotation, turning about (x, y). */
function Upright({ x, y, rotation, children }: { x: number; y: number; rotation: Rotation; children: ReactNode }) {
  return <g transform={rotation === 0 ? undefined : `rotate(${-rotation} ${x} ${y})`}>{children}</g>;
}

function Lead({ x1, y1, x2, y2 }: { x1: number; y1: number; x2: number; y2: number }) {
  return <line className="sym-lead" x1={x1} y1={y1} x2={x2} y2={y2} />;
}

function SignalLead({ x1, y1, x2, y2 }: { x1: number; y1: number; x2: number; y2: number }) {
  return <line className="sym-signal" x1={x1} y1={y1} x2={x2} y2={y2} />;
}

function Text({ x, y, size, children }: { x: number; y: number; size: number; children: ReactNode }) {
  return (
    <text className="sym-text" x={x} y={y} fontSize={size} textAnchor="middle" dominantBaseline="central">
      {children}
    </text>
  );
}

/** One period of a sine, `width` wide, centred on (cx, cy). */
function sinePath(cx: number, cy: number, width: number, amplitude: number): string {
  const half = width / 2;
  const quarter = width / 4;
  return `M${cx - half} ${cy} q${quarter} ${-2 * amplitude} ${half} 0 t${half} 0`;
}

/** Earth symbol hanging from (x, y). */
function Ground({ x, y }: { x: number; y: number }) {
  return (
    <path
      className="sym-line"
      d={`M${x - 8} ${y} h16 M${x - 5} ${y + 3.5} h10 M${x - 2} ${y + 7} h4`}
      shapeRendering="crispEdges"
    />
  );
}

// --- symbols ----------------------------------------------------------------

const SYMBOLS: { [T in ComponentType]: SymbolRenderer<T> } = {
  // Utility source: hatched square with the terminal below.
  grid: () => (
    <>
      <rect className="sym-line" x={6} y={2} width={28} height={28} />
      <path className="sym-hair" d="M6 2 L34 30 M34 2 L6 30 M20 2 L34 16 L20 30 L6 16 Z" />
      <Lead x1={20} y1={30} x2={20} y2={40} />
    </>
  ),

  // The lead below the circle is the neutral end of the winding (port `n`).
  syncGenerator: ({ rotation }) => (
    <>
      <Lead x1={20} y1={0} x2={20} y2={6} />
      <Lead x1={20} y1={38} x2={20} y2={40} />
      <circle className="sym-line" cx={20} cy={22} r={16} />
      <Upright x={20} y={22} rotation={rotation}>
        <Text x={20} y={17.5} size={13}>
          G
        </Text>
        <path className="sym-line" d={sinePath(20, 29.5, 14, 2.6)} />
      </Upright>
    </>
  ),

  asyncResource: ({ component, rotation }) => {
    const technology = component.technology;
    if (technology === "solarPv" || technology === "batteryStorage") {
      // Inverter: DC below the diagonal, AC above it (towards the terminal).
      return (
        <>
          <Lead x1={20} y1={0} x2={20} y2={8} />
          <Lead x1={20} y1={36} x2={20} y2={40} />
          <Upright x={20} y={22} rotation={rotation}>
            <rect className="sym-line" x={6} y={8} width={28} height={28} />
            <path className="sym-hair" d="M6 36 L34 8" />
            <path className="sym-line" d={sinePath(14.5, 16.5, 10, 2.2)} />
            <path className="sym-line" d="M20.5 26.5 h9 M20.5 30.5 h9" shapeRendering="crispEdges" />
          </Upright>
        </>
      );
    }
    if (technology === "other") {
      return (
        <>
          <Lead x1={20} y1={0} x2={20} y2={8} />
          <Lead x1={20} y1={36} x2={20} y2={40} />
          <circle className="sym-line" cx={20} cy={22} r={14} />
          <Upright x={20} y={22} rotation={rotation}>
            <path className="sym-line" d={sinePath(20, 22, 16, 3)} />
          </Upright>
        </>
      );
    }
    // Wind: three-blade rotor.
    return (
      <>
        <Lead x1={20} y1={0} x2={20} y2={8} />
        <Lead x1={20} y1={36} x2={20} y2={40} />
        <circle className="sym-line" cx={20} cy={22} r={14} />
        <Upright x={20} y={22} rotation={rotation}>
          <path className="sym-line" d="M20 22 L20 12 M20 22 L28.7 27 M20 22 L11.3 27" />
          <circle className="sym-fill" cx={20} cy={22} r={2} />
        </Upright>
      </>
    );
  },

  bus: ({ length }) => (
    <rect
      className="sym-fill"
      x={0}
      y={(BUS_THICKNESS - BUS_BAR_HEIGHT) / 2}
      width={length}
      height={BUS_BAR_HEIGHT}
      shapeRendering="crispEdges"
    />
  ),

  // Series impedance box.
  line: () => (
    <>
      <Lead x1={10} y1={0} x2={10} y2={18} />
      <rect className="sym-line" x={4} y={18} width={12} height={24} />
      <Lead x1={10} y1={42} x2={10} y2={60} />
    </>
  ),

  transformer2W: () => (
    <>
      <Lead x1={20} y1={0} x2={20} y2={8} />
      <circle className="sym-line" cx={20} cy={21} r={13} />
      <circle className="sym-line" cx={20} cy={39} r={13} />
      <Lead x1={20} y1={52} x2={20} y2={60} />
    </>
  ),

  transformer3W: () => (
    <>
      <Lead x1={30} y1={0} x2={30} y2={11} />
      <circle className="sym-line" cx={30} cy={23} r={12} />
      <circle className="sym-line" cx={20} cy={38} r={12} />
      <circle className="sym-line" cx={40} cy={38} r={12} />
      <Lead x1={20} y1={50} x2={20} y2={60} />
      <Lead x1={40} y1={50} x2={40} y2={60} />
    </>
  ),

  // Filled square: closed. Hollow square with a gap in the lead: normally open.
  breaker: ({ component, rotation }) => {
    // The "TU" mark goes on the side away from the name tag (right of the
    // symbol when it stands, above it when it lies; see `labelSide`): to the
    // left of a standing breaker and below a lying one, whichever way it is turned.
    const tripUnitX = rotation === 90 || rotation === 180 ? 27 : -7;
    return (
      <>
        <Lead x1={10} y1={0} x2={10} y2={13} />
        <rect
          className={component.normallyOpen ? "sym-line" : "sym-line sym-solid"}
          x={3}
          y={13}
          width={14}
          height={14}
        />
        <Lead x1={10} y1={component.normallyOpen ? 33 : 27} x2={10} y2={40} />
        {component.tripUnit && (
          <Upright x={tripUnitX} y={20} rotation={rotation}>
            <Text x={tripUnitX} y={20} size={8}>
              TU
            </Text>
          </Upright>
        )}
      </>
    );
  },

  load: () => (
    <>
      <Lead x1={10} y1={0} x2={10} y2={27} />
      <path className="sym-fill" d="M4 26 L16 26 L10 38 Z" />
    </>
  ),

  reactiveDevice: ({ component, rotation }) => {
    switch (component.kind) {
      case "capacitorBank":
        return (
          <>
            <Lead x1={20} y1={0} x2={20} y2={15} />
            <path className="sym-lead" d="M10 15 h20 M10 21 h20" />
            <Lead x1={20} y1={21} x2={20} y2={30} />
            <Ground x={20} y={30} />
          </>
        );
      case "svc":
      case "statcom":
        return (
          <>
            {/* The box is as good as square, so the upright text has room in it however the symbol is turned. */}
            <Lead x1={20} y1={0} x2={20} y2={8} />
            <rect className="sym-line" x={3} y={8} width={34} height={31} />
            <Upright x={20} y={23.5} rotation={rotation}>
              {component.kind === "svc" ? (
                <Text x={20} y={23.5} size={11}>
                  SVC
                </Text>
              ) : (
                <>
                  <Text x={20} y={18.5} size={9}>
                    STAT
                  </Text>
                  <Text x={20} y={28.5} size={9}>
                    COM
                  </Text>
                </>
              )}
            </Upright>
          </>
        );
      case "synchronousCondenser":
        return (
          <>
            <Lead x1={20} y1={0} x2={20} y2={8} />
            <circle className="sym-line" cx={20} cy={22} r={14} />
            <Upright x={20} y={22} rotation={rotation}>
              <Text x={20} y={22} size={11}>
                SC
              </Text>
            </Upright>
          </>
        );
      case "other":
        // Shunt reactor: coil to earth.
        return (
          <>
            <Lead x1={20} y1={0} x2={20} y2={8} />
            <path className="sym-line" d="M20 8 a3.5 3.5 0 0 1 0 7 a3.5 3.5 0 0 1 0 7 a3.5 3.5 0 0 1 0 7" />
            <Lead x1={20} y1={29} x2={20} y2={32} />
            <Ground x={20} y={32} />
          </>
        );
    }
  },

  // Ring on the conductor with the secondary tail to the signal port.
  ct: () => (
    <>
      <Lead x1={20} y1={0} x2={20} y2={40} />
      <circle className="sym-line" cx={20} cy={20} r={7} />
      <SignalLead x1={13} y1={20} x2={0} y2={20} />
    </>
  ),

  vt: () => (
    <>
      <Lead x1={10} y1={0} x2={10} y2={8} />
      <circle className="sym-line" cx={10} cy={15} r={6.5} />
      <circle className="sym-line" cx={10} cy={25} r={6.5} />
      <SignalLead x1={10} y1={32} x2={10} y2={40} />
    </>
  ),

  // One lead per input, from its place on the box to the circle.
  relay: ({ component, rotation }) => {
    const numbers = deviceNumbers(component.elements);
    return (
      <>
        {portsOf(component).map((port) => (
          <RelayLead key={port.id} port={port} />
        ))}
        <circle className="sym-line sym-paper" cx={20} cy={20} r={RELAY_RADIUS} />
        <Upright x={20} y={20} rotation={rotation}>
          <RelayText numbers={numbers} />
        </Upright>
      </>
    );
  },
};

const RELAY_RADIUS = 16;

/** The lead of a relay input: straight in from its place on the box to the circle. */
function RelayLead({ port }: { port: PortDef }) {
  const across = port.side === "left" || port.side === "right";
  // How far from the middle of the box the circle is met, at the height (or width) of the port.
  const reach = Math.sqrt(Math.max(RELAY_RADIUS ** 2 - ((across ? port.y : port.x) - 20) ** 2, 0));
  const inner = 20 + (port.side === "right" || port.side === "bottom" ? reach : -reach);
  return across ? (
    <SignalLead x1={inner} y1={port.y} x2={port.x} y2={port.y} />
  ) : (
    <SignalLead x1={port.x} y1={inner} x2={port.x} y2={port.y} />
  );
}

/** Text size in the relay circle: a label of more than three characters (51V-R) is written smaller. */
const relayTextSize = (label: string, usual: number) => (label.length > 3 ? usual - 2.5 : usual);

/** In the relay circle when it holds more functions than fit: "multifunction device" (IEEE C37.2). */
export const MULTIFUNCTION_NUMBER = "11";

/**
 * Device function numbers inside the relay circle, at a size that reads at
 * 100 %: one number, or two, one above the other; a relay with more is marked
 * as a multifunction device and its numbers are listed beside the symbol.
 */
function RelayText({ numbers }: { numbers: readonly string[] }) {
  if (numbers.length === 0) {
    return (
      <Text x={20} y={20} size={13}>
        R
      </Text>
    );
  }
  if (numbers.length === 1) {
    return (
      <Text x={20} y={20} size={relayTextSize(numbers[0] as string, 12)}>
        {numbers[0]}
      </Text>
    );
  }
  if (numbers.length <= RELAY_NUMBERS_IN_SYMBOL) {
    return (
      <>
        <Text x={20} y={14.5} size={relayTextSize(numbers[0] as string, 10)}>
          {numbers[0]}
        </Text>
        <Text x={20} y={25.5} size={relayTextSize(numbers[1] as string, 10)}>
          {numbers[1]}
        </Text>
      </>
    );
  }
  return (
    <Text x={20} y={20} size={12}>
      {MULTIFUNCTION_NUMBER}
    </Text>
  );
}

// --- wrapper ----------------------------------------------------------------

function rotationTransform(rotation: Rotation, base: { w: number; h: number }): string | undefined {
  switch (rotation) {
    case 0:
      return undefined;
    case 90:
      return `translate(${base.h} 0) rotate(90)`;
    case 180:
      return `translate(${base.w} ${base.h}) rotate(180)`;
    case 270:
      return `translate(0 ${base.w}) rotate(270)`;
  }
}

export interface ComponentSymbolProps {
  component: Component;
  rotation?: Rotation;
  /** Bus length (buses only). */
  length?: number;
  className?: string;
  /**
   * Draw at this size instead of 1:1 (palette icons): the symbol is scaled to
   * fit, keeping its proportions.
   */
  fit?: { width: number; height: number };
}

/** The symbol of a component, turned to `rotation`. */
export const ComponentSymbol = memo(function ComponentSymbol({
  component,
  rotation = 0,
  length = BUS_DEFAULT_LENGTH,
  className,
  fit,
}: ComponentSymbolProps) {
  const base = component.type === "bus" ? { w: length, h: BUS_THICKNESS } : catalogEntry(component.type).size;
  const turned = rotation === 90 || rotation === 270;
  const width = turned ? base.h : base.w;
  const height = turned ? base.w : base.h;
  const render = SYMBOLS[component.type] as SymbolRenderer<ComponentType>;
  return (
    <svg
      className={className ? `sym ${className}` : "sym"}
      width={fit ? fit.width : width}
      height={fit ? fit.height : height}
      viewBox={`0 0 ${width} ${height}`}
      aria-hidden="true"
      focusable="false"
    >
      <g transform={rotationTransform(rotation, base)}>{render({ component, rotation, length })}</g>
    </svg>
  );
});
