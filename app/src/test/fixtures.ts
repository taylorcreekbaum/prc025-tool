// Test fixtures. The application itself never hard-codes component defaults
// (they come from the engine); tests need a stand-in that does not require
// the WebAssembly package to be built. Shapes are checked against the
// generated bindings by the compiler.
import type { Component, Edge, Node, Project, ProtectionElement } from "../engine/bindings";
import type { ComponentType } from "../model/catalog";
import { placeComponent } from "../model/ops";
import type { Point } from "../model/geometry";

export const DEFAULTS: Component[] = [
  { type: "bus", nominalKv: null },
  { type: "grid", nominalKv: null },
  {
    type: "syncGenerator",
    nameplateMva: null,
    ratedPf: null,
    ratedKv: null,
    grossMwReported: null,
    electedMw: null,
    fieldForcing: null,
  },
  {
    type: "asyncResource",
    technology: "solarPv",
    unitMva: null,
    unitCount: 1,
    ratedPf: null,
    ratedKv: null,
    electedMw: null,
    electedMvar: null,
    capabilityCurve: [],
  },
  { type: "reactiveDevice", kind: "capacitorBank", ratedMvar: null },
  { type: "load", mva: null },
  {
    type: "transformer2W",
    role: "gsu",
    baseMva: null,
    maxMva: null,
    hvKv: null,
    lvKv: null,
    tap: { kind: "detc", side: "hv", inServiceKv: null, minKv: null, maxKv: null },
    zPercent: null,
    xOverR: null,
    vectorGroup: "",
    uatMeasurement: null,
  },
  { type: "transformer3W", role: "gsu", w1Kv: null, w2Kv: null, w3Kv: null, maxMva: null },
  { type: "line", nominalKv: null, exportOnly: true, length: "" },
  { type: "breaker", normallyOpen: false, tripUnit: null },
  {
    type: "ct",
    primaryA: null,
    secondaryA: 5,
    connection: "wye",
    basis: { source: "unverified", reference: "" },
  },
  {
    type: "vt",
    ratioPrimary: null,
    ratioSecondary: 1,
    connection: "wye",
    basis: { source: "unverified", reference: "" },
  },
  {
    type: "relay",
    manufacturer: "",
    model: "",
    preset: "",
    settingsReference: "",
    programmed: {
      ctPrimaryA: null,
      ctSecondaryA: null,
      vtRatio: null,
      nominalCurrentA: null,
      nominalVoltageV: null,
      nominalVoltageBasis: "lineToLine",
      baseMva: null,
      baseKv: null,
    },
    elements: [],
  },
];

export function emptyProject(): Project {
  return {
    schemaVersion: 1,
    info: {
      facilityName: "",
      entityName: "",
      ncrId: "",
      functions: [],
      region: "",
      transmissionPlanner: "",
      capabilityReference: "",
      documentNumber: "",
      revision: "",
      studyDate: "",
      preparedBy: { name: "", title: "", date: "" },
      reviewedBy: { name: "", title: "", date: "" },
      approvedBy: { name: "", title: "", date: "" },
      revisionHistory: [],
      notes: "",
    },
    study: { voltageIteration: "converged", restraintEvaluation: "atCalculatedVoltage" },
    nodes: [],
    edges: [],
  };
}

export function defaultComponent<T extends ComponentType>(type: T): Extract<Component, { type: T }> {
  const found = DEFAULTS.find((component) => component.type === type);
  if (!found) throw new Error(`no default for ${type}`);
  return structuredClone(found) as Extract<Component, { type: T }>;
}

/** A node with explicit id and top-left position. */
export function node(id: string, type: ComponentType, x: number, y: number, extra: Partial<Node> = {}): Node {
  return {
    id,
    name: id.toUpperCase(),
    x,
    y,
    rotation: 0,
    size: type === "bus" ? 200 : null,
    notes: "",
    component: defaultComponent(type),
    ...extra,
  };
}

export function edge(id: string, from: [string, string], to: [string, string], kind: Edge["kind"] = "power"): Edge {
  return { id, kind, from: { node: from[0], port: from[1] }, to: { node: to[0], port: to[1] } };
}

export function project(nodes: Node[], edges: Edge[] = []): Project {
  return { ...emptyProject(), nodes, edges };
}

/** Place a component through the same operation the canvas uses; returns the new project and node. */
export function place(base: Project, type: ComponentType, pointer: Point): { project: Project; node: Node } {
  const result = placeComponent(base, DEFAULTS, type, pointer);
  const id = result.select?.nodes[0];
  const placed = result.project.nodes.find((candidate) => candidate.id === id);
  if (!placed) throw new Error("nothing placed");
  return { project: result.project, node: placed };
}

export function element(id: string, overrides: Partial<ProtectionElement> = {}): ProtectionElement {
  return {
    id,
    label: "",
    enabled: true,
    function: { type: "overcurrent", kind: "time51", pickup: null, unit: "secondaryAmps", curve: null },
    ct: null,
    vt: null,
    direction: "nonDirectional",
    scheme: "standalone",
    appliedOn: "auto",
    tripsGenerator: true,
    exclusion: null,
    optionOverride: null,
    simulation: null,
    tolerancePercent: null,
    ...overrides,
  };
}
