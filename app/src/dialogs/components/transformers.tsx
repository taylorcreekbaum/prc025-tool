// The dialogs of the two-winding and the three-winding transformer: role and
// ratings, tap changers, impedance, and what a unit auxiliary transformer
// adds (the measured load and the units it serves).
//
// The role has no default: the engine asks the user for it. The way the
// resistance of an impedance entered as Z only is obtained is the user's
// selection too; the list shows the engine's statement about it.
import type { DetcEntry, ImpedanceData, ImpedanceEntry, Ltc, Node, ResistanceAssumption, UatMeasurement, WindingPort } from "../../engine/bindings";
import { portsOf, TRANSFORMER_ROLE_LABELS } from "../../model/catalog";
import { fieldSpec } from "../../model/reference";
import { basisInputStatement, EngineNumber } from "../engineField";
import { copyOf, useEngineParts, type EngineParts } from "../engineParts";
import { CheckboxField, FieldGroup, FieldTable, SelectField, TextField, type SelectOption } from "../fields";
import { COOLING_CLASS_LABELS, WINDING_LABELS } from "../labels";
import type { ComponentDialogProps } from "../registry";
import { ComponentFrame, NotEntered, OptionalEnumField, useComponentDraft } from "./frame";

const ENTRY_LABELS: Record<ImpedanceEntry["type"], string> = {
  zOnly: "Impedance only",
  zAndXOverR: "Impedance and X/R ratio",
  rAndX: "Resistance and reactance",
};

const RESISTANCE_LABELS: Record<ResistanceAssumption["type"], string> = {
  typicalXOverR: "Typical X/R ratio for the rating",
  pureReactance: "None: the impedance is taken as reactance",
};

/** The windings of a transformer: the power terminals of its symbol that name a winding. */
function windingsOf(node: Node): WindingPort[] {
  const known = new Set<string>(Object.keys(WINDING_LABELS));
  return portsOf(node.component)
    .filter((port) => port.kind === "power" && known.has(port.id))
    .map((port) => port.id as WindingPort);
}

/** One impedance of a transformer: its base and the form it is entered in. `path` is the path of the impedance. */
function ImpedanceFields({
  path,
  title,
  value,
  onChange,
  parts,
}: {
  path: string;
  title: string;
  value: ImpedanceData;
  onChange(next: ImpedanceData): void;
  parts: EngineParts | null;
}) {
  const entry = value.entry;
  const setEntry = (next: ImpedanceEntry) => onChange({ ...value, entry: next });
  const changeForm = (type: ImpedanceEntry["type"]) => {
    if (!parts || type === entry.type) return;
    const next = copyOf(parts.impedanceEntry[type]);
    // The impedance itself is the same number in both forms that have it.
    if ("zPercent" in next && "zPercent" in entry) next.zPercent = entry.zPercent;
    setEntry(next);
  };
  const resistanceOptions: SelectOption<ResistanceAssumption["type"] | "">[] = [
    { value: "", label: "Not selected" },
    { value: "typicalXOverR", label: RESISTANCE_LABELS.typicalXOverR },
    { value: "pureReactance", label: RESISTANCE_LABELS.pureReactance },
  ];
  return (
    <FieldGroup title={title} field={path}>
      <EngineNumber path={`${path}.baseMva`} value={value.baseMva} onChange={(baseMva) => onChange({ ...value, baseMva })} />
      <SelectField<ImpedanceEntry["type"]>
        label="Entered as"
        field={`${path}.entry.type`}
        value={entry.type}
        options={(Object.keys(ENTRY_LABELS) as ImpedanceEntry["type"][]).map((type) => ({ value: type, label: ENTRY_LABELS[type] }))}
        onChange={changeForm}
        disabled={parts === null}
      />
      {entry.type === "rAndX" && (
        <>
          <EngineNumber path={`${path}.entry.rPercent`} value={entry.rPercent} onChange={(rPercent) => setEntry({ ...entry, rPercent })} />
          <EngineNumber path={`${path}.entry.xPercent`} value={entry.xPercent} onChange={(xPercent) => setEntry({ ...entry, xPercent })} />
        </>
      )}
      {entry.type === "zAndXOverR" && (
        <>
          <EngineNumber path={`${path}.entry.zPercent`} value={entry.zPercent} onChange={(zPercent) => setEntry({ ...entry, zPercent })} />
          <EngineNumber path={`${path}.entry.xOverR`} value={entry.xOverR} onChange={(xOverR) => setEntry({ ...entry, xOverR })} />
        </>
      )}
      {entry.type === "zOnly" && (
        <>
          <EngineNumber path={`${path}.entry.zPercent`} value={entry.zPercent} onChange={(zPercent) => setEntry({ ...entry, zPercent })} />
          <SelectField<ResistanceAssumption["type"] | "">
            label="Resistance"
            field={`${path}.entry.resistance`}
            value={entry.resistance?.type ?? ""}
            options={resistanceOptions}
            disabled={parts === null}
            onChange={(type) => {
              if (!parts) return;
              const resistance: ResistanceAssumption | null =
                type === "" ? null : type === "typicalXOverR" ? copyOf(parts.typicalXOverR) : { type: "pureReactance" };
              setEntry({ ...entry, resistance });
            }}
            hint={basisInputStatement("impedance-resistance")}
          />
          {entry.resistance?.type === "typicalXOverR" && (
            <OptionalEnumField
              label="Cooling class"
              field={`${path}.entry.resistance.coolingClass`}
              value={entry.resistance.coolingClass}
              labels={COOLING_CLASS_LABELS}
              onChange={(coolingClass) => setEntry({ ...entry, resistance: { type: "typicalXOverR", coolingClass } })}
              hint="The class whose rating the impedance base belongs to."
            />
          )}
        </>
      )}
    </FieldGroup>
  );
}

/** The two tap changers of a transformer. */
function TapFields({
  windings,
  detc,
  ltc,
  onDetc,
  onLtc,
  parts,
}: {
  windings: readonly WindingPort[];
  detc: DetcEntry | null;
  ltc: Ltc | null;
  onDetc(next: DetcEntry | null): void;
  onLtc(next: Ltc | null): void;
  parts: EngineParts | null;
}) {
  // One list says whether a tap changer is fitted and on which winding, so that no winding is assumed.
  const detcValue = detc === null ? "" : detc.type === "notFitted" ? "notFitted" : detc.winding;
  const detcOptions: SelectOption<string>[] = [
    { value: "", label: "Not stated" },
    { value: "notFitted", label: "Not fitted" },
    ...windings.map((winding) => ({ value: winding, label: `Fitted on the ${WINDING_LABELS[winding].toLowerCase()}` })),
  ];
  const ltcOptions: SelectOption<string>[] = [
    { value: "", label: "None entered" },
    ...windings.map((winding) => ({ value: winding, label: `On the ${WINDING_LABELS[winding].toLowerCase()}` })),
  ];
  return (
    <>
      <FieldGroup title="Tap changer for de-energized operation (DETC)" field="component.detc">
        <SelectField<string>
          label="Tap changer"
          field="component.detc.type"
          value={detcValue}
          options={detcOptions}
          disabled={parts === null}
          onChange={(next) => {
            if (!parts) return;
            if (next === "") onDetc(null);
            else if (next === "notFitted") onDetc({ type: "notFitted" });
            else onDetc({ ...(detc?.type === "fitted" ? detc : copyOf(parts.detcFitted)), winding: next as WindingPort });
          }}
        />
        {detc?.type === "fitted" && (
          <>
            <EngineNumber path="component.detc.inServiceKv" value={detc.inServiceKv} onChange={(inServiceKv) => onDetc({ ...detc, inServiceKv })} />
            <TextField
              label="Tap position"
              field="component.detc.positionLabel"
              value={detc.positionLabel}
              onChange={(positionLabel) => onDetc({ ...detc, positionLabel })}
              hint="As it is marked on the transformer."
            />
            <TextField
              label="Evidence"
              field="component.detc.evidenceReference"
              value={detc.evidenceReference}
              onChange={(evidenceReference) => onDetc({ ...detc, evidenceReference })}
              hint="The record that shows the tap in service."
            />
            <TextField label="Date of the evidence" field="component.detc.evidenceDate" value={detc.evidenceDate} onChange={(evidenceDate) => onDetc({ ...detc, evidenceDate })} />
          </>
        )}
      </FieldGroup>
      <FieldGroup title="Load tap changer (LTC)" field="component.ltc">
        <SelectField<string>
          label="Tap changer"
          field="component.ltc.winding"
          value={ltc?.winding ?? ""}
          options={ltcOptions}
          disabled={parts === null}
          onChange={(next) => {
            if (!parts) return;
            onLtc(next === "" ? null : { ...(ltc ?? copyOf(parts.ltc)), winding: next as WindingPort });
          }}
        />
        {ltc !== null && (
          <>
            <EngineNumber path="component.ltc.minKv" value={ltc.minKv} onChange={(minKv) => onLtc({ ...ltc, minKv })} />
            <EngineNumber path="component.ltc.maxKv" value={ltc.maxKv} onChange={(maxKv) => onLtc({ ...ltc, maxKv })} />
          </>
        )}
      </FieldGroup>
    </>
  );
}

/** What a unit auxiliary transformer adds: the measured load and the generating units it serves. */
function UatFields({
  project,
  measurement,
  associatedUnits,
  onMeasurement,
  onUnits,
  parts,
}: {
  project: ComponentDialogProps["project"];
  measurement: UatMeasurement | null;
  associatedUnits: readonly string[];
  onMeasurement(next: UatMeasurement | null): void;
  onUnits(next: string[]): void;
  parts: EngineParts | null;
}) {
  // A generating unit is a synchronous unit or an asynchronous resource (rules, section 1.3).
  const units = project.nodes.filter((node) => node.component.type === "syncGenerator" || node.component.type === "asyncResource");
  const gone = associatedUnits.filter((id) => !units.some((unit) => unit.id === id));
  const toggle = (id: string, on: boolean) => onUnits(on ? [...associatedUnits.filter((other) => other !== id), id] : associatedUnits.filter((other) => other !== id));
  return (
    <>
      <FieldGroup
        title="Generating units this transformer serves"
        field="component.associatedUnits"
        description="The units whose auxiliaries the transformer supplies."
      >
        {units.length === 0 && gone.length === 0 && <NotEntered>The diagram has no generating unit yet.</NotEntered>}
        {units.map((unit) => (
          <CheckboxField
            key={unit.id}
            label={unit.name}
            testId={`associated-unit-${unit.id}`}
            checked={associatedUnits.includes(unit.id)}
            onChange={(on) => toggle(unit.id, on)}
          />
        ))}
        {gone.map((id) => (
          <CheckboxField
            key={id}
            label={`A unit that is no longer on the diagram (${id})`}
            checked
            onChange={() => toggle(id, false)}
            warning="Untick to remove it from the list."
          />
        ))}
      </FieldGroup>
      <FieldGroup
        title="Measured load"
        field="component.uatMeasurement"
        description="A measurement of the current of the transformer with the units in operation, for the option that rests on a measured current."
      >
        <CheckboxField
          label="A measurement is entered"
          testId="uat-measurement-entered"
          checked={measurement !== null}
          disabled={parts === null}
          onChange={(entered) => onMeasurement(entered && parts ? copyOf(parts.uatMeasurement) : null)}
        />
        {measurement !== null && (
          <>
            <EngineNumber path="component.uatMeasurement.currentA" value={measurement.currentA} onChange={(currentA) => onMeasurement({ ...measurement, currentA })} />
            <EngineNumber path="component.uatMeasurement.busKv" value={measurement.busKv} onChange={(busKv) => onMeasurement({ ...measurement, busKv })} />
            <EngineNumber
              path="component.uatMeasurement.generatorMw"
              value={measurement.generatorMw}
              onChange={(generatorMw) => onMeasurement({ ...measurement, generatorMw })}
            />
            <TextField
              label="Reference"
              field="component.uatMeasurement.reference"
              value={measurement.reference}
              onChange={(reference) => onMeasurement({ ...measurement, reference })}
              hint="The record of the measurement."
            />
            <TextField label="Date" field="component.uatMeasurement.date" value={measurement.date} onChange={(date) => onMeasurement({ ...measurement, date })} />
          </>
        )}
      </FieldGroup>
    </>
  );
}

/** The hint under the role: what the engine says about the roles it lists in the basis record. */
function roleHint(role: string | null): string | undefined {
  if (role === "uat") return basisInputStatement("transformer-role-uat");
  if (role === "other") return basisInputStatement("transformer-role-other");
  if (role === null) return "The role decides how the transformer is read. It has no default: select it.";
  return undefined;
}

export function Transformer2WDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "transformer2W");
  const parts = useEngineParts();
  const transformer = draft.component;
  const showUat = transformer.role === "uat" || transformer.uatMeasurement !== null || transformer.associatedUnits.length > 0;
  return (
    <ComponentFrame
      props={props}
      draft={draft}
      width={560}
      tabs={[
        {
          id: "taps",
          label: "Taps",
          content: (
            <TapFields
              windings={windingsOf(props.node)}
              detc={transformer.detc}
              ltc={transformer.ltc}
              onDetc={(detc) => draft.update({ detc })}
              onLtc={(ltc) => draft.update({ ltc })}
              parts={parts}
            />
          ),
        },
        {
          id: "impedance",
          label: "Impedance",
          content: (
            <ImpedanceFields
              path="component.impedance"
              title="Impedance"
              value={transformer.impedance}
              onChange={(impedance) => draft.update({ impedance })}
              parts={parts}
            />
          ),
        },
        ...(showUat
          ? [
              {
                id: "uat",
                label: "Unit auxiliary",
                content: (
                  <UatFields
                    project={props.project}
                    measurement={transformer.uatMeasurement}
                    associatedUnits={transformer.associatedUnits}
                    onMeasurement={(uatMeasurement) => draft.update({ uatMeasurement })}
                    onUnits={(associatedUnits) => draft.update({ associatedUnits })}
                    parts={parts}
                  />
                ),
              },
            ]
          : []),
      ]}
    >
      <FieldGroup title="Transformer">
        <OptionalEnumField
          label="Role"
          field="component.role"
          value={transformer.role}
          labels={TRANSFORMER_ROLE_LABELS}
          onChange={(role) => draft.update({ role })}
          hint={roleHint(transformer.role)}
        />
        <EngineNumber path="component.maxMva" value={transformer.maxMva} onChange={(maxMva) => draft.update({ maxMva })} />
        <EngineNumber path="component.hvKv" value={transformer.hvKv} onChange={(hvKv) => draft.update({ hvKv })} />
        <EngineNumber path="component.lvKv" value={transformer.lvKv} onChange={(lvKv) => draft.update({ lvKv })} />
        <TextField
          label="Vector group"
          field="component.vectorGroup"
          value={transformer.vectorGroup}
          onChange={(vectorGroup) => draft.update({ vectorGroup })}
          hint="For the record, for example YNd1."
        />
      </FieldGroup>
    </ComponentFrame>
  );
}

const WINDINGS_3W = ["w1", "w2", "w3"] as const;
const PAIRS_3W = [
  { key: "z12", title: "Impedance between windings 1 and 2" },
  { key: "z13", title: "Impedance between windings 1 and 3" },
  { key: "z23", title: "Impedance between windings 2 and 3" },
] as const;

export function Transformer3WDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "transformer3W");
  const parts = useEngineParts();
  const transformer = draft.component;
  const showUat = transformer.role === "uat" || transformer.uatMeasurement !== null || transformer.associatedUnits.length > 0;
  /** The heading of a column of the table of windings: the engine's label of the value and its unit. */
  const heading = (path: string) => {
    const spec = fieldSpec("node", "transformer3W", path);
    return spec === null ? path : spec.unit === "" ? spec.label : `${spec.label} (${spec.unit})`;
  };
  return (
    <ComponentFrame
      props={props}
      draft={draft}
      width={600}
      tabs={[
        {
          id: "taps",
          label: "Taps",
          content: (
            <TapFields
              windings={windingsOf(props.node)}
              detc={transformer.detc}
              ltc={transformer.ltc}
              onDetc={(detc) => draft.update({ detc })}
              onLtc={(ltc) => draft.update({ ltc })}
              parts={parts}
            />
          ),
        },
        {
          id: "impedance",
          label: "Impedance",
          content: (
            <>
              {PAIRS_3W.map((pair) => (
                <ImpedanceFields
                  key={pair.key}
                  path={`component.${pair.key}`}
                  title={pair.title}
                  value={transformer[pair.key]}
                  onChange={(impedance) => draft.update({ [pair.key]: impedance })}
                  parts={parts}
                />
              ))}
            </>
          ),
        },
        ...(showUat
          ? [
              {
                id: "uat",
                label: "Unit auxiliary",
                content: (
                  <UatFields
                    project={props.project}
                    measurement={transformer.uatMeasurement}
                    associatedUnits={transformer.associatedUnits}
                    onMeasurement={(uatMeasurement) => draft.update({ uatMeasurement })}
                    onUnits={(associatedUnits) => draft.update({ associatedUnits })}
                    parts={parts}
                  />
                ),
              },
            ]
          : []),
      ]}
    >
      <FieldGroup title="Transformer">
        <OptionalEnumField
          label="Role"
          field="component.role"
          value={transformer.role}
          labels={TRANSFORMER_ROLE_LABELS}
          onChange={(role) => draft.update({ role })}
          hint={roleHint(transformer.role)}
        />
        <TextField
          label="Vector group"
          field="component.vectorGroup"
          value={transformer.vectorGroup}
          onChange={(vectorGroup) => draft.update({ vectorGroup })}
          hint="For the record, for example YNyn0d1."
        />
      </FieldGroup>
      <FieldGroup title="Windings">
        <FieldTable caption="Ratings of the three windings" columns={["", heading("component.w1.ratedKv"), heading("component.w1.maxMva")]}>
          {WINDINGS_3W.map((winding) => (
            <tr key={winding}>
              <th scope="row">{WINDING_LABELS[winding]}</th>
              <td>
                <EngineNumber
                  bare
                  path={`component.${winding}.ratedKv`}
                  label={`${WINDING_LABELS[winding]}: rated voltage`}
                  value={transformer[winding].ratedKv}
                  onChange={(ratedKv) => draft.update({ [winding]: { ...transformer[winding], ratedKv } })}
                />
              </td>
              <td>
                <EngineNumber
                  bare
                  path={`component.${winding}.maxMva`}
                  label={`${WINDING_LABELS[winding]}: maximum nameplate rating`}
                  value={transformer[winding].maxMva}
                  onChange={(maxMva) => draft.update({ [winding]: { ...transformer[winding], maxMva } })}
                />
              </td>
            </tr>
          ))}
        </FieldTable>
      </FieldGroup>
    </ComponentFrame>
  );
}
