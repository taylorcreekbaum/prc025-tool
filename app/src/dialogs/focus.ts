// Finding the input a focus request points at (`DialogFocus` in store/ui.ts,
// `initialFocus` of Dialog). Kept apart from Dialog.tsx so that it can be
// tested without a browser.
//
// A dialog anchors every field to its field path (rules, section 19) with
// `data-field`: the `field` property of the form fields, or the attribute
// itself on a group or a row that stands for a list or an entry.
//
//  - A component dialog marks the path on the node: `name`, `notes`,
//    `component.nominalKv`, `component.inputs[1].config.ctPrimaryA`.
//  - The fields of one protective element stand inside a part marked
//    `data-element="<element id>"` and carry the path on the element:
//    `function.pickup`, `currentInputs`, `elementOverride.reason`.
//  - A project dialog marks the path on the project: `info.facilityName`,
//    `study.capabilitySum`, `operatingConfigurations.changes[2]`,
//    `assumptions[ua-1].statement`.
//
// These are the paths of an `InputRef`, so a diagnostic, a missing input or
// a value of a result leads to its field without a table in between
// (shell/goto.ts).

/** The part of a DOM element the search needs. */
export interface Searchable<E> {
  querySelector(selector: string): E | null;
  querySelectorAll(selector: string): Iterable<E>;
  closest(selector: string): E | null;
}

/** What is asked for: see `DialogInitialFocus` in Dialog.tsx. */
export interface FieldRequest {
  field?: string;
  elementId?: string;
}

const escapeValue = (value: string) => value.replace(/["\\]/g, "\\$&");

/**
 * A field path and the paths it lies within, nearest first:
 * `changes[2].realPower[0].mw` gives itself, `changes[2].realPower[0]`,
 * `changes[2].realPower`, `changes[2]` and `changes`. A key in brackets is
 * read whole, whatever it holds (`basisNotes[choice:capability-sum]`).
 */
export function pathAncestors(path: string): string[] {
  const cuts: number[] = [];
  let depth = 0;
  for (let index = 0; index < path.length; index++) {
    const character = path[index];
    if (character === "[") {
      if (depth === 0 && index > 0) cuts.push(index);
      depth++;
    } else if (character === "]") {
      depth = Math.max(0, depth - 1);
    } else if (character === "." && depth === 0) {
      cuts.push(index);
    }
  }
  const result = path === "" ? [] : [path];
  for (let index = cuts.length - 1; index >= 0; index--) {
    const ancestor = path.slice(0, cuts[index]);
    if (ancestor !== "" && ancestor !== result[result.length - 1]) result.push(ancestor);
  }
  return result;
}

/**
 * The element a focus request points at, or `null` when the dialog has none
 * for it.
 *
 * With `elementId`: inside the part marked `data-element="<elementId>"`, the
 * field anchored to the path, else the nearest anchor the path lies within
 * (a path to one point of a curve finds the curve), else the first control
 * of that part. A dialog without a part for the element has no place for the
 * request.
 *
 * Without `elementId`: the field anchored to the path, else the nearest
 * anchor the path lies within, leaving out the fields of protective
 * elements (an element has a `notes` of its own).
 *
 * What is found may be on a tab that is not shown yet, and may be a group
 * and not a control.
 */
export function findField<E extends Searchable<E>>(dialog: E, request: FieldRequest, focusable: string): E | null {
  const marked = (name: string) => `[data-field="${escapeValue(name)}"]`;
  const paths = request.field ? pathAncestors(request.field) : [];
  if (request.elementId) {
    const scope = dialog.querySelector(`[data-element="${escapeValue(request.elementId)}"]`);
    if (!scope) return null;
    for (const path of paths) {
      const found = scope.querySelector(marked(path));
      if (found) return found;
    }
    return scope.querySelector(focusable);
  }
  for (const path of paths) {
    for (const found of dialog.querySelectorAll(marked(path))) {
      if (found.closest("[data-element]") === null) return found;
    }
  }
  return null;
}
