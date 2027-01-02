// The dialogs of the two devices that carry protective elements: the relay,
// with its inputs and elements, and the breaker, whose trip unit carries
// elements of its own.
//
// The inputs of a relay hold what the relay is programmed with. What is
// installed is entered on the CT or VT that the diagram wires to the input;
// the dialog shows both side by side and marks a ratio that differs. The
// comparison is the engine's (`engine.ratiosEqual`, rules, section 11.3).
import type { Edge, InputConfig, Node, Project, RelayInput } from "../../engine/bindings";
import { engineCatalog } from "../../model/reference";
import { diagnosticText, EngineNumber } from "../engineField";
import { copyOf, useEngineParts } from "../engineParts";
import { useRatiosEqual } from "../engineQueries";
import { CheckboxField, FieldGroup, SelectField, TextField, type SelectOption } from "../fields";
import { CT_CONNECTION_LABELS, NOMINAL_VOLTAGE_FORM_LABELS, VOLTAGE_BASIS_LABELS, VT_CONNECTION_LABELS } from "../labels";
import { formatNumberInput } from "../number";
import type { ComponentDialogProps } from "../registry";
import { ElementsPane } from "./elements/ElementsPane";
import { ComponentFrame, EnumField, NotEntered, OptionalEnumField, useComponentDraft } from "./frame";

type CurrentConfig = Extract<InputConfig, { type: "current" }>;
type VoltageConfig = Extract<InputConfig, { type: "voltage" }>;

/** The instrument transformers the diagram wires to an input of a relay. */
export function feedersOf(project: Project, relayId: string, inputId: string): Node[] {
  const isInput = (end: Edge["from"]) => end.node === relayId && end.port === inputId;
  const ids = project.edges
    .filter((edge) => edge.kind === "signal" && (isInput(edge.from) || isInput(edge.to)))
    .map((edge) => (isInput(edge.from) ? edge.to.node : edge.from.node));
  return project.nodes.filter((node) => ids.includes(node.id) && (node.component.type === "ct" || node.component.type === "vt"));
}

/** The quotient of two entered numbers, for the engine's comparison of ratios; `null` while one is not entered. */
function quotient(primary: number | null, secondary: number | null): number | null {
  return primary === null || secondary === null || secondary === 0 ? null : primary / secondary;
}

const shown = (value: number | null) => (value === null ? "not entered" : formatNumberInput(value));

/** Says whether a programmed ratio equals the installed one, as the engine compares them. */
function RatioMark({ programmed, installed, code }: { programmed: number | null; installed: number | null; code: "ct-ratio-mismatch" | "vt-ratio-mismatch" }) {
  const equal = useRatiosEqual(programmed, installed);
  if (equal === null) return <span className="ratio-mark ratio-unknown" data-testid="ratio-mark" data-state="unknown">Not compared: a value is not entered.</span>;
  return equal ? (
    <span className="ratio-mark ratio-equal" data-testid="ratio-mark" data-state="equal">
      Same ratio as programmed.
    </span>
  ) : (
    <span className="ratio-mark ratio-differs" data-testid="ratio-mark" data-state="differs" role="status">
      <span className="ratio-differs-sign" aria-hidden="true">
        ≠
      </span>{" "}
      {diagnosticText(code)}
    </span>
  );
}

function CurrentInputFields({ path, config, feeders, onChange }: { path: string; config: CurrentConfig; feeders: readonly Node[]; onChange(next: CurrentConfig): void }) {
  return (
    <div className="input-sides">
      <div className="input-side" data-testid="input-programmed">
        <h4 className="field-subtitle">Programmed in the relay</h4>
        <EngineNumber path={`${path}.ctPrimaryA`} value={config.ctPrimaryA} onChange={(ctPrimaryA) => onChange({ ...config, ctPrimaryA })} />
        <EngineNumber path={`${path}.ctSecondaryA`} value={config.ctSecondaryA} onChange={(ctSecondaryA) => onChange({ ...config, ctSecondaryA })} />
        <OptionalEnumField
          label="CT connection"
          field={`${path}.ctConnection`}
          value={config.ctConnection}
          labels={CT_CONNECTION_LABELS}
          onChange={(ctConnection) => onChange({ ...config, ctConnection })}
        />
        <EngineNumber path={`${path}.ratedCurrentA`} value={config.ratedCurrentA} onChange={(ratedCurrentA) => onChange({ ...config, ratedCurrentA })} />
        <EngineNumber path={`${path}.nominalCurrentA`} value={config.nominalCurrentA} onChange={(nominalCurrentA) => onChange({ ...config, nominalCurrentA })} />
      </div>
      <div className="input-side" data-testid="input-installed">
        <h4 className="field-subtitle">Installed, as entered on the CT</h4>
        {feeders.length === 0 && <NotEntered>No CT is wired to this input on the diagram.</NotEntered>}
        {feeders.map((feeder) =>
          feeder.component.type !== "ct" ? null : (
            <dl key={feeder.id} className="installed" data-testid={`installed-${feeder.id}`}>
              <dt>{feeder.name}</dt>
              <dd>
                {shown(feeder.component.primaryA)} / {shown(feeder.component.secondaryA)} A
                {feeder.component.connection === null ? ", connection not entered" : `, ${CT_CONNECTION_LABELS[feeder.component.connection].toLowerCase()}`}
              </dd>
              <dd>
                <RatioMark
                  programmed={quotient(config.ctPrimaryA, config.ctSecondaryA)}
                  installed={quotient(feeder.component.primaryA, feeder.component.secondaryA)}
                  code="ct-ratio-mismatch"
                />
              </dd>
            </dl>
          ),
        )}
      </div>
    </div>
  );
}

function VoltageInputFields({ path, config, feeders, onChange }: { path: string; config: VoltageConfig; feeders: readonly Node[]; onChange(next: VoltageConfig): void }) {
  return (
    <div className="input-sides">
      <div className="input-side" data-testid="input-programmed">
        <h4 className="field-subtitle">Programmed in the relay</h4>
        <EngineNumber path={`${path}.vtRatio`} value={config.vtRatio} onChange={(vtRatio) => onChange({ ...config, vtRatio })} />
        <OptionalEnumField
          label="VT connection"
          field={`${path}.vtConnection`}
          value={config.vtConnection}
          labels={VT_CONNECTION_LABELS}
          onChange={(vtConnection) => onChange({ ...config, vtConnection })}
        />
        <EngineNumber
          path={`${path}.nominalVoltage`}
          unit={config.nominalVoltageForm === "primaryKv" ? "kV" : "V"}
          value={config.nominalVoltage}
          onChange={(nominalVoltage) => onChange({ ...config, nominalVoltage })}
        />
        <EnumField
          label="Nominal voltage entered in"
          field={`${path}.nominalVoltageForm`}
          value={config.nominalVoltageForm}
          labels={NOMINAL_VOLTAGE_FORM_LABELS}
          onChange={(nominalVoltageForm) => onChange({ ...config, nominalVoltageForm })}
        />
        <OptionalEnumField
          label="Nominal voltage is"
          field={`${path}.nominalVoltageBasis`}
          value={config.nominalVoltageBasis}
          labels={VOLTAGE_BASIS_LABELS}
          onChange={(nominalVoltageBasis) => onChange({ ...config, nominalVoltageBasis })}
          hint="It has no default: select it where a setting refers to the nominal voltage."
        />
      </div>
      <div className="input-side" data-testid="input-installed">
        <h4 className="field-subtitle">Installed, as entered on the VT</h4>
        {feeders.length === 0 && <NotEntered>No VT is wired to this input on the diagram.</NotEntered>}
        {feeders.map((feeder) =>
          feeder.component.type !== "vt" ? null : (
            <dl key={feeder.id} className="installed" data-testid={`installed-${feeder.id}`}>
              <dt>{feeder.name}</dt>
              <dd>
                {shown(feeder.component.ratioPrimary)} / {shown(feeder.component.ratioSecondary)},{" "}
                {VT_CONNECTION_LABELS[feeder.component.connection].toLowerCase()}
              </dd>
              <dd>
                <RatioMark
                  programmed={config.vtRatio}
                  installed={quotient(feeder.component.ratioPrimary, feeder.component.ratioSecondary)}
                  code="vt-ratio-mismatch"
                />
              </dd>
            </dl>
          ),
        )}
      </div>
    </div>
  );
}

/** The next free id for an input: i, i2, i3 for current inputs; v, v2 for voltage inputs. */
export function nextInputId(inputs: readonly RelayInput[], type: InputConfig["type"]): string {
  const letter = type === "current" ? "i" : "v";
  const taken = new Set(inputs.map((input) => input.id));
  if (!taken.has(letter)) return letter;
  let number = 2;
  while (taken.has(`${letter}${number}`)) number++;
  return `${letter}${number}`;
}

export function RelayDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "relay");
  const parts = useEngineParts();
  const relay = draft.component;
  const catalogue = engineCatalog();
  const presets = catalogue?.presets ?? [];
  const preset = presets.find((entry) => entry.id === relay.preset) ?? null;
  const presetOptions: SelectOption<string>[] = [
    { value: "", label: "None" },
    ...presets.map((entry) => ({ value: entry.id, label: entry.label })),
    ...(relay.preset !== "" && preset === null ? [{ value: relay.preset, label: `${relay.preset} (as stored; not a preset of this version)` }] : []),
  ];
  const setInput = (index: number, next: RelayInput) => draft.update({ inputs: relay.inputs.map((input, at) => (at === index ? next : input)) });
  const addInput = (type: InputConfig["type"]) => {
    if (!parts) return;
    const id = nextInputId(relay.inputs, type);
    const config = copyOf(type === "current" ? parts.currentInput : parts.voltageInput);
    draft.update({ inputs: [...relay.inputs, { id, label: id.toUpperCase(), config }] });
  };
  /** Why an input cannot be removed, or `null` when it can. */
  const heldBy = (input: RelayInput): string | null => {
    if (feedersOf(props.project, props.node.id, input.id).length > 0) {
      return "A wire of the diagram ends on this input. Remove the wire first.";
    }
    const users = relay.elements.filter((element) => element.currentInputs.includes(input.id) || element.voltageInput === input.id);
    return users.length > 0 ? `Measured by ${users.map((element) => element.label || "an element").join(", ")}. Change the element first.` : null;
  };

  return (
    <ComponentFrame
      props={props}
      draft={draft}
      width={860}
      tabs={[
        {
          id: "inputs",
          label: "Inputs",
          content: (
            <div data-field="component.inputs">
              <p className="field-group-description">
                Each input is a terminal of the relay symbol. The CT or VT that feeds it is wired to it on the diagram; the ratio the relay is
                programmed with is entered here and compared with the installed one.
              </p>
              {relay.inputs.map((input, index) => {
                const path = `component.inputs[${index}]`;
                const feeders = feedersOf(props.project, props.node.id, input.id);
                const held = heldBy(input);
                return (
                  <FieldGroup
                    key={input.id}
                    title={`${input.config.type === "current" ? "Current input" : "Voltage input"} ${input.label || input.id}`}
                    field={path}
                  >
                    <TextField
                      label="Name of the input"
                      field={`${path}.label`}
                      value={input.label}
                      onChange={(label) => setInput(index, { ...input, label })}
                      hint="As the relay names it, for example IA-IC or VY. Shown at the terminal on the diagram."
                    />
                    {input.config.type === "current" ? (
                      <CurrentInputFields
                        path={`${path}.config`}
                        config={input.config}
                        feeders={feeders}
                        onChange={(config) => setInput(index, { ...input, config: { ...config, type: "current" } })}
                      />
                    ) : (
                      <VoltageInputFields
                        path={`${path}.config`}
                        config={input.config}
                        feeders={feeders}
                        onChange={(config) => setInput(index, { ...input, config: { ...config, type: "voltage" } })}
                      />
                    )}
                    <div>
                      <button
                        type="button"
                        className="btn btn-small"
                        data-testid={`input-remove-${input.id}`}
                        disabled={held !== null}
                        onClick={() => draft.update({ inputs: relay.inputs.filter((other) => other.id !== input.id) })}
                      >
                        Remove this input
                      </button>
                      {held !== null && <span className="field-hint"> {held}</span>}
                    </div>
                  </FieldGroup>
                );
              })}
              <div className="input-add">
                <button type="button" className="btn btn-small" data-testid="input-add-current" disabled={parts === null} onClick={() => addInput("current")}>
                  Add a current input
                </button>
                <button type="button" className="btn btn-small" data-testid="input-add-voltage" disabled={parts === null} onClick={() => addInput("voltage")}>
                  Add a voltage input
                </button>
              </div>
            </div>
          ),
        },
        {
          id: "elements",
          label: "Elements",
          content: (
            <ElementsPane
              device="relay"
              node={props.node}
              project={props.project}
              elements={relay.elements}
              onChange={(elements) => draft.update({ elements })}
              inputs={relay.inputs}
              preset={preset}
              focus={props.focus}
            />
          ),
        },
      ]}
    >
      <FieldGroup title="Relay">
        <TextField label="Manufacturer" field="component.manufacturer" value={relay.manufacturer} onChange={(manufacturer) => draft.update({ manufacturer })} />
        <TextField label="Model" field="component.model" value={relay.model} onChange={(model) => draft.update({ model })} />
        <SelectField<string>
          label="Preset"
          field="component.preset"
          value={relay.preset}
          options={presetOptions}
          onChange={(id) => draft.update({ preset: id })}
          hint={
            preset === null
              ? "A preset fills in the units of the settings, the form of the offset and the restraint characteristic of elements added to this relay."
              : `${preset.family}. ${preset.note}${preset.verified ? "" : " The preset is not verified."}`
          }
        />
        <TextField
          label="Responsible entity"
          field="component.responsibleEntity"
          value={relay.responsibleEntity}
          onChange={(responsibleEntity) => draft.update({ responsibleEntity })}
          hint="Where it is not the entity of the project."
        />
      </FieldGroup>
      <FieldGroup title="Settings record">
        <TextField
          label="Reference"
          field="component.settingsReference"
          value={relay.settingsReference}
          onChange={(settingsReference) => draft.update({ settingsReference })}
          hint="The document the settings were taken from."
        />
        <TextField label="File" field="component.settingsFile" value={relay.settingsFile} onChange={(settingsFile) => draft.update({ settingsFile })} />
        <TextField label="Revision" field="component.settingsRevision" value={relay.settingsRevision} onChange={(settingsRevision) => draft.update({ settingsRevision })} />
        <TextField label="Date" field="component.settingsDate" value={relay.settingsDate} onChange={(settingsDate) => draft.update({ settingsDate })} />
      </FieldGroup>
      <FieldGroup title="Base values of the relay" description="For settings entered in per unit or in percent of a base.">
        <EngineNumber path="component.baseMva" value={relay.baseMva} onChange={(baseMva) => draft.update({ baseMva })} />
        <EngineNumber path="component.baseKv" value={relay.baseKv} onChange={(baseKv) => draft.update({ baseKv })} />
        <EngineNumber path="component.baseCurrentA" value={relay.baseCurrentA} onChange={(baseCurrentA) => draft.update({ baseCurrentA })} />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function BreakerDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "breaker");
  const parts = useEngineParts();
  const breaker = draft.component;
  const unit = breaker.tripUnit;
  const exclusion8 = engineCatalog()?.exclusions.find((entry) => !entry.claimable) ?? null;
  return (
    <ComponentFrame
      props={props}
      draft={draft}
      width={unit === null ? 560 : 860}
      tabs={[
        {
          id: "tripUnit",
          label: "Trip unit",
          content: (
            <FieldGroup
              title="Trip unit"
              field="component.tripUnit"
              description="A low-voltage breaker with a trip unit of its own is a protective device: its long-time, short-time and instantaneous stages are entered as elements."
            >
              <CheckboxField
                label="The breaker has a trip unit"
                testId="trip-unit-entered"
                checked={unit !== null}
                disabled={parts === null}
                onChange={(entered) => draft.update({ tripUnit: entered && parts ? copyOf(parts.tripUnit) : null })}
              />
              {unit !== null && (
                <>
                  <TextField
                    label="Manufacturer"
                    field="component.tripUnit.manufacturer"
                    value={unit.manufacturer}
                    onChange={(manufacturer) => draft.update({ tripUnit: { ...unit, manufacturer } })}
                  />
                  <TextField label="Model" field="component.tripUnit.model" value={unit.model} onChange={(model) => draft.update({ tripUnit: { ...unit, model } })} />
                  <TextField
                    label="Settings reference"
                    field="component.tripUnit.settingsReference"
                    value={unit.settingsReference}
                    onChange={(settingsReference) => draft.update({ tripUnit: { ...unit, settingsReference } })}
                    hint="The document the settings were taken from."
                  />
                  <TextField
                    label="Date of the settings"
                    field="component.tripUnit.settingsDate"
                    value={unit.settingsDate}
                    onChange={(settingsDate) => draft.update({ tripUnit: { ...unit, settingsDate } })}
                  />
                  <EngineNumber path="component.tripUnit.sensorA" value={unit.sensorA} onChange={(sensorA) => draft.update({ tripUnit: { ...unit, sensorA } })} />
                  <EngineNumber path="component.tripUnit.plugA" value={unit.plugA} onChange={(plugA) => draft.update({ tripUnit: { ...unit, plugA } })} />
                  <EngineNumber
                    path="component.tripUnit.longTimePickupA"
                    value={unit.longTimePickupA}
                    onChange={(longTimePickupA) => draft.update({ tripUnit: { ...unit, longTimePickupA } })}
                  />
                  <CheckboxField
                    label="The trip unit has no adjustable settings"
                    field="component.tripUnit.nonAdjustable"
                    checked={unit.nonAdjustable}
                    onChange={(nonAdjustable) => draft.update({ tripUnit: { ...unit, nonAdjustable } })}
                    hint={exclusion8 ? `Exclusion ${exclusion8.number} of Attachment 1: ${exclusion8.text}` : undefined}
                  />
                </>
              )}
            </FieldGroup>
          ),
        },
        ...(unit === null
          ? []
          : [
              {
                id: "elements",
                label: "Elements",
                content: (
                  <ElementsPane
                    device="tripUnit"
                    node={props.node}
                    project={props.project}
                    elements={unit.elements}
                    onChange={(elements) => draft.update({ tripUnit: { ...unit, elements } })}
                    inputs={[]}
                    preset={null}
                    focus={props.focus}
                  />
                ),
              },
            ]),
      ]}
    >
      <FieldGroup title="Breaker">
        <CheckboxField
          label="Normally open"
          field="component.normallyOpen"
          checked={breaker.normallyOpen}
          onChange={(normallyOpen) => draft.update({ normallyOpen })}
          hint="An open breaker connects nothing: what lies behind it is not part of the study."
        />
      </FieldGroup>
    </ComponentFrame>
  );
}
