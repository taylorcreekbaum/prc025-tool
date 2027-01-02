// The dialogs of the generating units: the synchronous unit and the
// asynchronous resource. They hold the data of the machine only. Which
// units run together, and at which Real Power, is entered on the page of
// the operating configurations.
import { ASYNC_TECHNOLOGY_LABELS } from "../../model/catalog";
import { basisInputStatement, EngineNumber } from "../engineField";
import { copyOf, useEngineParts } from "../engineParts";
import { CheckboxField, FieldGroup, TextField } from "../fields";
import { INTERPOLATION_LABELS } from "../labels";
import { PointTable } from "../points";
import type { ComponentDialogProps } from "../registry";
import { ComponentFrame, EnumField, NotEntered, SimulationFields, useComponentDraft } from "./frame";

export function SyncGeneratorDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "syncGenerator");
  const parts = useEngineParts();
  const unit = draft.component;
  return (
    <ComponentFrame
      props={props}
      draft={draft}
      tabs={[
        {
          id: "fieldForcing",
          label: "Field forcing",
          content: (
            <FieldGroup
              title="Simulation of field forcing"
              field="component.fieldForcing"
              description="The result of a simulation for this unit alone: the highest Reactive Power during field forcing and the voltage at that moment. It is used by the options with a simulated voltage when this is the only synchronous unit in service behind a relay."
            >
              <CheckboxField
                label="A simulation result is entered for this unit"
                testId="field-forcing-entered"
                checked={unit.fieldForcing !== null}
                disabled={parts === null}
                onChange={(entered) => draft.update({ fieldForcing: entered && parts ? copyOf(parts.simulation) : null })}
              />
              {unit.fieldForcing === null ? (
                <NotEntered>No simulation result is entered.</NotEntered>
              ) : (
                <SimulationFields
                  path="component.fieldForcing"
                  value={unit.fieldForcing}
                  onChange={(fieldForcing) => draft.update({ fieldForcing })}
                  configurations={[]}
                />
              )}
            </FieldGroup>
          ),
        },
      ]}
    >
      <FieldGroup title="Machine">
        <EngineNumber path="component.nameplateMva" value={unit.nameplateMva} onChange={(nameplateMva) => draft.update({ nameplateMva })} />
        <EngineNumber path="component.ratedPf" value={unit.ratedPf} onChange={(ratedPf) => draft.update({ ratedPf })} />
        <EngineNumber path="component.ratedKv" value={unit.ratedKv} onChange={(ratedKv) => draft.update({ ratedKv })} hint="Line to line." />
      </FieldGroup>
      <FieldGroup title="Real Power capability">
        <EngineNumber
          path="component.grossMwReported"
          value={unit.grossMwReported}
          onChange={(grossMwReported) => draft.update({ grossMwReported })}
          hint="The gross capability reported to the Transmission Planner."
        />
        <EngineNumber
          path="component.electedMw"
          value={unit.electedMw}
          onChange={(electedMw) => draft.update({ electedMw })}
          hint={basisInputStatement("elected-mw")}
        />
        <TextField
          label="Reference"
          field="component.capabilityReference"
          value={unit.capabilityReference}
          onChange={(capabilityReference) => draft.update({ capabilityReference })}
          hint="Where the capability is documented."
        />
        <TextField
          label="Date"
          field="component.capabilityDate"
          value={unit.capabilityDate}
          onChange={(capabilityDate) => draft.update({ capabilityDate })}
        />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function AsyncResourceDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "asyncResource");
  const parts = useEngineParts();
  const resource = draft.component;
  const curve = resource.capabilityCurve;
  return (
    <ComponentFrame
      props={props}
      draft={draft}
      tabs={[
        {
          id: "capabilityCurve",
          label: "Capability curve",
          content: (
            <FieldGroup
              title="Current capability over time"
              field="component.capabilityCurve"
              description="The current the resources can deliver, in multiples of rated current, against time. It is used where a time-delayed overcurrent element is compared with the capability of the resources."
            >
              <CheckboxField
                label="A capability curve is entered"
                testId="capability-curve-entered"
                checked={curve !== null}
                disabled={parts === null}
                onChange={(entered) => draft.update({ capabilityCurve: entered && parts ? copyOf(parts.capabilityCurve) : null })}
              />
              {curve === null ? (
                <NotEntered>No capability curve is entered.</NotEntered>
              ) : (
                <>
                  <PointTable
                    field="component.capabilityCurve.points"
                    caption="Points of the capability curve"
                    columns={[{ key: "timeS" }, { key: "multiple" }]}
                    points={curve.points}
                    onChange={(points) => draft.update({ capabilityCurve: { ...curve, points } })}
                    emptyText="No point is entered."
                  />
                  <EnumField
                    label="Between the points"
                    field="component.capabilityCurve.interpolation"
                    value={curve.interpolation}
                    labels={INTERPOLATION_LABELS}
                    onChange={(interpolation) => draft.update({ capabilityCurve: { ...curve, interpolation } })}
                    hint={basisInputStatement("capability-curve-interpolation")}
                  />
                  <TextField
                    label="Reference"
                    field="component.capabilityCurve.reference"
                    value={curve.reference}
                    onChange={(reference) => draft.update({ capabilityCurve: { ...curve, reference } })}
                    hint="The document of the manufacturer the curve comes from."
                  />
                </>
              )}
            </FieldGroup>
          ),
        },
      ]}
    >
      <FieldGroup title="Resource">
        <EnumField
          label="Technology"
          field="component.technology"
          value={resource.technology}
          labels={ASYNC_TECHNOLOGY_LABELS}
          onChange={(technology) => draft.update({ technology })}
        />
        <EngineNumber path="component.unitMva" value={resource.unitMva} onChange={(unitMva) => draft.update({ unitMva })} />
        <EngineNumber path="component.unitCount" integer value={resource.unitCount} onChange={(unitCount) => draft.update({ unitCount })} />
        <EngineNumber path="component.ratedPf" value={resource.ratedPf} onChange={(ratedPf) => draft.update({ ratedPf })} />
        <EngineNumber path="component.ratedKv" value={resource.ratedKv} onChange={(ratedKv) => draft.update({ ratedKv })} hint="Line to line." />
      </FieldGroup>
      <FieldGroup title="Capability">
        <EngineNumber
          path="component.reportedMva"
          value={resource.reportedMva}
          onChange={(reportedMva) => draft.update({ reportedMva })}
          hint={basisInputStatement("reported-mva")}
        />
        <TextField
          label="Reference"
          field="component.capabilityReference"
          value={resource.capabilityReference}
          onChange={(capabilityReference) => draft.update({ capabilityReference })}
          hint="Where the capability is documented."
        />
        <TextField
          label="Date"
          field="component.capabilityDate"
          value={resource.capabilityDate}
          onChange={(capabilityDate) => draft.update({ capabilityDate })}
        />
      </FieldGroup>
    </ComponentFrame>
  );
}
