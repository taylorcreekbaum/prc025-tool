// The drawing table of the component kinds: one entry per kind drives the
// palette, the symbol box, the terminals on the symbol, the naming and the
// lines of the name tag. Adding a kind means adding one entry here and one
// symbol in canvas/symbols.tsx (both are typed as records over every
// `Component` type, so the compiler points at what is missing).
//
// What is not here is the engine's: the kinds themselves and their default
// values (`default_components_json`, in the editor store), the description
// of every numeric field and its unit, and the protective elements with
// their labels (the catalogue, through model/reference.ts). This table holds
// only what the engine does not describe and a drawing needs: where a
// terminal sits on the symbol, how large the symbol is, in which group of the
// palette it stands, and the short words of the name tag. The names of the
// kinds and of the values of an enumeration (transformer role, technology)
// are written here too, because the catalogue of the engine has none.
import type {
  AsyncTechnology,
  Component,
  ElementFunction,
  ProtectionElement,
  ReactiveKind,
  RelayInput,
  TransformerRole,
} from "../engine/bindings";
import { formatNumber as n, isSet, joinParts, lines } from "./format";
import { fieldUnit, templateOf } from "./reference";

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
  /**
   * True for a terminal that is wired only by drawing a wire to it: a
   * component dropped beside another one is never connected through it.
   */
  manual?: boolean;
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
  /**
   * Ports at rotation 0. Empty for the bus, whose whole bar is one zone, and
   * for the relay, whose ports are its inputs (`portsOf`).
   */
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
/** The neutral end of the winding of a generating unit: only a neutral-side CT is wired to it, by hand. */
const neutral = (x: number, y: number): PortDef => ({ ...power("n", x, y, "bottom", "Neutral end of the winding"), manual: true });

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
  interconnection: "Interconnection",
  other: "Other",
};

/** A value with the unit the engine prints next to its field, e.g. "13.8 kV". `null` when not entered. */
function valued(value: number | null, type: ComponentType, path: string): string | null {
  if (!isSet(value)) return null;
  const unit = fieldUnit("node", type, path);
  return unit ? `${n(value)} ${unit}` : n(value);
}

/** Several values of one unit, e.g. "345/13.8 kV": those entered, in order. `null` when none is. */
function valuedList(values: ReadonlyArray<number | null>, type: ComponentType, path: string): string | null {
  const present = values.filter(isSet);
  if (present.length === 0) return null;
  const unit = fieldUnit("node", type, path);
  const text = present.map((value) => n(value)).join("/");
  return unit ? `${text} ${unit}` : text;
}

/**
 * The label of a protective element as written in the relay circle: the
 * label the engine gives the element of this function (21, 50, 51, 51V-R,
 * 51V-C; the stages of a trip unit: L, S, I). "" for a function the engine
 * has no template for.
 */
export function deviceNumber(fn: ElementFunction): string {
  return templateOf(fn)?.label ?? "";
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
  for (const element of elements) {
    const number = element.enabled ? deviceNumber(element.function) : "";
    if (number !== "") seen.add(number);
  }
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
    summary: (c) => lines(2, valued(c.nominalKv, "grid", "component.nominalKv")),
  },
  syncGenerator: {
    type: "syncGenerator",
    label: "Synchronous generator",
    description: "Synchronous generating unit",
    group: "sources",
    prefix: "G",
    size: { w: 40, h: 40 },
    ports: [power("t", 20, 0, "top", "Terminal"), neutral(20, 40)],
    summary: (c) =>
      lines(
        2,
        joinParts(
          valued(c.nameplateMva, "syncGenerator", "component.nameplateMva"),
          valued(c.ratedKv, "syncGenerator", "component.ratedKv"),
        ),
        joinParts(
          valued(c.grossMwReported, "syncGenerator", "component.grossMwReported"),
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
    ports: [power("t", 20, 0, "top", "Terminal"), neutral(20, 40)],
    summary: (c) => {
      const rating = valued(c.unitMva, "asyncResource", "component.unitMva");
      return lines(
        2,
        joinParts(
          rating !== null && isSet(c.unitCount) && c.unitCount > 1 ? `${n(c.unitCount)} x ${rating}` : rating,
          valued(c.ratedKv, "asyncResource", "component.ratedKv"),
        ),
        ASYNC_TECHNOLOGY_LABELS[c.technology],
      );
    },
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
    summary: (c) => lines(2, valued(c.nominalKv, "bus", "component.nominalKv")),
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
    summary: (c) => lines(2, joinParts(valued(c.nominalKv, "line", "component.nominalKv"), c.length.trim() || null)),
  },
  transformer2W: {
    type: "transformer2W",
    label: "Two-winding transformer",
    description: "Two-winding transformer",
    group: "network",
    prefix: "T",
    size: { w: 40, h: 60 },
    ports: [
      power("hv", 20, 0, "top", "High-voltage terminal"),
      power("lv", 20, 60, "bottom", "Low-voltage terminal"),
    ],
    series: ["hv", "lv"],
    summary: (c) => {
      const entry = c.impedance.entry;
      const impedance =
        entry.type === "rAndX"
          ? valued(entry.xPercent, "transformer2W", "component.impedance.entry.xPercent")
          : valued(entry.zPercent, "transformer2W", "component.impedance.entry.zPercent");
      return lines(
        2,
        joinParts(
          valued(c.maxMva, "transformer2W", "component.maxMva"),
          valuedList([c.hvKv, c.lvKv], "transformer2W", "component.hvKv"),
        ),
        joinParts(
          c.role ? TRANSFORMER_ROLE_LABELS[c.role] : null,
          impedance !== null ? `${entry.type === "rAndX" ? "X" : "Z"} ${impedance}` : null,
        ),
      );
    },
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
      lines(
        3,
        valuedList([c.w1.maxMva, c.w2.maxMva, c.w3.maxMva], "transformer3W", "component.w1.maxMva"),
        valuedList([c.w1.ratedKv, c.w2.ratedKv, c.w3.ratedKv], "transformer3W", "component.w1.ratedKv"),
        c.role ? TRANSFORMER_ROLE_LABELS[c.role] : null,
      ),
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
          ? joinParts("Trip unit", valued(c.tripUnit.sensorA, "breaker", "component.tripUnit.sensorA"))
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
    summary: (c) => lines(2, valued(c.mva, "load", "component.mva")),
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
        valued(c.ratedMvar, "reactiveDevice", "component.ratedMvar"),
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
    summary: (c) => {
      const unit = fieldUnit("node", "ct", "component.primaryA");
      const ratio = isSet(c.primaryA) ? `${n(c.primaryA)}/${isSet(c.secondaryA) ? n(c.secondaryA) : "?"}` : null;
      return lines(2, ratio !== null && unit ? `${ratio} ${unit}` : ratio, c.connection === "delta" ? "Delta" : null);
    },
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
    description: "Protective relay with its load-responsive elements",
    group: "protection",
    prefix: "R",
    size: { w: 40, h: 40 },
    // The ports of a relay are its inputs: see `portsOf`.
    ports: [],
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

/** Places along one side of the relay symbol, on the grid: one, two or three inputs. */
function spread(count: number): number[] {
  return count <= 1 ? [20] : count === 2 ? [10, 30] : [10, 20, 30];
}

/** How many inputs of one type a side of the relay symbol takes. */
const RELAY_INPUTS_PER_SIDE = 3;

/**
 * Where the inputs of a relay sit on its symbol. The inputs are the ports
 * (the port name is the id of the input). Current inputs stand on the right
 * side, from the top in the order of the relay; a fourth to sixth stand on
 * the left side. Voltage inputs stand at the bottom from the left, a fourth
 * to sixth at the top. Further inputs of a type share the last place: they
 * are wired from the keyboard (C) or after turning the relay.
 */
function relayPorts(inputs: readonly RelayInput[]): PortDef[] {
  const ports: PortDef[] = [];
  const place = (type: "current" | "voltage") => {
    const ofType = inputs.filter((input) => input.config.type === type);
    const first = spread(Math.min(ofType.length, RELAY_INPUTS_PER_SIDE));
    const second = spread(Math.min(Math.max(ofType.length - RELAY_INPUTS_PER_SIDE, 0), RELAY_INPUTS_PER_SIDE));
    ofType.forEach((input, index) => {
      const onFirst = index < RELAY_INPUTS_PER_SIDE;
      const along = onFirst
        ? (first[index] as number)
        : (second[Math.min(index - RELAY_INPUTS_PER_SIDE, second.length - 1)] as number);
      const name = input.label.trim() || input.id;
      ports.push(
        type === "current"
          ? signal(input.id, onFirst ? 40 : 0, along, onFirst ? "right" : "left", `Current input ${name} (from CT)`)
          : signal(input.id, along, onFirst ? 40 : 0, onFirst ? "bottom" : "top", `Voltage input ${name} (from VT)`),
      );
    });
  };
  place("current");
  place("voltage");
  return ports;
}

const relayPortCache = new WeakMap<readonly RelayInput[], readonly PortDef[]>();

/**
 * The ports of a component at rotation 0: those of its kind, and for a relay
 * one signal port per input. Empty for a bus.
 */
export function portsOf(component: Component): readonly PortDef[] {
  if (component.type !== "relay") return CATALOG[component.type].ports;
  let ports = relayPortCache.get(component.inputs);
  if (!ports) {
    ports = relayPorts(component.inputs);
    relayPortCache.set(component.inputs, ports);
  }
  return ports;
}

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
