// The dialogs of the components with a handful of values: bus, grid, load,
// reactive device, line, current transformer and voltage transformer. Each
// is the identification followed by the values of the component; every
// number is drawn from the engine's description of it (engineField.tsx).
import { REACTIVE_KIND_LABELS } from "../../model/catalog";
import { EngineNumber } from "../engineField";
import { FieldGroup, TextField } from "../fields";
import { BUS_STYLE_LABELS, CT_CONNECTION_LABELS, RATIO_SOURCE_LABELS, VT_CONNECTION_LABELS } from "../labels";
import type { RatioBasis } from "../../engine/bindings";
import type { ComponentDialogProps } from "../registry";
import { ComponentFrame, EnumField, OptionalEnumField, useComponentDraft } from "./frame";

export function BusDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "bus");
  const bus = draft.component;
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Bus">
        <EngineNumber path="component.nominalKv" value={bus.nominalKv} onChange={(nominalKv) => draft.update({ nominalKv })} hint="Line to line." />
        <EnumField label="Drawn as" field="component.style" value={bus.style} labels={BUS_STYLE_LABELS} onChange={(style) => draft.update({ style })} />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function GridDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "grid");
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Transmission system">
        <EngineNumber
          path="component.nominalKv"
          value={draft.component.nominalKv}
          onChange={(nominalKv) => draft.update({ nominalKv })}
          hint="Line to line."
        />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function LoadDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "load");
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Load">
        <EngineNumber path="component.mva" value={draft.component.mva} onChange={(mva) => draft.update({ mva })} />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function ReactiveDeviceDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "reactiveDevice");
  const device = draft.component;
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Reactive device">
        <EnumField label="Kind" field="component.kind" value={device.kind} labels={REACTIVE_KIND_LABELS} onChange={(kind) => draft.update({ kind })} />
        <EngineNumber path="component.ratedMvar" value={device.ratedMvar} onChange={(ratedMvar) => draft.update({ ratedMvar })} />
      </FieldGroup>
    </ComponentFrame>
  );
}

export function LineDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "line");
  const line = draft.component;
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Line">
        <EngineNumber path="component.nominalKv" value={line.nominalKv} onChange={(nominalKv) => draft.update({ nominalKv })} hint="Line to line." />
        <TextField
          label="Length"
          field="component.length"
          value={line.length}
          onChange={(length) => draft.update({ length })}
          hint="As text with its unit, for the record. It is not used in a calculation."
        />
      </FieldGroup>
    </ComponentFrame>
  );
}

/** Where an installed ratio comes from: the source and its reference. */
function BasisFields({ basis, onChange }: { basis: RatioBasis; onChange(next: RatioBasis): void }) {
  return (
    <FieldGroup title="Basis of the installed ratio" field="component.basis">
      <EnumField
        label="Source"
        field="component.basis.source"
        value={basis.source}
        labels={RATIO_SOURCE_LABELS}
        onChange={(source) => onChange({ ...basis, source })}
      />
      <TextField
        label="Reference"
        field="component.basis.reference"
        value={basis.reference}
        onChange={(reference) => onChange({ ...basis, reference })}
        hint="The drawing, the nameplate photograph or the test record."
      />
    </FieldGroup>
  );
}

export function CtDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "ct");
  const ct = draft.component;
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Installed ratio" description="The ratio as connected. What a relay is programmed with is entered on the relay.">
        <EngineNumber path="component.primaryA" value={ct.primaryA} onChange={(primaryA) => draft.update({ primaryA })} />
        <EngineNumber path="component.secondaryA" value={ct.secondaryA} onChange={(secondaryA) => draft.update({ secondaryA })} />
        <EngineNumber
          path="component.fullRatioPrimaryA"
          value={ct.fullRatioPrimaryA}
          onChange={(fullRatioPrimaryA) => draft.update({ fullRatioPrimaryA })}
          hint="Of a multi-ratio CT that is connected on a lower tap."
        />
        <OptionalEnumField
          label="Connection"
          field="component.connection"
          value={ct.connection}
          labels={CT_CONNECTION_LABELS}
          onChange={(connection) => draft.update({ connection })}
        />
      </FieldGroup>
      <BasisFields basis={ct.basis} onChange={(basis) => draft.update({ basis })} />
    </ComponentFrame>
  );
}

export function VtDialog(props: ComponentDialogProps) {
  const draft = useComponentDraft(props, "vt");
  const vt = draft.component;
  return (
    <ComponentFrame props={props} draft={draft}>
      <FieldGroup title="Installed ratio" description="The ratio as connected. What a relay is programmed with is entered on the relay.">
        <EngineNumber path="component.ratioPrimary" value={vt.ratioPrimary} onChange={(ratioPrimary) => draft.update({ ratioPrimary })} />
        <EngineNumber path="component.ratioSecondary" value={vt.ratioSecondary} onChange={(ratioSecondary) => draft.update({ ratioSecondary })} />
        <EnumField
          label="Connection"
          field="component.connection"
          value={vt.connection}
          labels={VT_CONNECTION_LABELS}
          onChange={(connection) => draft.update({ connection })}
        />
      </FieldGroup>
      <BasisFields basis={vt.basis} onChange={(basis) => draft.update({ basis })} />
    </ComponentFrame>
  );
}
