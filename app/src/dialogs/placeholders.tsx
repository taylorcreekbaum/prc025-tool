// Stand-ins for the project-level dialogs until dialogs/project fills the
// slots (see registry.ts). They follow the same contract: edit a draft,
// commit once on OK / Apply. Every field and every entry carries its field
// path on the project (rules, section 19), so a finding that names the path
// opens the dialog on it.
//
// The stand-ins for the study settings, the operating configurations and the
// basis record only show what the project holds, entry by entry, as it is
// stored: the pages that edit these data replace them.
import { useState } from "react";
import { Dialog } from "./Dialog";
import { FieldGroup, TextArea, TextField } from "./fields";
import type { ProjectDialogProps } from "./registry";

export function ProjectInfoPlaceholder({ project, focus, onCommit, onClose }: ProjectDialogProps) {
  const [info, setInfo] = useState(project.info);
  const set = <K extends keyof typeof info>(key: K, value: (typeof info)[K]) =>
    setInfo((current) => ({ ...current, [key]: value }));
  const commit = () => onCommit({ ...project, info });

  return (
    <Dialog
      title="Project information"
      testId="project-info-dialog"
      onOk={() => {
        commit();
        onClose();
      }}
      onApply={commit}
      onCancel={onClose}
      initialFocus={focus}
    >
      <FieldGroup title="Facility">
        <TextField
          label="Facility name"
          field="info.facilityName"
          value={info.facilityName}
          onChange={(value) => set("facilityName", value)}
          autoFocus
          testId="field-facility-name"
        />
        <TextField
          label="Entity name"
          field="info.entityName"
          value={info.entityName}
          onChange={(value) => set("entityName", value)}
          testId="field-entity-name"
        />
        <TextField label="NCR id" field="info.ncrId" value={info.ncrId} onChange={(value) => set("ncrId", value)} placeholder="NCR00000" />
      </FieldGroup>
      <FieldGroup title="Document">
        <TextField
          label="Document number"
          field="info.documentNumber"
          value={info.documentNumber}
          onChange={(value) => set("documentNumber", value)}
        />
        <TextField label="Revision" field="info.revision" value={info.revision} onChange={(value) => set("revision", value)} />
        <TextField
          label="Study date"
          field="info.studyDate"
          value={info.studyDate}
          onChange={(value) => set("studyDate", value)}
          placeholder="YYYY-MM-DD"
          error={
            info.studyDate.trim() !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(info.studyDate.trim())
              ? "Enter the date as YYYY-MM-DD."
              : null
          }
        />
        <TextArea label="Notes" field="info.notes" value={info.notes} onChange={(value) => set("notes", value)} rows={3} />
      </FieldGroup>
    </Dialog>
  );
}

/** One stored value with the field path it stands under. */
interface StoredEntry {
  /** Field path on the project, e.g. `operatingConfigurations.changes[2]`. */
  path: string;
  value: unknown;
}

/**
 * Stored values, one block each, read only. Each block is anchored to its
 * path and can take the focus, so a finding lands on the entry it is about.
 */
function StoredEntries({ entries, empty }: { entries: readonly StoredEntry[]; empty: string }) {
  if (entries.length === 0) return <p className="field-group-description">{empty}</p>;
  return (
    <ul className="stored-entries">
      {entries.map((entry) => (
        <li key={entry.path} className="stored-entry">
          <code className="stored-entry-path">{entry.path}</code>
          <pre className="json-view" data-field={entry.path} tabIndex={0} aria-label={entry.path}>
            {JSON.stringify(entry.value, null, 2)}
          </pre>
        </li>
      ))}
    </ul>
  );
}

const STORED_AS_SHOWN = "Read only. The values are stored in the project file as shown.";

export function StudySettingsPlaceholder({ project, focus, onClose }: ProjectDialogProps) {
  const entries = Object.entries(project.study).map(([key, value]) => ({ path: `study.${key}`, value }));
  return (
    <Dialog
      title="Study settings"
      testId="study-settings-dialog"
      onOk={onClose}
      onCancel={onClose}
      hideCancel
      okLabel="Close"
      initialFocus={focus}
    >
      <FieldGroup title="Current settings" field="study" description={STORED_AS_SHOWN}>
        <div data-testid="study-json">
          <StoredEntries entries={entries} empty="No settings." />
        </div>
      </FieldGroup>
    </Dialog>
  );
}

export function OperatingConfigurationsPlaceholder({ project, focus, onClose }: ProjectDialogProps) {
  const { dependences, changes } = project.operatingConfigurations;
  return (
    <Dialog
      title="Operating configurations"
      testId="operating-configurations-dialog"
      onOk={onClose}
      onCancel={onClose}
      hideCancel
      okLabel="Close"
      initialFocus={focus}
    >
      <div data-field="operatingConfigurations">
        <FieldGroup title="Dependences between units" field="operatingConfigurations.dependences" description={STORED_AS_SHOWN}>
          <StoredEntries
            entries={dependences.map((value, index) => ({ path: `operatingConfigurations.dependences[${index}]`, value }))}
            empty="None entered: every unit runs independently of the others."
          />
        </FieldGroup>
        <FieldGroup title="Changes to the generated states" field="operatingConfigurations.changes" description={STORED_AS_SHOWN}>
          <StoredEntries
            entries={changes.map((value, index) => ({ path: `operatingConfigurations.changes[${index}]`, value }))}
            empty="None entered: every generated operating configuration is evaluated."
          />
        </FieldGroup>
      </div>
    </Dialog>
  );
}

export function BasisRecordPlaceholder({ project, focus, onClose }: ProjectDialogProps) {
  return (
    <Dialog
      title="Assumptions and notes of the user"
      testId="basis-record-dialog"
      onOk={onClose}
      onCancel={onClose}
      hideCancel
      okLabel="Close"
      initialFocus={focus}
    >
      <FieldGroup title="Assumptions" field="assumptions" description={STORED_AS_SHOWN}>
        <StoredEntries
          entries={project.assumptions.map((value) => ({ path: `assumptions[${value.id}]`, value }))}
          empty="None entered."
        />
      </FieldGroup>
      <FieldGroup title="Notes on entries of the basis record" field="basisNotes" description={STORED_AS_SHOWN}>
        <StoredEntries
          entries={project.basisNotes.map((value) => ({ path: `basisNotes[${value.entry}]`, value }))}
          empty="None entered."
        />
      </FieldGroup>
    </Dialog>
  );
}
