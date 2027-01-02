// Fallback property dialog for component types without their own dialog:
// name, rotation, notes and a read-only view of the component data. The view
// is anchored to `component`, so a finding about any value of the component
// opens this dialog on it.
import { catalogEntry } from "../model/catalog";
import { Dialog } from "./Dialog";
import { FieldGroup } from "./fields";
import { IdentityFields, useIdentityDraft } from "./identity";
import type { ComponentDialogProps } from "./registry";

export { duplicateNameMessage } from "./identity";

export function GenericDialog({ node, project, focus, onCommit, onClose }: ComponentDialogProps) {
  const entry = catalogEntry(node.component.type);
  const identity = useIdentityDraft(node);
  const commit = () => onCommit(identity.apply(node));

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
      initialFocus={focus}
      tabs={[
        {
          id: "general",
          label: "General",
          content: <IdentityFields draft={identity} nodes={project.nodes} nodeId={node.id} />,
        },
        {
          id: "data",
          label: "Data",
          content: (
            <FieldGroup title="Component data" description="Read only. The values are stored in the project file as shown.">
              <pre
                className="json-view"
                data-testid="component-json"
                data-field="component"
                tabIndex={0}
                aria-label="Component data"
              >
                {JSON.stringify(node.component, null, 2)}
              </pre>
            </FieldGroup>
          ),
        },
      ]}
    />
  );
}
