// The fields every component has whatever its kind: name, rotation and
// notes. A component dialog keeps them in its draft with `useIdentityDraft`,
// shows them with `IdentityFields` (usually on its first tab) and merges
// them into the node it commits with `identity.apply(node)`.
import { useState } from "react";
import type { Node } from "../engine/bindings";
import { normalizeRotation, type Rotation } from "../model/geometry";
import { FieldGroup, SelectField, TextArea, TextField } from "./fields";

const ROTATIONS = [
  { value: "0", label: "0°" },
  { value: "90", label: "90°" },
  { value: "180", label: "180°" },
  { value: "270", label: "270°" },
] as const;

type RotationText = (typeof ROTATIONS)[number]["value"];

/** Longest name a component may be given. */
export const NAME_MAX_LENGTH = 40;

/** Message when another component already uses the name, else `null`. */
export function duplicateNameMessage(nodes: readonly Node[], nodeId: string, name: string): string | null {
  const wanted = name.trim();
  if (wanted === "") return null;
  return nodes.some((other) => other.id !== nodeId && other.name === wanted)
    ? "Another component already has this name."
    : null;
}

export interface IdentityDraft {
  name: string;
  notes: string;
  rotation: Rotation;
  setName(name: string): void;
  setNotes(notes: string): void;
  setRotation(rotation: Rotation): void;
  /** The node with the drafted name (trimmed), notes and rotation. */
  apply(node: Node): Node;
}

/** Draft of the name, notes and rotation of a node, for a component dialog. */
export function useIdentityDraft(node: Node): IdentityDraft {
  const [name, setName] = useState(node.name);
  const [notes, setNotes] = useState(node.notes);
  const [rotation, setRotation] = useState<Rotation>(normalizeRotation(node.rotation));
  return {
    name,
    notes,
    rotation,
    setName,
    setNotes,
    setRotation,
    apply: (target) => ({ ...target, name: name.trim(), notes, rotation }),
  };
}

/**
 * Name, rotation and notes, as one group. The name must be filled in and
 * must not be used by another component of `nodes`.
 */
export function IdentityFields({
  draft,
  nodes,
  nodeId,
  autoFocus = true,
}: {
  draft: IdentityDraft;
  /** All components of the project, to tell a name that is already taken. */
  nodes: readonly Node[];
  /** The component being edited (its own name is not a clash). */
  nodeId: string;
  /** Put the focus on the name when the dialog opens. Default true. */
  autoFocus?: boolean;
}) {
  return (
    <FieldGroup title="Identification">
      <TextField
        label="Name"
        field="name"
        value={draft.name}
        onChange={draft.setName}
        required
        maxLength={NAME_MAX_LENGTH}
        autoFocus={autoFocus}
        testId="field-name"
        error={duplicateNameMessage(nodes, nodeId, draft.name)}
        hint="Tag shown on the diagram and in reports."
      />
      <SelectField<RotationText>
        label="Rotation"
        field="rotation"
        value={String(draft.rotation) as RotationText}
        onChange={(value) => draft.setRotation(normalizeRotation(Number(value)))}
        options={ROTATIONS}
        testId="field-rotation"
      />
      <TextArea label="Notes" field="notes" value={draft.notes} onChange={draft.setNotes} rows={4} testId="field-notes" />
    </FieldGroup>
  );
}
