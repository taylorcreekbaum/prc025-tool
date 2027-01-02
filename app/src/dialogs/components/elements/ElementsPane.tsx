// The protective elements of a relay or of a trip unit: the list of them,
// adding and removing, and the editor of the one that is selected. All of
// them are edited without leaving the dialog of the device.
//
// A new element is one of the engine's templates for the device with a new
// id (dialogs/defaults.ts). Where the relay has a preset, the engine's
// preset fills in the units of the settings, the form of the offset and the
// restraint characteristic, as the rules say a preset does.
import { useState } from "react";
import type { DeviceKind, ElementTemplate, Node, Project, ProtectionElement, RelayInput, RelayPreset } from "../../../engine/bindings";
import { newElementId } from "../../../model/ops";
import { elementTemplates } from "../../../model/reference";
import { useEditor } from "../../../store/editor";
import type { DialogFocus } from "../../../store/ui";
import { copyOf, useEngineParts } from "../../engineParts";
import { FieldGroup } from "../../fields";
import { elementName, type ElementContext } from "./context";
import { ElementEditor } from "./ElementEditor";

/** A new element from a template of the engine: a copy with its own id, fitted to the relay it is added to. */
export function elementFromTemplate(
  template: ElementTemplate,
  id: string,
  inputs: readonly RelayInput[],
  preset: RelayPreset | null,
): ProtectionElement {
  const element: ProtectionElement = { ...structuredClone(template.element), id };
  // The template names the inputs of a new relay; on this relay only those it has can be named.
  const has = (inputId: string, type: "current" | "voltage") => inputs.some((input) => input.id === inputId && input.config.type === type);
  element.currentInputs = element.currentInputs.filter((inputId) => has(inputId, "current"));
  if (element.voltageInput !== null && !has(element.voltageInput, "voltage")) element.voltageInput = null;
  if (preset !== null) {
    const fn = element.function;
    if (fn.type === "distance") {
      fn.unit = preset.impedanceUnit;
      fn.offsetForm = preset.offsetForm;
    } else {
      fn.unit = preset.currentUnit;
      if (fn.type !== "overcurrent") fn.voltageUnit = preset.voltageUnit;
      if (fn.type === "voltageRestrained" && preset.restraint !== null) fn.restraint = copyOf(preset.restraint);
    }
  }
  return element;
}

export function ElementsPane({
  device,
  node,
  project,
  elements,
  onChange,
  inputs,
  preset,
  focus,
}: {
  device: DeviceKind;
  node: Node;
  project: Project;
  /** The elements as drafted. */
  elements: readonly ProtectionElement[];
  onChange(next: ProtectionElement[]): void;
  inputs: readonly RelayInput[];
  preset: RelayPreset | null;
  /** Where the dialog was opened: its element is selected first. */
  focus?: DialogFocus;
}) {
  const parts = useEngineParts();
  const evaluation = useEditor((state) => state.evaluation);
  const templates = elementTemplates().filter((template) => template.device === device);
  const [selectedId, setSelectedId] = useState<string | null>(() =>
    focus?.elementId && elements.some((element) => element.id === focus.elementId) ? focus.elementId : (elements[0]?.id ?? null),
  );
  const [templateId, setTemplateId] = useState<string>(templates[0]?.id ?? "");
  const selected = elements.find((element) => element.id === selectedId) ?? elements[0] ?? null;

  const context: ElementContext = {
    device,
    project,
    node,
    inputs,
    preset,
    elements,
    parts,
    resultOf: (elementId) => evaluation?.elements.find((result) => result.elementId === elementId) ?? null,
  };

  const add = () => {
    const template = templates.find((entry) => entry.id === templateId);
    if (!template) return;
    const element = elementFromTemplate(
      template,
      newElementId(
        project,
        elements.map((other) => other.id),
      ),
      inputs,
      preset,
    );
    onChange([...elements, element]);
    setSelectedId(element.id);
  };
  const remove = (id: string) => {
    const index = elements.findIndex((element) => element.id === id);
    const next = elements.filter((element) => element.id !== id);
    onChange(next);
    setSelectedId(next[Math.min(index, next.length - 1)]?.id ?? null);
  };
  const replace = (next: ProtectionElement) => onChange(elements.map((element) => (element.id === next.id ? next : element)));

  return (
    <div className="elements-pane" data-field={device === "relay" ? "component.elements" : "component.tripUnit.elements"}>
      <div className="elements-list">
        <FieldGroup title="Elements">
          {elements.length === 0 ? (
            <p className="field-group-description">No element is entered yet.</p>
          ) : (
            <ul className="element-items" aria-label="Protective elements" data-enter-ignore="">
              {elements.map((element) => (
                <li key={element.id}>
                  <button
                    type="button"
                    className="element-item"
                    aria-current={selected?.id === element.id ? "true" : undefined}
                    data-testid={`element-item-${element.id}`}
                    onClick={() => setSelectedId(element.id)}
                  >
                    {elementName(element)}
                    {!element.enabled && <span className="element-item-note"> – not enabled</span>}
                  </button>
                </li>
              ))}
            </ul>
          )}
          <div className="element-add" data-enter-ignore="">
            <label className="sr-only" htmlFor="element-template">
              Type of the element to add
            </label>
            <select
              id="element-template"
              className="input select"
              value={templateId}
              data-testid="element-template"
              onChange={(event) => setTemplateId(event.target.value)}
            >
              {templates.map((template) => (
                <option key={template.id} value={template.id}>
                  {template.label}
                </option>
              ))}
            </select>
            <button type="button" className="btn btn-small" data-testid="element-add" disabled={templates.length === 0} onClick={add}>
              Add element
            </button>
          </div>
        </FieldGroup>
      </div>
      <div className="element-editor">
        {selected === null ? (
          <p className="field-group-description">Add an element to enter its settings.</p>
        ) : (
          <div key={selected.id} data-element={selected.id} data-testid="element-editor">
            <div className="element-editor-head">
              <h3 className="element-editor-title">{elementName(selected)}</h3>
              <button type="button" className="btn btn-small" data-testid="element-remove" onClick={() => remove(selected.id)}>
                Remove this element
              </button>
            </div>
            <ElementEditor
              element={selected}
              onChange={replace}
              context={context}
              focusPath={focus?.elementId === selected.id ? focus.field : undefined}
              onCopyOverride={(targetIds) =>
                onChange(
                  elements.map((element) =>
                    targetIds.includes(element.id) && selected.elementOverride !== null
                      ? { ...element, elementOverride: copyOf(selected.elementOverride) }
                      : element,
                  ),
                )
              }
            />
          </div>
        )}
      </div>
    </div>
  );
}
