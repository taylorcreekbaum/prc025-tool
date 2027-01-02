// The editor of one protective element: its settings, its time curve, the
// relay inputs it measures, and what the user states about it. The parts
// stand under a strip of tabs (dialogs/parts.tsx); the fields are anchored
// to their paths on the element (rules, section 19), so a finding of the
// engine opens the editor on its field.
import type {
  CurrentUnit,
  ElementFunction,
  OvercurrentKind,
  ProtectionElement,
  TimeCurve,
  VoltageUnit,
} from "../../../engine/bindings";
import { elementTemplates, templateOf } from "../../../model/reference";
import { basisInputStatement, diagnosticText, EngineNumber, FieldScopeProvider } from "../../engineField";
import { copyOf } from "../../engineParts";
import { CheckboxField, FieldGroup, SelectField, TextArea, TextField, type SelectOption } from "../../fields";
import { CURRENT_UNIT_TEXTS, DIRECTION_LABELS, OVERCURRENT_KIND_LABELS, VOLTAGE_UNIT_TEXTS } from "../../labels";
import { FormParts, type FormPart } from "../../parts";
import { PointTable } from "../../points";
import { UnitSelect } from "../../units";
import { EnumField, NotEntered } from "../frame";
import { ExclusionFields, OverrideFields, SimulationList } from "./claims";
import type { ElementContext } from "./context";
import { CurveFields, ToleranceFields } from "./curve";
import { DistanceFields } from "./distance";

type Overcurrent = Extract<ElementFunction, { type: "overcurrent" }>;
type Restrained = Extract<ElementFunction, { type: "voltageRestrained" }>;
type Controlled = Extract<ElementFunction, { type: "voltageControlled" }>;

/** The kinds of overcurrent element a device carries: those of the engine's templates for it. */
function kindsOf(context: ElementContext): OvercurrentKind[] {
  const kinds: OvercurrentKind[] = [];
  for (const template of elementTemplates()) {
    const fn = template.element.function;
    if (template.device === context.device && fn.type === "overcurrent") kinds.push(fn.kind);
  }
  return kinds;
}

/** The pickup of an overcurrent or voltage-dependent element and the unit it is entered in. */
function PickupFields({
  fn,
  onChange,
}: {
  fn: Overcurrent | Restrained | Controlled;
  onChange(patch: { pickup?: number | null; unit?: CurrentUnit }): void;
}) {
  return (
    <>
      <EngineNumber path="function.pickup" unit={CURRENT_UNIT_TEXTS[fn.unit].symbol} value={fn.pickup} onChange={(pickup) => onChange({ pickup })} />
      <UnitSelect
        label="Unit of the pickup"
        field="function.unit"
        value={fn.unit}
        texts={CURRENT_UNIT_TEXTS}
        setting="the pickup"
        numbers={[fn.pickup]}
        onChange={(unit) => onChange({ unit })}
      />
    </>
  );
}

/** A voltage setting of a 51V element and the unit it is entered in. */
function VoltageSetting({
  path,
  value,
  unit,
  setting,
  onValue,
  onUnit,
}: {
  path: string;
  value: number | null;
  unit: VoltageUnit | null;
  setting: string;
  onValue(value: number | null): void;
  onUnit(unit: VoltageUnit): void;
}) {
  return (
    <>
      <EngineNumber path={path} unit={unit === null ? undefined : VOLTAGE_UNIT_TEXTS[unit].symbol} value={value} onChange={onValue} />
      <UnitSelect
        label="Unit of the voltage"
        field="function.voltageUnit"
        value={unit}
        texts={VOLTAGE_UNIT_TEXTS}
        setting={setting}
        numbers={[value]}
        onChange={onUnit}
        hint={unit === null ? "The unit has no default: select it." : undefined}
      />
    </>
  );
}

function FunctionFields({
  element,
  update,
  context,
}: {
  element: ProtectionElement;
  update(patch: Partial<ProtectionElement>): void;
  context: ElementContext;
}) {
  const fn = element.function;
  const parts = context.parts;
  if (fn.type === "distance") {
    return <DistanceFields fn={fn} onChange={(next) => update({ function: next })} parts={parts} />;
  }
  if (fn.type === "overcurrent") {
    const kinds = kindsOf(context);
    const kindOptions: SelectOption<OvercurrentKind>[] = [
      ...kinds.map((kind) => ({ value: kind, label: OVERCURRENT_KIND_LABELS[kind] })),
      // A kind the device does not carry is listed only while it is stored, so that it can be changed.
      ...(kinds.includes(fn.kind) ? [] : [{ value: fn.kind, label: `${OVERCURRENT_KIND_LABELS[fn.kind]} (as stored)` }]),
    ];
    const changeKind = (kind: OvercurrentKind) => {
      const before = templateOf(fn)?.label;
      const after = templateOf({ ...fn, kind })?.label;
      // The label follows the kind while it is still the one the engine gave the element.
      const label = before !== undefined && after !== undefined && element.label === before ? after : element.label;
      update({ function: { ...fn, kind }, label });
    };
    return (
      <FieldGroup title="Overcurrent element" field="function">
        <SelectField<OvercurrentKind>
          label="Kind"
          field="function.kind"
          value={fn.kind}
          options={kindOptions}
          onChange={changeKind}
          warning={kinds.includes(fn.kind) ? null : diagnosticText("element-kind-invalid-for-device")}
        />
        <PickupFields fn={fn} onChange={(patch) => update({ function: { ...fn, ...patch } })} />
      </FieldGroup>
    );
  }
  if (fn.type === "voltageRestrained") {
    const restraint = fn.restraint;
    const presetRestraint = context.preset?.restraint ?? null;
    return (
      <>
        <FieldGroup title="Voltage-restrained overcurrent element" field="function">
          <PickupFields fn={fn} onChange={(patch) => update({ function: { ...fn, ...patch } })} />
          <VoltageSetting
            path="function.fullRestraintVoltage"
            value={fn.fullRestraintVoltage}
            unit={fn.voltageUnit}
            setting="the full restraint voltage"
            onValue={(fullRestraintVoltage) => update({ function: { ...fn, fullRestraintVoltage } })}
            onUnit={(voltageUnit) => update({ function: { ...fn, voltageUnit } })}
          />
        </FieldGroup>
        <FieldGroup
          title="Restraint characteristic"
          field="function.restraint"
          description="How the pickup falls with the voltage: the voltage in per unit of the full restraint voltage and the multiplier of the pickup at that voltage."
        >
          <CheckboxField
            label="A restraint characteristic is entered"
            testId="restraint-entered"
            checked={restraint !== null}
            disabled={parts === null}
            onChange={(entered) => update({ function: { ...fn, restraint: entered && parts ? copyOf(parts.restraint) : null } })}
          />
          {restraint === null ? (
            <NotEntered>{diagnosticText("restraint-data-not-entered")}</NotEntered>
          ) : (
            <>
              <PointTable
                field="function.restraint.points"
                caption="Points of the restraint characteristic"
                columns={[{ key: "voltagePu" }, { key: "multiple" }]}
                points={restraint.points}
                onChange={(points) => update({ function: { ...fn, restraint: { ...restraint, points } } })}
                emptyText="No point is entered."
              />
              <TextField
                label="Reference"
                field="function.restraint.reference"
                value={restraint.reference}
                onChange={(reference) => update({ function: { ...fn, restraint: { ...restraint, reference } } })}
                hint="The page of the instruction manual the characteristic comes from."
              />
              {presetRestraint !== null && context.preset && (
                <div>
                  <button
                    type="button"
                    className="btn btn-small"
                    data-testid="restraint-from-preset"
                    onClick={() => update({ function: { ...fn, restraint: copyOf(presetRestraint) } })}
                  >
                    Fill in from the preset “{context.preset.label}”
                  </button>
                  <span className="field-hint"> {context.preset.note}</span>
                </div>
              )}
            </>
          )}
        </FieldGroup>
      </>
    );
  }
  return (
    <FieldGroup title="Voltage-controlled overcurrent element" field="function">
      <PickupFields fn={fn} onChange={(patch) => update({ function: { ...fn, ...patch } })} />
      <VoltageSetting
        path="function.controlVoltage"
        value={fn.controlVoltage}
        unit={fn.voltageUnit}
        setting="the control voltage"
        onValue={(controlVoltage) => update({ function: { ...fn, controlVoltage } })}
        onUnit={(voltageUnit) => update({ function: { ...fn, voltageUnit } })}
      />
    </FieldGroup>
  );
}

/** Which relay inputs the element measures, its direction and the conversion on delta-connected CTs. */
function InputFields({
  element,
  update,
  context,
}: {
  element: ProtectionElement;
  update(patch: Partial<ProtectionElement>): void;
  context: ElementContext;
}) {
  const current = context.inputs.filter((input) => input.config.type === "current");
  const voltage = context.inputs.filter((input) => input.config.type === "voltage");
  const unknown = element.currentInputs.filter((id) => !current.some((input) => input.id === id));
  const nameOf = (input: { id: string; label: string }) => (input.label.trim() === "" ? input.id : input.label);
  const toggle = (id: string, on: boolean) =>
    update({ currentInputs: on ? [...element.currentInputs.filter((other) => other !== id), id] : element.currentInputs.filter((other) => other !== id) });
  const voltageOptions: SelectOption<string>[] = [
    { value: "", label: "None" },
    ...voltage.map((input) => ({ value: input.id, label: nameOf(input) })),
    ...(element.voltageInput !== null && !voltage.some((input) => input.id === element.voltageInput)
      ? [{ value: element.voltageInput, label: `An input this relay does not have (${element.voltageInput})` }]
      : []),
  ];
  const conversion = element.deltaCtConversion;
  const parts = context.parts;
  return (
    <>
      {context.device === "relay" && (
        <>
          <FieldGroup
            title="Current inputs the element measures"
            field="currentInputs"
            description="Several inputs are summed by the relay. Which CT feeds an input is drawn on the diagram."
          >
            {current.length === 0 && unknown.length === 0 && <NotEntered>The relay has no current input.</NotEntered>}
            {current.map((input) => (
              <CheckboxField
                key={input.id}
                label={nameOf(input)}
                testId={`current-input-${input.id}`}
                checked={element.currentInputs.includes(input.id)}
                onChange={(on) => toggle(input.id, on)}
              />
            ))}
            {unknown.map((id) => (
              <CheckboxField
                key={id}
                label={`An input this relay does not have (${id})`}
                checked
                onChange={() => toggle(id, false)}
                warning={diagnosticText("relay-input-unknown")}
              />
            ))}
          </FieldGroup>
          <FieldGroup title="Voltage input">
            <SelectField<string>
              label="Voltage input"
              field="voltageInput"
              value={element.voltageInput ?? ""}
              options={voltageOptions}
              onChange={(id) => update({ voltageInput: id === "" ? null : id })}
            />
          </FieldGroup>
        </>
      )}
      <FieldGroup title="Direction">
        <EnumField label="Direction" field="direction" value={element.direction} labels={DIRECTION_LABELS} onChange={(direction) => update({ direction })} />
      </FieldGroup>
      {context.device === "relay" && (
        <FieldGroup title="Conversion on delta-connected CTs" field="deltaCtConversion" description={basisInputStatement("delta-ct-conversion")}>
          <CheckboxField
            label="A conversion is entered"
            testId="delta-conversion-entered"
            checked={conversion !== null}
            disabled={parts === null}
            onChange={(entered) => update({ deltaCtConversion: entered && parts ? copyOf(parts.deltaCtConversion) : null })}
          />
          {conversion !== null && (
            <>
              <EngineNumber
                path="deltaCtConversion.factor"
                value={conversion.factor}
                onChange={(factor) => update({ deltaCtConversion: { ...conversion, factor } })}
              />
              <EngineNumber
                path="deltaCtConversion.angleDeg"
                value={conversion.angleDeg}
                onChange={(angleDeg) => update({ deltaCtConversion: { ...conversion, angleDeg } })}
              />
              <TextField
                label="Reference"
                field="deltaCtConversion.reference"
                value={conversion.reference}
                onChange={(reference) => update({ deltaCtConversion: { ...conversion, reference } })}
                hint="The page of the instruction manual the factor and the angle come from."
              />
            </>
          )}
        </FieldGroup>
      )}
    </>
  );
}

/** The time curve of a function that has one; `undefined` for a distance element. */
function curveOf(fn: ElementFunction): TimeCurve | null | undefined {
  return fn.type === "distance" ? undefined : fn.curve;
}

export function ElementEditor({
  element,
  onChange,
  context,
  focusPath,
  onCopyOverride,
}: {
  element: ProtectionElement;
  onChange(next: ProtectionElement): void;
  context: ElementContext;
  /** The field path the dialog was opened on, when it is a path of this element. */
  focusPath?: string;
  onCopyOverride(targetIds: readonly string[]): void;
}) {
  const update = (patch: Partial<ProtectionElement>) => onChange({ ...element, ...patch });
  const fn = element.function;
  const curve = curveOf(fn);
  const parts: FormPart[] = [
    {
      id: "settings",
      label: "Settings",
      paths: ["label", "enabled", "settingGroup", "function"],
      content: (
        <>
          <FieldGroup title="Element">
            <TextField
              label="Label"
              field="label"
              value={element.label}
              onChange={(label) => update({ label })}
              hint="As the relay names the element, for example 51-1. It is shown on the diagram and in the report."
            />
            <CheckboxField label="Enabled in the relay" field="enabled" checked={element.enabled} onChange={(enabled) => update({ enabled })} />
            <TextField
              label="Setting group"
              field="settingGroup"
              value={element.settingGroup}
              onChange={(settingGroup) => update({ settingGroup })}
              hint="Where the relay holds several groups of settings."
            />
          </FieldGroup>
          <FunctionFields element={element} update={update} context={context} />
        </>
      ),
    },
    ...(curve === undefined || fn.type === "distance"
      ? []
      : [
          {
            id: "curve",
            label: "Time curve",
            paths: ["function.curve", "pickupTolerance", "timeTolerance"],
            content: (
              <>
                <CurveFields
                  curve={curve}
                  onChange={(next) => update({ function: { ...fn, curve: next } })}
                  parts={context.parts}
                  preset={context.preset}
                />
                <ToleranceFields element={element} update={update} parts={context.parts} />
              </>
            ),
          },
        ]),
    {
      id: "inputs",
      label: context.device === "relay" ? "Inputs and direction" : "Direction",
      paths: ["currentInputs", "voltageInput", "direction", "deltaCtConversion"],
      content: <InputFields element={element} update={update} context={context} />,
    },
    {
      id: "simulations",
      label: "Simulation",
      paths: ["simulations"],
      content: <SimulationList element={element} update={update} context={context} />,
    },
    {
      id: "exclusion",
      label: "Exclusion",
      paths: ["exclusion"],
      content: <ExclusionFields element={element} update={update} context={context} />,
    },
    {
      id: "override",
      label: "User's determination",
      paths: ["elementOverride"],
      content: <OverrideFields element={element} update={update} context={context} onCopy={onCopyOverride} />,
    },
    {
      id: "notes",
      label: "Notes",
      paths: ["notes"],
      content: (
        <FieldGroup title="Notes of the user on this element">
          <TextArea label="Notes" field="notes" value={element.notes} onChange={(notes) => update({ notes })} rows={6} />
        </FieldGroup>
      ),
    },
  ];
  return (
    <FieldScopeProvider scope="element" kind={fn.type}>
      <FormParts parts={parts} label={`Parts of the element ${element.label}`} focusPath={focusPath} testId="element-part" />
    </FieldScopeProvider>
  );
}
