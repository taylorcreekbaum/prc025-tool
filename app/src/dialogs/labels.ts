// The words the dialogs show for the values of the enumerations of the
// project file.
//
// The engine names these values (`bindings/*.ts`) and does not yet give
// them a text: its catalogue describes numbers only. Until it does, the
// texts stand here, once, in the order the lists show them; every table is
// typed by its enumeration, so a value the engine adds does not compile
// until it has its words. Nothing here is a limit, a range or a rule.
import type {
  Application,
  BlinderMeasure,
  BusStyle,
  CoolingClass,
  CtConnection,
  CurrentUnit,
  CurveFamily,
  CurveInterpolation,
  DepressedVoltageLocation,
  DeviceKind,
  Direction,
  DistanceShape,
  ImpedanceUnit,
  NominalVoltageForm,
  OffsetForm,
  OvercurrentKind,
  OverrideKind,
  RatioSource,
  SimulationLocation,
  StatementType,
  VoltageBasisKind,
  VoltageUnit,
  VtConnection,
  WindingPort,
} from "../engine/bindings";
import type { SelectOption } from "./fields";

/** The options of a list from a table of labels, in the order of the table. */
export function optionsOf<T extends string>(labels: Record<T, string>): SelectOption<T>[] {
  return (Object.keys(labels) as T[]).map((value) => ({ value, label: labels[value] }));
}

/** Value of the entry "not selected" of a list whose value may be left open. */
export const NOT_SELECTED = "";

/** The options of a list that may be left open: "Not selected" first. */
export function optionalOptionsOf<T extends string>(labels: Record<T, string>, none = "Not selected"): SelectOption<T | "">[] {
  return [{ value: NOT_SELECTED, label: none }, ...optionsOf(labels)];
}

export const BUS_STYLE_LABELS: Record<BusStyle, string> = {
  bar: "Bar",
  dot: "Junction point",
};

export const CT_CONNECTION_LABELS: Record<CtConnection, string> = {
  wye: "Wye",
  delta: "Delta",
};

export const VT_CONNECTION_LABELS: Record<VtConnection, string> = {
  wye: "Wye",
  openDelta: "Open delta",
};

export const RATIO_SOURCE_LABELS: Record<RatioSource, string> = {
  unverified: "Not verified",
  drawing: "Drawing",
  nameplate: "Nameplate",
  fieldVerified: "Verified in the field",
};

export const WINDING_LABELS: Record<WindingPort, string> = {
  hv: "HV winding",
  lv: "LV winding",
  w1: "Winding 1",
  w2: "Winding 2",
  w3: "Winding 3",
};

export const COOLING_CLASS_LABELS: Record<CoolingClass, string> = {
  onan: "ONAN (self-cooled)",
  onaf: "ONAF (forced air)",
  ofaf: "OFAF (forced oil and air)",
};

export const SIMULATION_LOCATION_LABELS: Record<SimulationLocation, string> = {
  generatorBus: "Generator bus",
  gsuHighSide: "High-voltage side of the GSU transformer",
  remoteEndOfLine: "Remote end of the line",
};

export const DEPRESSED_VOLTAGE_LABELS: Record<DepressedVoltageLocation, string> = {
  gsuHighSide: "High-voltage side of the GSU transformer",
  remoteEndOfLine: "Remote end of the line",
};

export const INTERPOLATION_LABELS: Record<CurveInterpolation, string> = {
  step: "Steps: each value holds until the next point",
  logLog: "Straight lines between the points on log-log axes",
};

export const NOMINAL_VOLTAGE_FORM_LABELS: Record<NominalVoltageForm, string> = {
  secondaryVolts: "Secondary volts",
  primaryKv: "Primary kV",
};

export const VOLTAGE_BASIS_LABELS: Record<VoltageBasisKind, string> = {
  lineToLine: "Line to line",
  lineToNeutral: "Line to neutral",
};

export const DISTANCE_SHAPE_LABELS: Record<DistanceShape, string> = {
  mho: "Mho (circle)",
  lens: "Lens or tomato",
  quadrilateral: "Quadrilateral",
  polygon: "Polygon (points)",
};

export const OFFSET_FORM_LABELS: Record<OffsetForm, string> = {
  forwardReachAndReverseOffset: "Forward reach and reverse offset",
  diameterAndOffset: "Diameter and offset",
};

export const BLINDER_MEASURE_LABELS: Record<BlinderMeasure, string> = {
  rAxisIntercept: "Where the blinder crosses the R axis",
  perpendicular: "At a right angle to the blinder",
};

export const LOAD_ENCROACHMENT_LABELS: Record<"impedanceArc" | "resistiveReach", string> = {
  impedanceArc: "Load impedance and two angles",
  resistiveReach: "Resistive reach and one angle",
};

export const OVERCURRENT_KIND_LABELS: Record<OvercurrentKind, string> = {
  instantaneous50: "Instantaneous or definite time (50)",
  time51: "Inverse time (51)",
  tripUnitLongTime: "Long time (L)",
  tripUnitShortTime: "Short time (S)",
  tripUnitInstantaneous: "Instantaneous (I)",
};

export const DIRECTION_LABELS: Record<Direction, string> = {
  nonDirectional: "Non-directional",
  towardTransmission: "Toward the Transmission system",
  towardGeneration: "Toward the generating units",
  towardAuxiliaryLoad: "Toward the auxiliary load",
};

/** The families as the rules name them (section 14.1). */
export const CURVE_FAMILY_LABELS: Record<CurveFamily, string> = {
  definiteTime: "Definite time",
  ieeeModeratelyInverse: "IEEE moderately inverse",
  ieeeVeryInverse: "IEEE very inverse",
  ieeeExtremelyInverse: "IEEE extremely inverse",
  iecStandardInverse: "IEC standard inverse",
  iecVeryInverse: "IEC very inverse",
  iecExtremelyInverse: "IEC extremely inverse",
  iecLongTimeInverse: "IEC long-time inverse",
  iecShortTimeInverse: "IEC short-time inverse",
  selU1: "SEL U1",
  selU2: "SEL U2",
  selU3: "SEL U3",
  selU4: "SEL U4",
  selU5: "SEL U5",
  geIacInverse: "GE IAC inverse",
  geIacVeryInverse: "GE IAC very inverse",
  geIacExtremelyInverse: "GE IAC extremely inverse",
  geIacShortInverse: "GE IAC short inverse",
  geAnsiModeratelyInverse: "GE ANSI moderately inverse",
  geAnsiNormallyInverse: "GE ANSI normally inverse",
  geAnsiVeryInverse: "GE ANSI very inverse",
  geAnsiExtremelyInverse: "GE ANSI extremely inverse",
  i2t: "I²t (time at a reference multiple)",
  parametric: "Equation with entered constants",
  custom: "Points from the published curve",
};

export const TOLERANCE_FORM_LABELS: Record<"percent" | "band", string> = {
  percent: "Percent of the setting",
  band: "Band in multiples of the setting",
};

export const OVERRIDE_KIND_LABELS: Record<OverrideKind, string> = {
  calculation: "Another calculation",
  notSubject: "Not subject to PRC-025",
  ownEvaluation: "Evaluated outside the tool",
};

/** The four statements of the rules (section 16.4): the sentence is also what the list puts into the reason. */
export const STATEMENT_LABELS: Record<StatementType, string> = {
  notLoadResponsive: "The element is not load-responsive.",
  transmissionLine: "The relay is on a Transmission line that is not used exclusively to export energy from the plant.",
  doesNotTripGenerator: "A UAT relay whose operation does not trip the generator.",
  schemeCannotTripOnLossOfComms:
    "The supervisory element of a communication-assisted scheme that cannot trip for loss of communications.",
};

export const APPLICATION_LABELS: Record<Application, string> = {
  syncGenerator: "Synchronous generating units",
  asyncGenerator: "Asynchronous generating units",
  gsuSync: "GSU transformer, synchronous generation",
  gsuAsync: "GSU transformer, asynchronous generation only",
  gsuHybrid: "GSU transformer, synchronous and asynchronous generation",
  uat: "Unit auxiliary transformer",
  interconnectionSync: "High-voltage side of the GSU or remote end of the line, synchronous generation",
  interconnectionAsync: "High-voltage side of the GSU or remote end of the line, asynchronous generation only",
  interconnectionHybrid: "High-voltage side of the GSU or remote end of the line, synchronous and asynchronous generation",
};

export const DEVICE_KIND_LABELS: Record<DeviceKind, string> = {
  relay: "Relay",
  tripUnit: "Trip unit",
};

// --- units of settings ----------------------------------------------------------

/** A unit of a setting: what the list says, and the short form beside the number. */
export interface UnitText {
  label: string;
  symbol: string;
}

export const CURRENT_UNIT_TEXTS: Record<CurrentUnit, UnitText> = {
  secondaryAmps: { label: "Secondary amperes", symbol: "A sec" },
  primaryAmps: { label: "Primary amperes", symbol: "A pri" },
  multipleOfCtRating: { label: "Multiple of the CT rating", symbol: "x CT rating" },
  multipleOfNominal: { label: "Multiple of the nominal current", symbol: "x nominal" },
  perUnitOfBase: { label: "Per unit of the base current", symbol: "pu" },
  percentOfBase: { label: "Percent of the base current", symbol: "%" },
  multipleOfSensor: { label: "Multiple of the sensor rating (trip unit)", symbol: "x sensor" },
  multipleOfPlug: { label: "Multiple of the rating plug (trip unit)", symbol: "x plug" },
  multipleOfLongTimePickup: { label: "Multiple of the long-time pickup (trip unit)", symbol: "x long-time pickup" },
};

export const VOLTAGE_UNIT_TEXTS: Record<VoltageUnit, UnitText> = {
  secondaryVoltsLineToLine: { label: "Secondary volts, line to line", symbol: "V sec L-L" },
  secondaryVoltsLineToNeutral: { label: "Secondary volts, line to neutral", symbol: "V sec L-N" },
  primaryKvLineToLine: { label: "Primary kV, line to line", symbol: "kV pri L-L" },
  perUnitOfNominal: { label: "Per unit of the nominal voltage", symbol: "pu" },
  percentOfNominal: { label: "Percent of the nominal voltage", symbol: "%" },
};

export const IMPEDANCE_UNIT_TEXTS: Record<ImpedanceUnit, UnitText> = {
  secondaryOhms: { label: "Secondary ohms", symbol: "Ω sec" },
  primaryOhms: { label: "Primary ohms", symbol: "Ω pri" },
  perUnit: { label: "Per unit of the base impedance", symbol: "pu" },
  percent: { label: "Percent of the base impedance", symbol: "%" },
};
