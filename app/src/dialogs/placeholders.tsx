// Stand-ins for the two project-level dialogs until dialogs/project fills
// the slots (see registry.ts). They follow the same contract: edit a draft,
// commit once on OK / Apply.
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
          field="facilityName"
          value={info.facilityName}
          onChange={(value) => set("facilityName", value)}
          autoFocus
          testId="field-facility-name"
        />
        <TextField
          label="Entity name"
          field="entityName"
          value={info.entityName}
          onChange={(value) => set("entityName", value)}
          testId="field-entity-name"
        />
        <TextField label="NCR id" field="ncrId" value={info.ncrId} onChange={(value) => set("ncrId", value)} placeholder="NCR00000" />
      </FieldGroup>
      <FieldGroup title="Document">
        <TextField
          label="Document number"
          field="documentNumber"
          value={info.documentNumber}
          onChange={(value) => set("documentNumber", value)}
        />
        <TextField label="Revision" field="revision" value={info.revision} onChange={(value) => set("revision", value)} />
        <TextField
          label="Study date"
          field="studyDate"
          value={info.studyDate}
          onChange={(value) => set("studyDate", value)}
          placeholder="YYYY-MM-DD"
          error={
            info.studyDate.trim() !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(info.studyDate.trim())
              ? "Enter the date as YYYY-MM-DD."
              : null
          }
        />
        <TextArea label="Notes" field="notes" value={info.notes} onChange={(value) => set("notes", value)} rows={3} />
      </FieldGroup>
    </Dialog>
  );
}

export function StudySettingsPlaceholder({ project, onClose }: ProjectDialogProps) {
  return (
    <Dialog title="Study settings" testId="study-settings-dialog" onOk={onClose} onCancel={onClose} hideCancel okLabel="Close">
      <FieldGroup
        title="Current settings"
        description="Read only. The settings are stored in the project file as shown."
      >
        <pre className="json-view" data-testid="study-json" tabIndex={0} aria-label="Study settings">
          {JSON.stringify(project.study, null, 2)}
        </pre>
      </FieldGroup>
    </Dialog>
  );
}
