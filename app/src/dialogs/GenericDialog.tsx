// Fallback property dialog for component types without their own dialog:
// name, rotation, notes and a read-only view of the component data.
import { useState } from "react";
import type { Node } from "../engine/bindings";
import { catalogEntry } from "../model/catalog";
import { normalizeRotation } from "../model/geometry";
import { Dialog } from "./Dialog";
import { FieldGroup, SelectField, TextArea, TextField } from "./fields";
import type { ComponentDialogProps } from "./registry";

const ROTATIONS = [
  { value: "0", label: "0°" },
  { value: "90", label: "90°" },
  { value: "180", label: "180°" },
  { value: "270", label: "270°" },
] as const;

type RotationText = (typeof ROTATIONS)[number]["value"];

/** Message when another component already uses the name, else `null`. */
export function duplicateNameMessage(nodes: readonly Node[], nodeId: string, name: string): string | null {
  const wanted = name.trim();
  if (wanted === "") return null;
  return nodes.some((other) => other.id !== nodeId && other.name === wanted)
    ? "Another component already has this name."
    : null;
}

export function GenericDialog({ node, project, onCommit, onClose }: ComponentDialogProps) {
  const entry = catalogEntry(node.component.type);
  const [name, setName] = useState(node.name);
  const [notes, setNotes] = useState(node.notes);
  const [rotation, setRotation] = useState<RotationText>(String(normalizeRotation(node.rotation)) as RotationText);

  const commit = () => onCommit({ ...node, name: name.trim(), notes, rotation: Number(rotation) });

  return (
    <Dialog
      title={`${entry.label} – ${node.name}`}
      testId="component-dialog"
      width={480}
      onOk={() => {
        commit();
        onClose();
      }}
      onApply={commit}
      onCancel={onClose}
      tabs={[
        {
          id: "general",
          label: "General",
          content: (
            <FieldGroup title="Identification">
              <TextField
                label="Name"
                value={name}
                onChange={setName}
                required
                maxLength={40}
                autoFocus
                testId="field-name"
                error={duplicateNameMessage(project.nodes, node.id, name)}
                hint="Tag shown on the diagram and in reports."
              />
              <SelectField<RotationText>
                label="Rotation"
                value={rotation}
                onChange={setRotation}
                options={ROTATIONS}
                testId="field-rotation"
              />
              <TextArea label="Notes" value={notes} onChange={setNotes} rows={4} testId="field-notes" />
            </FieldGroup>
          ),
        },
        {
          id: "data",
          label: "Data",
          content: (
            <FieldGroup title="Component data" description="Read only. The values are stored in the project file as shown.">
              <pre className="json-view" data-testid="component-json" tabIndex={0} aria-label="Component data">
                {JSON.stringify(node.component, null, 2)}
              </pre>
            </FieldGroup>
          ),
        },
      ]}
    />
  );
}
