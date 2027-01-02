// A number field drawn from the engine's description of the value.
//
// The engine describes every number it reads (`Catalog.fields`: label, unit,
// hard range, usual range, allowed values; rules, section 19.3). A dialog
// names the value by its field path and this field does the rest:
//
//  - the label and the unit are the engine's;
//  - a value outside the hard range is refused: the entry is marked, the
//    stored value stays, and the dialog cannot be confirmed. The text is the
//    engine's for that case (the diagnostic `value-out-of-range` of the
//    catalogue), followed by the range of the field;
//  - a value outside the usual range is stored and carries a caution, the
//    engine's text for `value-unusual` with the usual range. It blocks
//    nothing;
//  - an empty box is "not entered" and says so; it is never 0.
//
// The rules allow this use of the table ("The user interface may use the
// same table to mark a field while it is edited; the engine is the
// authority"). Nothing of a range is typed here.
import { createContext, useContext, type ReactNode } from "react";
import type { DiagnosticCode, FieldScope, FieldSpec } from "../engine/bindings";
import { engineCatalog, fieldSpec } from "../model/reference";
import { NumberField, SelectField, type SelectOption } from "./fields";
import { formatNumberInput, type NumberRules } from "./number";

/** What the box of a number shows while nothing is entered. */
export const NOT_ENTERED = "not entered";

interface SpecScope {
  scope: FieldScope;
  /** Component type of the node, or function type of the protective element. */
  kind: string;
}

const SpecScopeContext = createContext<SpecScope>({ scope: "node", kind: "" });

/**
 * Says what the field paths below are paths of: a node of this component
 * type, or a protective element of this function type.
 */
export function FieldScopeProvider({ scope, kind, children }: SpecScope & { children: ReactNode }) {
  return <SpecScopeContext.Provider value={{ scope, kind }}>{children}</SpecScopeContext.Provider>;
}

/** The engine's description of a field of the component or element being edited, or `null`. */
export function useFieldSpec(path: string): FieldSpec | null {
  const { scope, kind } = useContext(SpecScopeContext);
  return fieldSpec(scope, kind, path);
}

/** Looks up the engine's description of any field of the component or element being edited. */
export function useSpecLookup(): (path: string) => FieldSpec | null {
  const { scope, kind } = useContext(SpecScopeContext);
  return (path) => fieldSpec(scope, kind, path);
}

/** The sentence of the engine for a diagnostic code (`DiagnosticInfo.when`), or "" before the catalogue is there. */
export function diagnosticText(code: DiagnosticCode): string {
  return engineCatalog()?.diagnostics.find((entry) => entry.code === code)?.when ?? "";
}

/**
 * What the engine says about an input that is listed in the basis record
 * (`Catalog.basisInputs`, rules, section 22.3): the statement the record
 * will carry once the input is entered. A dialog shows it under the field,
 * so that the user reads what the entry stands for before making it. ""
 * when the catalogue has no such entry.
 */
export function basisInputStatement(id: string): string {
  return engineCatalog()?.basisInputs.find((entry) => entry.id === id)?.statement ?? "";
}

const n = formatNumberInput;
const withUnit = (text: string, unit: string) => (unit === "" ? text : `${text} ${unit}`);

/** "1, 5 or 10". */
function listed(values: readonly number[]): string {
  const texts = values.map((value) => n(value));
  if (texts.length <= 1) return texts.join("");
  return `${texts.slice(0, -1).join(", ")} or ${texts[texts.length - 1]}`;
}

/**
 * The hard range of a field in words, with the unit: "0.001 to 10000 kV",
 * "above 0, up to 1000000", "1 or 5 A". "" when every number is allowed.
 */
export function rangeText(spec: FieldSpec, unit: string = spec.unit): string {
  if (spec.allowed.length > 0) return withUnit(listed(spec.allowed), unit);
  const { min, max } = spec;
  if (min !== null && max !== null) {
    if (spec.minInclusive && spec.maxInclusive) return withUnit(`${n(min)} to ${n(max)}`, unit);
    if (spec.minInclusive) return withUnit(`${n(min)} to below ${n(max)}`, unit);
    if (spec.maxInclusive) return withUnit(`above ${n(min)}, up to ${n(max)}`, unit);
    return withUnit(`above ${n(min)} and below ${n(max)}`, unit);
  }
  if (min !== null) return spec.minInclusive ? `${withUnit(n(min), unit)} or more` : `above ${withUnit(n(min), unit)}`;
  if (max !== null) return spec.maxInclusive ? `up to ${withUnit(n(max), unit)}` : `below ${withUnit(n(max), unit)}`;
  return "";
}

/** The usual range of a field in words, or "" when it has none. */
export function usualRangeText(spec: FieldSpec, unit: string = spec.unit): string {
  const { usualMin, usualMax } = spec;
  if (usualMin !== null && usualMax !== null) return withUnit(`${n(usualMin)} to ${n(usualMax)}`, unit);
  if (usualMin !== null) return `${withUnit(n(usualMin), unit)} or more`;
  if (usualMax !== null) return `up to ${withUnit(n(usualMax), unit)}`;
  return "";
}

/** What a refused value is told: the engine's sentence and the range of the field. */
export function refusalText(spec: FieldSpec, unit: string = spec.unit): string | undefined {
  const range = rangeText(spec, unit);
  if (range === "") return undefined;
  return `${diagnosticText("value-out-of-range")} This field takes ${range}.`.trim();
}

/** The caution on a value outside the usual range of its field, or `null`. It blocks nothing. */
export function usualCaution(spec: FieldSpec | null, value: number | null, unit?: string): string | null {
  if (spec === null || value === null) return null;
  const below = spec.usualMin !== null && value < spec.usualMin;
  const above = spec.usualMax !== null && value > spec.usualMax;
  if (!below && !above) return null;
  return `${diagnosticText("value-unusual")} Usual for this field: ${usualRangeText(spec, unit ?? spec.unit)}.`.trim();
}

/** The hard range of a field as the rules a number entry is checked against. */
export function specRules(spec: FieldSpec | null, unit?: string): NumberRules {
  if (spec === null) return {};
  return {
    min: spec.min ?? undefined,
    max: spec.max ?? undefined,
    minExclusive: spec.min !== null && !spec.minInclusive,
    maxExclusive: spec.max !== null && !spec.maxInclusive,
    allowed: spec.allowed.length > 0 ? spec.allowed : undefined,
    rangeMessage: refusalText(spec, unit ?? spec.unit),
  };
}

export interface EngineNumberProps {
  /**
   * Field path of the value (rules, section 19): on the node in a component
   * dialog, on the protective element inside the part of an element. The
   * engine's description is looked up by it, and the field is anchored to it.
   */
  path: string;
  /** `null` is "not entered". */
  value: number | null;
  onChange(value: number | null): void;
  /** Replaces the label of the engine (a table cell whose column heading says it, a row that names a winding). */
  label?: string;
  /** The unit of a value whose unit the user selects: replaces the unit of the description. */
  unit?: string;
  /** Whole numbers only (a count). The engine's description does not say this. */
  integer?: boolean;
  required?: boolean;
  hint?: ReactNode;
  /** Error decided by the dialog: a rule between several fields. */
  error?: string | null;
  disabled?: boolean;
  bare?: boolean;
  autoFocus?: boolean;
}

/** A number of the project, drawn from the engine's description of it: see the top of this file. */
export function EngineNumber({
  path,
  value,
  onChange,
  label,
  unit,
  integer,
  required,
  hint,
  error,
  disabled,
  bare,
  autoFocus,
}: EngineNumberProps) {
  const spec = useFieldSpec(path);
  const shownUnit = unit ?? spec?.unit ?? "";
  if (spec !== null && spec.allowed.length > 0) {
    // A value that is one of a few: a list, with "not entered" as its own entry.
    const stored = value !== null && !spec.allowed.includes(value);
    const options: SelectOption<string>[] = [
      { value: "", label: NOT_ENTERED },
      ...spec.allowed.map((allowed) => ({ value: n(allowed), label: withUnit(n(allowed), shownUnit) })),
      ...(stored ? [{ value: n(value), label: `${withUnit(n(value), shownUnit)} (as stored)` }] : []),
    ];
    return (
      <SelectField<string>
        label={label ?? spec.label}
        field={path}
        value={value === null ? "" : n(value)}
        options={options}
        onChange={(text) => onChange(text === "" ? null : Number(text))}
        hint={hint}
        error={stored ? refusalText(spec, shownUnit) : (required && value === null ? "Select a value." : error)}
        disabled={disabled}
        bare={bare}
        autoFocus={autoFocus}
      />
    );
  }
  return (
    <NumberField
      label={label ?? spec?.label ?? path}
      field={path}
      value={value}
      onChange={onChange}
      unit={shownUnit === "" ? undefined : shownUnit}
      placeholder={NOT_ENTERED}
      integer={integer}
      required={required}
      hint={hint}
      error={error}
      warning={usualCaution(spec, value, shownUnit)}
      disabled={disabled}
      bare={bare}
      autoFocus={autoFocus}
      {...specRules(spec, shownUnit)}
    />
  );
}
