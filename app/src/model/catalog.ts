// Component catalogue: one table drives the palette, symbols, ports, naming
// and diagram labels. Adding a component kind means adding one entry here
// and one symbol in canvas/symbols.tsx (both are typed as records over every
// `Component` type, so the compiler points at what is missing).
import type {
  AsyncTechnology,
  Component,
  ElementFunction,
  ProtectionElement,
  ReactiveKind,
  TransformerRole,
} from "../engine/bindings";
import { formatNumber as n, isSet, joinParts, lines } from "./format";

export type ComponentType = Component["type"];
export type ComponentOf<T extends ComponentType> = Extract<Component, { type: T }>;

export type Side = "top" | "right" | "bottom" | "left";
export type PortKind = "power" | "signal";

/** A connection point, in the unrotated symbol (origin top-left, y down). */
export interface PortDef {
  /** Port id exactly as documented on the `Component` enum in model.rs. */
  id: string;
  kind: PortKind;
  x: number;
  y: number;
  /** Side of the symbol the port leaves from. */
  side: Side;
  /** Accessible name, e.g. "High-voltage terminal". */
  label: string;
}

export type PaletteGroupId = "sources" | "network" | "loads" | "instruments" | "protection";

export interface CatalogEntry<T extends ComponentType = ComponentType> {
  type: T;
  /** Name of the kind, sentence case. */
  label: string;
  /** One line shown as the palette tooltip. */
  description: string;
  group: PaletteGroupId;
  /** Auto-naming prefix: `G` gives G1, G2 ...; `52-` gives 52-1, 52-2 ... */
  prefix: string;
  /** Symbol size at rotation 0, multiples of the 10 px grid. */
  size: { w: number; h: number };
  /** Ports at rotation 0. Empty for the bus, whose whole bar is one zone. */
  ports: readonly PortDef[];
  /** Bus only: the whole bar accepts connections (ports p0, p1, ...). */
  busZone?: boolean;
  /**
   * Two-terminal series devices: the power ports in line (first at the top
   * at rotation 0). These can be dropped onto a wire to be inserted in it.
   */
  series?: readonly [string, string];
  /** Up to two short label lines shown beside the symbol; unset values are left out. */
  summary(component: ComponentOf<T>): string[];
}

/** Port id used by every React Flow handle of a bus (the stored ports are p0, p1, ...). */
export const BUS_ZONE = "bus";
/** Default and minimum bus length, diagram units. */
export const BUS_DEFAULT_LENGTH = 200;
export const BUS_MIN_LENGTH = 40;
/** Height of the bus connection zone; the bar is drawn on its centre line. */
export const BUS_THICKNESS = 20;

const power = (id: string, x: number, y: number, side: Side, label: string): PortDef => ({
  id,
  kind: "power",
  x,
  y,
  side,
  label,
});
const signal = (id: string, x: number, y: number, side: Side, label: string): PortDef => ({
  id,
  kind: "signal",
  x,
  y,
  side,
  label,
});

export const ASYNC_TECHNOLOGY_LABELS: Record<AsyncTechnology, string> = {
  windType1: "Wind type 1",
  windType2: "Wind type 2",
  windType3: "Wind type 3",
  windType4: "Wind type 4",
  solarPv: "Solar PV",
  batteryStorage: "Battery storage",
  other: "Asynchronous",
};

export const REACTIVE_KIND_LABELS: Record<ReactiveKind, string> = {
  capacitorBank: "Capacitor bank",
  svc: "SVC",
  statcom: "STATCOM",
  synchronousCondenser: "Synchronous condenser",
  other: "Reactive device",
};

export const TRANSFORMER_ROLE_LABELS: Record<TransformerRole, string> = {
  gsu: "GSU",
  uat: "UAT",
  collector: "Collector",
  other: "Other",
};

const kv = (value: number | null) => (isSet(value) ? `${n(value)} kV` : null);
const mva = (value: number | null) => (isSet(value) ? `${n(value)} MVA` : null);

function kvPair(...values: Array<number | null>): string | null {
  const present = values.filter(isSet);
  return present.length > 0 ? `${present.map((value) => n(value)).join("/")} kV` : null;
}

/**
 * ANSI device function number of a protective element, as shown in the relay
 * circle: 21, 50, 51, 51V, 67 (trip unit stages: L, S, I).
 */
export function deviceNumber(fn: ElementFunction): string {
  switch (fn.type) {
    case "distance":
      return "21";
    case "voltageRestrained":
    case "voltageControlled":
      return "51V";
    case "overcurrent":
      switch (fn.kind) {
        case "instantaneous50":
          return "50";
        case "time51":
          return "51";
        case "directionalInstantaneous67":
        case "directionalTime67":
          return "67";
        case "tripUnitLongTime":
          return "L";
        case "tripUnitShortTime":
          return "S";
        case "tripUnitInstantaneous":
          return "I";
      }
  }
}

/**
 * How many device numbers the relay circle shows (see canvas/symbols.tsx).
 * Two, one above the other, is what still reads at 100 %; a third would have
 * to be written too small.
 */
export const RELAY_NUMBERS_IN_SYMBOL = 2;

/**
 * Longest "manufacturer model" text that is written in that order. A longer
 * one is written model first: the name tag cuts a line that is too wide at
 * its end, and the model says more about a relay than the maker's full name.
 */
export const RELAY_MAKER_MAX_LENGTH = 28;

/** Manufacturer and model of a relay as one line of its name tag. */
export function relayMakerLine(manufacturer: string, model: string): string | null {
  const maker = manufacturer.trim();
  const type = model.trim();
  const usual = joinParts(maker || null, type || null);
  if (usual === null || maker === "" || type === "" || usual.length <= RELAY_MAKER_MAX_LENGTH) return usual;
  return joinParts(type, maker);
}

/** Distinct device numbers of the enabled elements, numbers first, ascending. */
export function deviceNumbers(elements: readonly ProtectionElement[]): string[] {
  const seen = new Set<string>();
  for (const element of elements) if (element.enabled) seen.add(deviceNumber(element.function));
  return [...seen].sort((a, b) => {
    const na = Number.parseInt(a, 10);
    const nb = Number.parseInt(b, 10);
    if (Number.isNaN(na) !== Number.isNaN(nb)) return Number.isNaN(na) ? 1 : -1;
    if (!Number.isNaN(na) && na !== nb) return na - nb;
    return a.localeCompare(b);
  });
}

type Catalog = { readonly [T in ComponentType]: CatalogEntry<T> };

export const CATALOG: Catalog = {
  grid: {
    type: "grid",
    label: "Grid",
    description: "Transmission system connection (the boundary of the plant)",
    group: "sources",
    prefix: "GRID",
    size: { w: 40, h: 40 },
    ports: [power("t", 20, 40, "bottom", "Terminal")],
    summary: (c) => lines(2, kv(c.nominalKv)),
  },
  syncGenerator: {
    type: "syncGenerator",
    label: "Synchronous generator",
    description: "Synchronous generating unit",
    group: "sources",
    prefix: "G",
    size: { w: 40, h: 40 },
    ports: [power("t", 20, 0, "top", "Terminal")],
    summary: (c) =>
      lines(
        2,
        joinParts(mva(c.nameplateMva), kv(c.ratedKv)),
        joinParts(
          isSet(c.electedMw ?? c.grossMwReported) ? `${n((c.electedMw ?? c.grossMwReported) as number)} MW` : null,
          isSet(c.ratedPf) ? `pf ${n(c.ratedPf)}` : null,
        ),
      ),
  },
  asyncResource: {
    type: "asyncResource",
    label: "Asynchronous resource",
    description: "Inverter-based or asynchronous generating resource (wind, solar, storage)",
    group: "sources",
    prefix: "IBR",
    size: { w: 40, h: 40 },
    ports: [power("t", 20, 0, "top", "Terminal")],
    summary: (c) =>
      lines(
        2,
        joinParts(
          isSet(c.unitMva) ? `${c.unitCount > 1 ? `${c.unitCount} x ` : ""}${n(c.unitMva)} MVA` : null,
          kv(c.ratedKv),
        ),
        ASYNC_TECHNOLOGY_LABELS[c.technology],
      ),
  },
  bus: {
    type: "bus",
    label: "Bus",
    description: "Busbar: one electrical node; connect anywhere along the bar",
    group: "network",
    prefix: "BUS",
    size: { w: BUS_DEFAULT_LENGTH, h: BUS_THICKNESS },
    ports: [],
    busZone: true,
    summary: (c) => lines(2, kv(c.nominalKv)),
  },
  line: {
    type: "line",
    label: "Line",
    description: "Line or cable connecting the plant to the Transmission system",
    group: "network",
    prefix: "L",
    size: { w: 20, h: 60 },
    ports: [power("a", 10, 0, "top", "Terminal A"), power("b", 10, 60, "bottom", "Terminal B")],
    series: ["a", "b"],
    summary: (c) => lines(2, joinParts(kv(c.nominalKv), c.length.trim() || null)),
  },
  transformer2W: {
    type: "transformer2W",
    label: "Two-winding transformer",
    description: "Two-winding transformer (GSU, unit auxiliary, collector or other)",
    group: "network",
    prefix: "T",
    size: { w: 40, h: 60 },
    ports: [
      power("hv", 20, 0, "top", "High-voltage terminal"),
      power("lv", 20, 60, "bottom", "Low-voltage terminal"),
    ],
    series: ["hv", "lv"],
    summary: (c) =>
      lines(
        2,
        joinParts(mva(c.maxMva ?? c.baseMva), kvPair(c.hvKv, c.lvKv)),
        joinParts(TRANSFORMER_ROLE_LABELS[c.role], isSet(c.zPercent) ? `Z ${n(c.zPercent)} %` : null),
      ),
  },
  transformer3W: {
    type: "transformer3W",
    label: "Three-winding transformer",
    description: "Three-winding transformer",
    group: "network",
    prefix: "T",
    size: { w: 60, h: 60 },
    ports: [
      power("w1", 30, 0, "top", "Winding 1 terminal (highest voltage)"),
      power("w2", 20, 60, "bottom", "Winding 2 terminal"),
      power("w3", 40, 60, "bottom", "Winding 3 terminal"),
    ],
    summary: (c) =>
      lines(2, joinParts(mva(c.maxMva), kvPair(c.w1Kv, c.w2Kv, c.w3Kv)), TRANSFORMER_ROLE_LABELS[c.role]),
  },
  breaker: {
    type: "breaker",
    label: "Breaker",
    description: "Circuit breaker or switch, optionally with a low-voltage trip unit",
    group: "network",
    prefix: "52-",
    size: { w: 20, h: 40 },
    ports: [power("a", 10, 0, "top", "Terminal A"), power("b", 10, 40, "bottom", "Terminal B")],
    series: ["a", "b"],
    summary: (c) =>
      lines(
        2,
        c.normallyOpen ? "N.O." : null,
        c.tripUnit
          ? joinParts("Trip unit", isSet(c.tripUnit.sensorA) ? `${n(c.tripUnit.sensorA)} A` : null)
          : null,
      ),
  },
  load: {
    type: "load",
    label: "Load",
    description: "Plant or auxiliary load",
    group: "loads",
    prefix: "LD",
    size: { w: 20, h: 40 },
    ports: [power("t", 10, 0, "top", "Terminal")],
    summary: (c) => lines(2, mva(c.mva)),
  },
  reactiveDevice: {
    type: "reactiveDevice",
    label: "Reactive device",
    description: "Capacitor bank, SVC, STATCOM or synchronous condenser",
    group: "loads",
    prefix: "C",
    size: { w: 40, h: 40 },
    ports: [power("t", 20, 0, "top", "Terminal")],
    summary: (c) =>
      lines(
        2,
        isSet(c.ratedMvar) ? `${n(c.ratedMvar)} Mvar` : null,
        c.kind === "capacitorBank" ? null : REACTIVE_KIND_LABELS[c.kind],
      ),
  },
  ct: {
    type: "ct",
    label: "Current transformer",
    description: "Current transformer in series with the circuit; wire its secondary to a relay",
    group: "instruments",
    prefix: "CT",
    size: { w: 40, h: 40 },
    ports: [
      power("a", 20, 0, "top", "Terminal A"),
      power("b", 20, 40, "bottom", "Terminal B"),
      signal("s", 0, 20, "left", "Secondary (to relay current input)"),
    ],
    series: ["a", "b"],
    summary: (c) =>
      lines(
        2,
        isSet(c.primaryA) ? `${n(c.primaryA)}/${isSet(c.secondaryA) ? n(c.secondaryA) : "?"} A` : null,
        c.connection === "delta" ? "Delta" : null,
      ),
  },
  vt: {
    type: "vt",
    label: "Voltage transformer",
    description: "Voltage transformer; wire its secondary to a relay",
    group: "instruments",
    prefix: "VT",
    size: { w: 20, h: 40 },
    ports: [
      power("p", 10, 0, "top", "Primary terminal"),
      signal("s", 10, 40, "bottom", "Secondary (to relay voltage input)"),
    ],
    summary: (c) =>
      lines(
        2,
        isSet(c.ratioPrimary) ? `${n(c.ratioPrimary)}:${isSet(c.ratioSecondary) ? n(c.ratioSecondary) : "?"}` : null,
        c.connection === "openDelta" ? "Open delta" : null,
      ),
  },
  relay: {
    type: "relay",
    label: "Relay",
    description: "Protective relay with load-responsive elements (21, 50, 51, 51V, 67)",
    group: "protection",
    prefix: "R",
    size: { w: 40, h: 40 },
    ports: [
      signal("i", 40, 20, "right", "Current input (from CT)"),
      signal("v", 20, 40, "bottom", "Voltage input (from VT)"),
    ],
    summary: (c) => {
      const count = c.elements.length;
      // The circle holds two device numbers; a relay with more shows "11"
      // (multifunction) there and its numbers here.
      const numbers = deviceNumbers(c.elements);
      return lines(
        3,
        numbers.length > RELAY_NUMBERS_IN_SYMBOL ? numbers.join(" ") : null,
        relayMakerLine(c.manufacturer, c.model),
        count > 0 ? `${count} element${count === 1 ? "" : "s"}` : null,
      );
    },
  },
};

export interface PaletteGroup {
  id: PaletteGroupId;
  label: string;
  types: readonly ComponentType[];
}

/** Palette layout. Every component type appears exactly once. */
export const PALETTE: readonly PaletteGroup[] = [
  { id: "sources", label: "Sources", types: ["grid", "syncGenerator", "asyncResource"] },
  { id: "network", label: "Network", types: ["bus", "line", "transformer2W", "transformer3W", "breaker"] },
  { id: "loads", label: "Loads and compensation", types: ["load", "reactiveDevice"] },
  { id: "instruments", label: "Instrument transformers", types: ["ct", "vt"] },
  { id: "protection", label: "Protection", types: ["relay"] },
];

export const COMPONENT_TYPES = Object.keys(CATALOG) as ComponentType[];

export function catalogEntry(type: ComponentType): CatalogEntry {
  return CATALOG[type] as CatalogEntry;
}

/** Label lines for a component (dispatches to its catalogue entry). */
export function summaryLines(component: Component): string[] {
  return catalogEntry(component.type).summary(component);
}

export function isComponentType(value: string): value is ComponentType {
  return Object.prototype.hasOwnProperty.call(CATALOG, value);
}
