// What every component dialog has in common: the draft of the component
// being edited, the frame with OK, Apply and Cancel, and a few fields used
// by more than one dialog.
//
// A dialog edits a copy of the component (`useComponentDraft`). Nothing of
// the project changes until OK or Apply: each of them hands the complete
// next node over (`ComponentDialogProps.onCommit`), which is one undo step;
// Cancel hands over nothing.
import { useState, type ReactNode } from "react";
import type { Component, SimulationResult } from "../../engine/bindings";
import { catalogEntry, type ComponentOf, type ComponentType } from "../../model/catalog";
import { Dialog, type DialogTab } from "../Dialog";
import { basisInputStatement, EngineNumber, FieldScopeProvider } from "../engineField";
import { SelectField, TextField, type SelectOption } from "../fields";
import { IdentityFields, useIdentityDraft, type IdentityDraft } from "../identity";
import {
  DEPRESSED_VOLTAGE_LABELS,
  NOT_SELECTED,
  optionalOptionsOf,
  optionsOf,
  SIMULATION_LOCATION_LABELS,
} from "../labels";
import type { ComponentDialogProps } from "../registry";

export interface ComponentDraft<T extends ComponentType> {
  component: ComponentOf<T>;
  /** Replace some values of the component. */
  update(patch: Partial<ComponentOf<T>>): void;
  /** Replace the component by a function of what it is now (after an answer of the engine). */
  change(next: (current: ComponentOf<T>) => ComponentOf<T>): void;
  identity: IdentityDraft;
  /** Hand the drafted node over: one undo step. */
  commit(): void;
}

/** The draft of the component of a dialog. `type` is the kind the dialog is registered for. */
export function useComponentDraft<T extends ComponentType>(props: ComponentDialogProps, type: T): ComponentDraft<T> {
  if (props.node.component.type !== type) throw new Error(`This dialog edits a ${type}, not a ${props.node.component.type}.`);
  const [component, setComponent] = useState(() => props.node.component as ComponentOf<T>);
  const identity = useIdentityDraft(props.node);
  return {
    component,
    update: (patch) => setComponent((current) => ({ ...current, ...patch })),
    change: setComponent,
    identity,
    commit: () => props.onCommit(identity.apply({ ...props.node, component: component as Component })),
  };
}

/**
 * The frame of a component dialog. Without `tabs` the identification and
 * `children` stand on one page; with tabs the first tab, "General", holds
 * the identification and `children`.
 */
export function ComponentFrame<T extends ComponentType>({
  props,
  draft,
  tabs,
  width = 520,
  children,
}: {
  props: ComponentDialogProps;
  draft: ComponentDraft<T>;
  tabs?: DialogTab[];
  width?: number;
  /** The fields that follow the identification. */
  children?: ReactNode;
}) {
  const entry = catalogEntry(draft.component.type);
  const general = (
    <>
      <IdentityFields draft={draft.identity} nodes={props.project.nodes} nodeId={props.node.id} />
      {children}
    </>
  );
  return (
    <FieldScopeProvider scope="node" kind={draft.component.type}>
      <Dialog
        title={`${entry.label} – ${props.node.name}`}
        testId="component-dialog"
        width={width}
        onOk={() => {
          draft.commit();
          props.onClose();
        }}
        onApply={draft.commit}
        onCancel={props.onClose}
        initialFocus={props.focus}
        tabs={tabs && tabs.length > 0 ? [{ id: "general", label: "General", content: general }, ...tabs] : undefined}
      >
        {tabs && tabs.length > 0 ? undefined : general}
      </Dialog>
    </FieldScopeProvider>
  );
}

// --- lists ----------------------------------------------------------------------

/** A list of the values of an enumeration: one of them is always selected. */
export function EnumField<T extends string>({
  label,
  field,
  value,
  labels,
  onChange,
  hint,
}: {
  label: string;
  field: string;
  value: T;
  labels: Record<T, string>;
  onChange(value: T): void;
  hint?: ReactNode;
}) {
  return <SelectField<T> label={label} field={field} value={value} options={optionsOf(labels)} onChange={onChange} hint={hint} />;
}

/** A list of the values of an enumeration that may be left open: `null` is "not selected". */
export function OptionalEnumField<T extends string>({
  label,
  field,
  value,
  labels,
  onChange,
  none,
  hint,
}: {
  label: string;
  field: string;
  value: T | null;
  labels: Record<T, string>;
  onChange(value: T | null): void;
  /** What the open entry says. */
  none?: string;
  hint?: ReactNode;
}) {
  const options: SelectOption<T | "">[] = optionalOptionsOf(labels, none);
  return (
    <SelectField<T | "">
      label={label}
      field={field}
      value={value ?? NOT_SELECTED}
      options={options}
      onChange={(next) => onChange(next === NOT_SELECTED ? null : next)}
      hint={hint}
    />
  );
}

// --- a simulation result ----------------------------------------------------------

/** A configuration a simulation result can be entered for. */
export interface ConfigurationChoice {
  id: string;
  name: string;
}

/**
 * The fields of a simulation result (rules, section 8.7): on a synchronous
 * unit (`component.fieldForcing`) and on a protective element
 * (`simulations[n]`). `path` is the path of the result.
 */
export function SimulationFields({
  path,
  value,
  onChange,
  configurations,
}: {
  path: string;
  value: SimulationResult;
  onChange(next: SimulationResult): void;
  /** The configurations the engine generated for the element, when it has evaluated it. */
  configurations: readonly ConfigurationChoice[];
}) {
  const set = (patch: Partial<SimulationResult>) => onChange({ ...value, ...patch });
  const known = configurations.some((choice) => choice.id === value.configurationId);
  const configurationOptions: SelectOption<string>[] = [
    { value: "", label: "None named: the result bounds every configuration" },
    ...configurations.map((choice) => ({ value: choice.id, label: choice.name })),
    ...(value.configurationId !== null && !known ? [{ value: value.configurationId, label: `As stored: ${value.configurationId}` }] : []),
  ];
  return (
    <>
      <EngineNumber path={`${path}.maxMvar`} value={value.maxMvar} onChange={(maxMvar) => set({ maxMvar })} />
      <EngineNumber path={`${path}.coincidentKv`} value={value.coincidentKv} onChange={(coincidentKv) => set({ coincidentKv })} />
      <EngineNumber path={`${path}.initialMw`} value={value.initialMw} onChange={(initialMw) => set({ initialMw })} />
      <OptionalEnumField
        label="Place of the simulated voltage"
        field={`${path}.location`}
        value={value.location}
        labels={SIMULATION_LOCATION_LABELS}
        onChange={(location) => set({ location })}
      />
      <OptionalEnumField
        label="Voltage depressed at"
        field={`${path}.depressedVoltageAt`}
        value={value.depressedVoltageAt}
        labels={DEPRESSED_VOLTAGE_LABELS}
        onChange={(depressedVoltageAt) => set({ depressedVoltageAt })}
        hint="Where the voltage was held at 0.85 per unit before field forcing."
      />
      <SelectField<string>
        label="Operating configuration"
        field={`${path}.configurationId`}
        value={value.configurationId ?? ""}
        options={configurationOptions}
        onChange={(id) => set({ configurationId: id === "" ? null : id })}
        hint={
          value.configurationId === null
            ? basisInputStatement("simulation-bounds-every-configuration")
            : "The configuration that was simulated."
        }
      />
      <TextField label="Case simulated" field={`${path}.case`} value={value.case} onChange={(text) => set({ case: text })} />
      <TextField label="Reference" field={`${path}.reference`} value={value.reference} onChange={(reference) => set({ reference })} hint="The study report or file the values come from." />
      <TextField label="Date" field={`${path}.date`} value={value.date} onChange={(date) => set({ date })} />
    </>
  );
}

/** What an optional part of a component says while it is not entered. */
export function NotEntered({ children }: { children: ReactNode }) {
  return <p className="field-group-description">{children}</p>;
}
