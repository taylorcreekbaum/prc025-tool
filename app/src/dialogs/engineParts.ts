// The optional parts of a component or of a protective element with nothing
// entered, as the engine makes them.
//
// A dialog adds such a part when the user asks for it: a trip unit on a
// breaker, blinders on a distance element, a time curve, a claim of an
// exclusion. The interface writes no default value of its own
// (dialogs/defaults.ts): every part here is the engine's completion of an
// empty part, fetched once with one project that carries them all. Where
// the engine gives a value no default (the winding of a tap changer, the
// exclusion that is claimed, the kind of a determination), the dialog puts
// in what the user selected.
import { useEffect, useState } from "react";
import { engine, type EngineApi } from "../engine/api";
import type {
  Blinders,
  CapabilityCurve,
  Component,
  CurveEquation,
  DeltaCtConversion,
  DetcEntry,
  ElementOverride,
  EnteredLoad,
  ExclusionClaim,
  ImpedanceEntry,
  InputConfig,
  LoadEncroachment,
  Ltc,
  PickupTolerance,
  ProtectionElement,
  ResistanceAssumption,
  RestraintCharacteristic,
  SimulationResult,
  TimeCurve,
  TimeTolerance,
  TripUnit,
  UatMeasurement,
} from "../engine/bindings";
import type { ComponentOf, ComponentType } from "../model/catalog";

export interface EngineParts {
  simulation: SimulationResult;
  capabilityCurve: CapabilityCurve;
  uatMeasurement: UatMeasurement;
  /** A tap changer for de-energized operation that is fitted; the dialog sets the winding. */
  detcFitted: Extract<DetcEntry, { type: "fitted" }>;
  /** A load tap changer; the dialog sets the winding. */
  ltc: Ltc;
  impedanceEntry: { [K in ImpedanceEntry["type"]]: Extract<ImpedanceEntry, { type: K }> };
  typicalXOverR: Extract<ResistanceAssumption, { type: "typicalXOverR" }>;
  tripUnit: TripUnit;
  currentInput: InputConfig;
  voltageInput: InputConfig;
  blinders: Blinders;
  loadEncroachment: { [K in LoadEncroachment["type"]]: Extract<LoadEncroachment, { type: K }> };
  /** A time curve; the dialog sets the family. */
  curve: TimeCurve;
  equation: CurveEquation;
  restraint: RestraintCharacteristic;
  pickupTolerance: { [K in PickupTolerance["type"]]: Extract<PickupTolerance, { type: K }> };
  timeTolerance: TimeTolerance;
  deltaCtConversion: DeltaCtConversion;
  /** A claim of an exclusion; the dialog sets which. */
  exclusion: ExclusionClaim;
  /** A determination of the user; the dialog sets the kind. */
  elementOverride: ElementOverride;
  enteredLoad: EnteredLoad;
}

/** The carrier: one node for every component that shows a part, each part empty. */
const CARRIER: ReadonlyArray<Record<string, unknown>> = [
  { type: "syncGenerator", fieldForcing: {} },
  { type: "asyncResource", capabilityCurve: {} },
  {
    type: "transformer2W",
    uatMeasurement: {},
    detc: { type: "fitted", winding: "hv" },
    ltc: { winding: "hv" },
    impedance: { entry: { type: "rAndX" } },
  },
  { type: "transformer2W", impedance: { entry: { type: "zAndXOverR" } } },
  { type: "transformer2W", impedance: { entry: { type: "zOnly", resistance: { type: "typicalXOverR" } } } },
  { type: "breaker", tripUnit: {} },
  {
    type: "relay",
    inputs: [
      { id: "i", config: { type: "current" } },
      { id: "v", config: { type: "voltage" } },
    ],
    elements: [
      {
        id: "a",
        function: { type: "distance", blinders: {}, loadEncroachment: { type: "impedanceArc" } },
        pickupTolerance: { type: "percent" },
        timeTolerance: {},
        deltaCtConversion: {},
        exclusion: { exclusion: "e1" },
        elementOverride: { kind: "calculation", load: {} },
      },
      {
        id: "b",
        function: { type: "distance", loadEncroachment: { type: "resistiveReach" } },
        pickupTolerance: { type: "band" },
      },
      { id: "c", function: { type: "voltageRestrained", restraint: {}, curve: { equation: {} } } },
    ],
  },
];

function component<T extends ComponentType>(components: readonly Component[], index: number, type: T): ComponentOf<T> {
  const found = components[index];
  if (!found || found.type !== type) throw new Error("The engine did not return the parts it was asked to complete.");
  return found as ComponentOf<T>;
}

/** Take a part that must be there, or fail: an engine that leaves one out cannot be worked with. */
function present<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("The engine did not return the parts it was asked to complete.");
  return value;
}

function variant<T extends { type: string }, K extends T["type"]>(value: T | null | undefined, type: K): Extract<T, { type: K }> {
  const found = present(value);
  if (found.type !== type) throw new Error("The engine did not return the parts it was asked to complete.");
  return found as Extract<T, { type: K }>;
}

/** Ask the engine for every part. `api` is the engine to ask (the application's own by default). */
export async function fetchEngineParts(api: Pick<EngineApi, "newProject" | "normalizeProject"> = engine): Promise<EngineParts> {
  const empty = await api.newProject();
  const nodes = CARRIER.map((part, index) => ({ id: `n${index}`, name: "", x: 0, y: 0, rotation: 0, notes: "", component: part }));
  const completed = await api.normalizeProject(JSON.stringify({ ...empty, nodes }));
  const components = completed.nodes.map((node) => node.component);
  const unit = component(components, 0, "syncGenerator");
  const resource = component(components, 1, "asyncResource");
  const first = component(components, 2, "transformer2W");
  const second = component(components, 3, "transformer2W");
  const third = component(components, 4, "transformer2W");
  const breaker = component(components, 5, "breaker");
  const relay = component(components, 6, "relay");
  const element = (index: number): ProtectionElement => present(relay.elements[index]);
  const distanceA = variant(element(0).function, "distance");
  const distanceB = variant(element(1).function, "distance");
  const restrained = variant(element(2).function, "voltageRestrained");
  const curve = present(restrained.curve);
  const override = present(element(0).elementOverride);
  const zOnly = variant(third.impedance.entry, "zOnly");
  return {
    simulation: present(unit.fieldForcing),
    capabilityCurve: present(resource.capabilityCurve),
    uatMeasurement: present(first.uatMeasurement),
    detcFitted: variant(first.detc, "fitted"),
    ltc: present(first.ltc),
    impedanceEntry: {
      rAndX: variant(first.impedance.entry, "rAndX"),
      zAndXOverR: variant(second.impedance.entry, "zAndXOverR"),
      zOnly: { ...zOnly, resistance: null },
    },
    typicalXOverR: variant(zOnly.resistance, "typicalXOverR"),
    tripUnit: present(breaker.tripUnit),
    currentInput: present(relay.inputs[0]).config,
    voltageInput: present(relay.inputs[1]).config,
    blinders: present(distanceA.blinders),
    loadEncroachment: {
      impedanceArc: variant(distanceA.loadEncroachment, "impedanceArc"),
      resistiveReach: variant(distanceB.loadEncroachment, "resistiveReach"),
    },
    curve: { ...curve, equation: null },
    equation: present(curve.equation),
    restraint: present(restrained.restraint),
    pickupTolerance: {
      percent: variant(element(0).pickupTolerance, "percent"),
      band: variant(element(1).pickupTolerance, "band"),
    },
    timeTolerance: present(element(0).timeTolerance),
    deltaCtConversion: present(element(0).deltaCtConversion),
    exclusion: present(element(0).exclusion),
    elementOverride: { ...override, load: null },
    enteredLoad: present(override.load),
  };
}

let parts: Promise<EngineParts> | null = null;
/** The parts once the engine has answered. */
let known: EngineParts | null = null;

/** The parts, fetched from the engine the first time they are asked for. */
export function engineParts(): Promise<EngineParts> {
  parts ??= fetchEngineParts().then(
    (answer) => {
      known = answer;
      return answer;
    },
    (cause: unknown) => {
      // Ask again next time: a failure must not stay cached.
      parts = null;
      throw cause;
    },
  );
  return parts;
}

/**
 * Ask the engine for the parts ahead of the first dialog, so that a dialog
 * opens with every control ready (a finding of the engine can then put the
 * focus on a list that adds a part).
 */
export function preloadEngineParts(): void {
  engineParts().catch(() => undefined);
}

/**
 * The parts, for a dialog: `null` until the engine has answered (they are
 * asked for when the application starts). A control that adds a part is
 * disabled until then.
 */
export function useEngineParts(): EngineParts | null {
  const [value, setValue] = useState<EngineParts | null>(known);
  useEffect(() => {
    let current = true;
    engineParts().then(
      (answer) => {
        if (current) setValue(answer);
      },
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, []);
  return value;
}

/** A copy of a part, so that two places of the project never share one object. */
export function copyOf<T>(part: T): T {
  return structuredClone(part);
}
