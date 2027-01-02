// What the user states about an element beside its settings: a claimed
// exclusion of Attachment 1 (rules, section 15), a determination of the
// user that replaces the tool's (section 16.4), and simulation results
// (section 8.7).
//
// The texts of the exclusions, the options of Table 1 and the notice on an
// override are the engine's (its catalogue). The dialog decides nothing
// about them: it stores what the user states, and the engine checks it.
import { useState } from "react";
import type {
  ElementOverride,
  ExclusionId,
  OverrideKind,
  ProtectionElement,
  StatementType,
} from "../../../engine/bindings";
import { engineCatalog, templateOf } from "../../../model/reference";
import { diagnosticText, EngineNumber } from "../../engineField";
import { copyOf } from "../../engineParts";
import { CheckboxField, FieldGroup, SelectField, TextArea, TextField, type SelectOption } from "../../fields";
import { APPLICATION_LABELS, OVERRIDE_KIND_LABELS, STATEMENT_LABELS } from "../../labels";
import { NotEntered, OptionalEnumField, SimulationFields } from "../frame";
import { elementName, elementsOfNode, type ElementContext } from "./context";

interface PartProps {
  element: ProtectionElement;
  update(patch: Partial<ProtectionElement>): void;
  context: ElementContext;
}

// --- exclusion ------------------------------------------------------------------

/** The exclusion whose claim names another element: Exclusion 3 (rules, section 15). */
const EXCLUSION_WITH_SUPERVISED_ELEMENT: ExclusionId = "e3";

export function ExclusionFields({ element, update, context }: PartProps) {
  const catalogue = engineCatalog();
  const claim = element.exclusion;
  const info = catalogue?.exclusions.find((entry) => entry.id === claim?.exclusion) ?? null;
  const options: SelectOption<ExclusionId | "">[] = [
    { value: "", label: "No exclusion is claimed" },
    ...(catalogue?.exclusions ?? [])
      // One that cannot be claimed on an element is listed only while a stored claim names it.
      .filter((entry) => entry.claimable || entry.id === claim?.exclusion)
      .map((entry) => ({ value: entry.id, label: `Exclusion ${entry.number}` })),
  ];
  // Every distance element of the project can be named; the engine checks that it is fed from the same CTs.
  const distanceElements = context.project.nodes.flatMap((node) =>
    (node.id === context.node.id ? context.elements : elementsOfNode(node))
      .filter((other) => other.function.type === "distance" && other.id !== element.id)
      .map((other) => ({ value: other.id, label: `${node.name} ${elementName(other)}` })),
  );
  const supervised = claim?.supervisedElement ?? null;
  const supervisedOptions: SelectOption<string>[] = [
    { value: "", label: "Not selected" },
    ...distanceElements,
    ...(supervised !== null && !distanceElements.some((option) => option.value === supervised)
      ? [{ value: supervised, label: `An element that is no distance element of this project (${supervised})` }]
      : []),
  ];
  return (
    <FieldGroup
      title="Exclusion of Attachment 1"
      field="exclusion"
      description="An element that one of the exclusions of PRC-025-2, Attachment 1 applies to is claimed here, with what the claim rests on."
    >
      <SelectField<ExclusionId | "">
        label="Claimed"
        field="exclusion.exclusion"
        value={claim?.exclusion ?? ""}
        options={options}
        disabled={context.parts === null}
        onChange={(id) => {
          if (!context.parts) return;
          update({ exclusion: id === "" ? null : { ...(claim ?? copyOf(context.parts.exclusion)), exclusion: id } });
        }}
      />
      {claim !== null && (
        <>
          {info && (
            <blockquote className="quoted-text" data-testid="exclusion-text">
              {info.text}
            </blockquote>
          )}
          {info && !info.claimable && <p className="field-warning">{diagnosticText("exclusion-8-not-claimable")}</p>}
          {info && !info.checkedByEngine && <p className="field-group-description">{diagnosticText("exclusion-not-verified")}</p>}
          <TextArea
            label="Justification"
            field="exclusion.justification"
            value={claim.justification}
            onChange={(justification) => update({ exclusion: { ...claim, justification } })}
            hint="Why the exclusion applies to this element. The tool requires it and does not judge it."
          />
          <TextField
            label="Evidence"
            field="exclusion.evidenceReference"
            value={claim.evidenceReference}
            onChange={(evidenceReference) => update({ exclusion: { ...claim, evidenceReference } })}
            hint="The document that shows it: a logic diagram, a settings record."
          />
          {(claim.exclusion === EXCLUSION_WITH_SUPERVISED_ELEMENT || supervised !== null) && (
            <SelectField<string>
              label="Supervised distance element"
              field="exclusion.supervisedElement"
              value={supervised ?? ""}
              options={supervisedOptions}
              onChange={(id) => update({ exclusion: { ...claim, supervisedElement: id === "" ? null : id } })}
              hint="The distance element this element supervises."
            />
          )}
        </>
      )}
    </FieldGroup>
  );
}

// --- the user's determination -----------------------------------------------------

/** The fields of a record that are not text: what makes it more than an election when one of them is entered. */
function onlyOptionEntered(record: ElementOverride): boolean {
  return (
    record.kind === "calculation" &&
    record.option !== null &&
    record.application === null &&
    record.unitsBehind === null &&
    record.load === null &&
    record.voltageKv === null &&
    record.statementType === null
  );
}

/**
 * Whether the record is an election among the options Table 1 offers for
 * the element (rules, section 16.4): it names an option and nothing else,
 * and the engine treated the stored record with that option as an election
 * (an elected option, and no override result). Until the engine has said
 * so, a record is not taken for an election and carries the notice.
 */
export function isElection(record: ElementOverride, context: ElementContext, elementId: string): boolean {
  if (!onlyOptionEntered(record)) return false;
  const result = context.resultOf(elementId);
  return result !== null && result.overrideResult === null && result.electedOption === record.option;
}

/** The options an override may name for an element: those of its family in the engine's catalogue. */
export function familyOptionsOf(element: ProtectionElement): string[] {
  const catalogue = engineCatalog();
  const code = templateOf(element.function)?.id;
  if (!catalogue || code === undefined) return [];
  const family = catalogue.families.find((entry) => entry.elementTypes.some((type) => type === code));
  if (!family) return [];
  const restricted = family.restrictedOptions.filter((entry) => entry.elementTypes.some((type) => type === code)).map((entry) => entry.option);
  const known = catalogue.options.map((option) => option.id);
  // In the order of Table 1, as the catalogue lists the options.
  return [...family.options, ...restricted].sort((a, b) => known.indexOf(a) - known.indexOf(b));
}

/**
 * The record of a determination when its kind is selected. A new record
 * carries who made it and when from the project information, to be changed
 * where it differs. On a change of kind the texts are kept and every field
 * of the other kinds is emptied: the engine refuses a field that does not
 * belong to the kind (rules, section 16.4).
 */
export function overrideOfKind(
  empty: ElementOverride,
  kind: OverrideKind,
  previous: ElementOverride | null,
  info: { preparedBy: { name: string }; studyDate: string },
): ElementOverride {
  return {
    ...copyOf(empty),
    kind,
    reason: previous?.reason ?? "",
    reference: previous?.reference ?? "",
    by: previous?.by ?? info.preparedBy.name,
    date: previous?.date ?? info.studyDate,
  };
}

export function OverrideFields({
  element,
  update,
  context,
  onCopy,
}: PartProps & {
  /** Copy the record to other elements of the device. */
  onCopy(targetIds: readonly string[]): void;
}) {
  const catalogue = engineCatalog();
  const record = element.elementOverride;
  const [copyTo, setCopyTo] = useState<readonly string[]>([]);
  const set = (patch: Partial<ElementOverride>) => record && update({ elementOverride: { ...record, ...patch } });
  const kindOptions: SelectOption<OverrideKind | "">[] = [
    { value: "", label: "None: the tool determines" },
    ...(Object.keys(OVERRIDE_KIND_LABELS) as OverrideKind[]).map((kind) => ({ value: kind, label: OVERRIDE_KIND_LABELS[kind] })),
  ];
  const changeKind = (kind: OverrideKind | "") => {
    if (!context.parts) return;
    update({ elementOverride: kind === "" ? null : overrideOfKind(context.parts.elementOverride, kind, record, context.project.info) });
  };
  const options = familyOptionsOf(element);
  const optionChoices: SelectOption<string>[] = [
    { value: "", label: "Not selected" },
    ...options.map((id) => ({ value: id, label: `Option ${id}` })),
    ...(record?.option != null && !options.includes(record.option) ? [{ value: record.option, label: `Option ${record.option} (as stored)` }] : []),
  ];
  const optionInfo = catalogue?.options.find((option) => option.id === record?.option) ?? null;
  const applicationText = catalogue?.options.find((option) => option.application === record?.application)?.applicationText;
  const units = context.project.nodes.filter((node) => node.component.type === "syncGenerator" || node.component.type === "asyncResource");
  const statement = (type: StatementType | null) => {
    if (!record) return;
    // The list puts its sentence into the reason while the reason is empty or still holds a sentence of the list.
    const sentences = Object.values(STATEMENT_LABELS);
    const free = record.reason.trim() === "" || sentences.includes(record.reason);
    set({ statementType: type, reason: free ? (type === null ? "" : STATEMENT_LABELS[type]) : record.reason });
  };
  const others = context.elements.filter((other) => other.id !== element.id);

  return (
    <FieldGroup
      title="User's determination"
      field="elementOverride"
      description="Whatever the tool determines for this element, the user can replace it here, with a reason."
    >
      <SelectField<OverrideKind | "">
        label="The user determines"
        field="elementOverride.kind"
        value={record?.kind ?? ""}
        options={kindOptions}
        disabled={context.parts === null}
        onChange={changeKind}
      />
      {record !== null && !isElection(record, context, element.id) && (
        <p className="override-notice" role="note" data-testid="override-notice">
          {catalogue?.overrideNotice}
        </p>
      )}
      {record?.kind === "calculation" && (
        <>
          <OptionalEnumField
            label="Application"
            field="elementOverride.application"
            value={record.application}
            labels={APPLICATION_LABELS}
            onChange={(application) => set({ application })}
            none="As the tool derives it"
            hint={applicationText}
          />
          <SelectField<string>
            label="Option that decides"
            field="elementOverride.option"
            value={record.option ?? ""}
            options={optionChoices}
            onChange={(option) => set({ option: option === "" ? null : option })}
            hint={optionInfo ? `${optionInfo.relayTypeText}. ${optionInfo.settingCriteriaText}` : "The options of Table 1 for this type of element."}
          />
          <CheckboxField
            label="Enter the generating units of the criterion"
            field="elementOverride.unitsBehind"
            testId="override-units-entered"
            checked={record.unitsBehind !== null}
            onChange={(entered) => set({ unitsBehind: entered ? [] : null })}
          />
          {record.unitsBehind !== null && (
            <div className="field-indent" data-testid="override-units">
              {units.length === 0 && <NotEntered>The diagram has no generating unit.</NotEntered>}
              {units.map((unit) => (
                <CheckboxField
                  key={unit.id}
                  label={unit.name}
                  testId={`override-unit-${unit.id}`}
                  checked={record.unitsBehind?.includes(unit.id) ?? false}
                  onChange={(on) =>
                    set({
                      unitsBehind: on
                        ? [...(record.unitsBehind ?? []), unit.id]
                        : (record.unitsBehind ?? []).filter((id) => id !== unit.id),
                    })
                  }
                />
              ))}
            </div>
          )}
          <CheckboxField
            label="Enter the criterion"
            field="elementOverride.load"
            testId="override-load-entered"
            checked={record.load !== null}
            disabled={context.parts === null}
            onChange={(entered) => set({ load: entered && context.parts ? copyOf(context.parts.enteredLoad) : null })}
            hint="The MW and Mvar of the criterion as the row of Table 1 states it, with the percentage of the row included."
          />
          {record.load !== null && (
            <>
              <EngineNumber
                path="elementOverride.load.criterionMw"
                value={record.load.criterionMw}
                onChange={(criterionMw) => set({ load: record.load && { ...record.load, criterionMw } })}
              />
              <EngineNumber
                path="elementOverride.load.criterionMvar"
                value={record.load.criterionMvar}
                onChange={(criterionMvar) => set({ load: record.load && { ...record.load, criterionMvar } })}
              />
            </>
          )}
          <EngineNumber
            path="elementOverride.voltageKv"
            value={record.voltageKv}
            onChange={(voltageKv) => set({ voltageKv })}
            hint="Line to line. Used as entered: no per-unit factor, ratio or tap is applied to it."
          />
        </>
      )}
      {record?.kind === "notSubject" && (
        <OptionalEnumField
          label="Statement"
          field="elementOverride.statementType"
          value={record.statementType}
          labels={STATEMENT_LABELS}
          onChange={statement}
          none="Another reason"
          hint="A statement of the list is put into the reason, where it can be completed."
        />
      )}
      {record !== null && (
        <>
          <TextArea
            label="Reason"
            field="elementOverride.reason"
            value={record.reason}
            onChange={(reason) => set({ reason })}
            hint="The tool requires the reason and does not judge it."
          />
          <TextField
            label="Reference"
            field="elementOverride.reference"
            value={record.reference}
            onChange={(reference) => set({ reference })}
            hint="The evidence the determination rests on."
          />
          <TextField
            label="Determined by"
            field="elementOverride.by"
            value={record.by}
            onChange={(by) => set({ by })}
            hint="Taken from the project information when the determination is made; change it where it differs."
          />
          <TextField label="Date" field="elementOverride.date" value={record.date} onChange={(date) => set({ date })} />
          {others.length > 0 && (
            <div className="copy-override" data-testid="override-copy">
              <h4 className="field-subtitle">Copy this determination to other elements of this device</h4>
              {others.map((other) => (
                <CheckboxField
                  key={other.id}
                  label={elementName(other)}
                  testId={`override-copy-${other.id}`}
                  checked={copyTo.includes(other.id)}
                  onChange={(on) => setCopyTo(on ? [...copyTo, other.id] : copyTo.filter((id) => id !== other.id))}
                />
              ))}
              <button
                type="button"
                className="btn btn-small"
                data-testid="override-copy-apply"
                disabled={copyTo.length === 0}
                onClick={() => {
                  onCopy(copyTo);
                  setCopyTo([]);
                }}
              >
                Copy to the ticked elements
              </button>
              <span className="field-hint"> The copy replaces the determination of those elements. Each keeps its own record afterwards.</span>
            </div>
          )}
        </>
      )}
    </FieldGroup>
  );
}

// --- simulation results -----------------------------------------------------------

export function SimulationList({ element, update, context }: PartProps) {
  const result = context.resultOf(element.id);
  // The configurations the engine evaluated for the element, and the combinations each stands for.
  const configurations = (result?.configurations ?? []).flatMap((configuration) => [
    { id: configuration.id, name: configuration.name },
    ...configuration.alsoStandsFor.map((other) => ({ id: other.id, name: other.name })),
  ]);
  const simulations = element.simulations;
  return (
    <FieldGroup
      title="Simulation results"
      field="simulations"
      description="Results of a simulation of field forcing for the options with a simulated voltage, entered for this element. Several results can be entered, one for each operating configuration that was simulated."
    >
      {simulations.length === 0 && <NotEntered>No simulation result is entered for this element.</NotEntered>}
      {simulations.map((simulation, index) => (
        <fieldset key={index} className="field-subgroup" data-field={`simulations[${index}]`}>
          <legend className="field-subtitle">Simulation result {index + 1}</legend>
          <SimulationFields
            path={`simulations[${index}]`}
            value={simulation}
            onChange={(next) => update({ simulations: simulations.map((other, at) => (at === index ? next : other)) })}
            configurations={configurations}
          />
          <button
            type="button"
            className="btn btn-small"
            data-testid={`simulation-remove-${index}`}
            onClick={() => update({ simulations: simulations.filter((_, at) => at !== index) })}
          >
            Remove simulation result {index + 1}
          </button>
        </fieldset>
      ))}
      <button
        type="button"
        className="btn btn-small"
        data-testid="simulation-add"
        disabled={context.parts === null}
        onClick={() => context.parts && update({ simulations: [...simulations, copyOf(context.parts.simulation)] })}
      >
        Add a simulation result
      </button>
    </FieldGroup>
  );
}
