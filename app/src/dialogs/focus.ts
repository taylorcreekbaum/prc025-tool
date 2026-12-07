// Finding the input a focus request points at (`DialogFocus` in store/ui.ts,
// `initialFocus` of Dialog). Kept apart from Dialog.tsx so that it can be
// tested without a browser.

/** The part of a DOM element the search needs. */
export interface Searchable<E> {
  querySelector(selector: string): E | null;
}

/** What is asked for: see `DialogInitialFocus` in Dialog.tsx. */
export interface FieldRequest {
  field?: string;
  elementId?: string;
}

const escapeValue = (value: string) => value.replace(/["\\]/g, "\\$&");

/**
 * The spellings under which a field that is asked for may be marked with
 * `data-field`.
 *
 * A finding of the engine names a field by its path on the component
 * ("zPercent", "elements.2.pickup", also written "elements[2].pickup"). A
 * dialog marks a field of a protection element either with that whole path
 * or, inside the part of the dialog marked `data-element`, with the path
 * within the element ("pickup"). `withinElement` is that shorter path; it is
 * only looked for inside the element's part.
 */
export function fieldSpellings(field: string): { whole: string[]; withinElement: string | null } {
  const dotted = field.replace(/\[([^\]]+)\]/g, ".$1").replace(/^\./, "");
  const match = /^elements\.[^.]+\.(.+)$/.exec(dotted);
  return { whole: dotted === field ? [field] : [field, dotted], withinElement: match?.[1] ?? null };
}

/**
 * The input a focus request points at, or `null` when the dialog has none
 * for it. In order:
 *
 * 1. inside the part marked `data-element="<elementId>"`: the field by its
 *    whole path, then by its path within the element;
 * 2. anywhere in the dialog: the field by its whole path;
 * 3. the first control of the element's part (the element is known, the
 *    field is not shown).
 *
 * The input may be on a tab that is not shown yet.
 */
export function findField<E extends Searchable<E>>(dialog: E, request: FieldRequest, focusable: string): E | null {
  const scope = request.elementId ? dialog.querySelector(`[data-element="${escapeValue(request.elementId)}"]`) : null;
  if (request.field) {
    const marked = (name: string) => `[data-field="${escapeValue(name)}"]`;
    const { whole, withinElement } = fieldSpellings(request.field);
    if (scope) {
      for (const name of withinElement ? [...whole, withinElement] : whole) {
        const found = scope.querySelector(marked(name));
        if (found) return found;
      }
    }
    for (const name of whole) {
      const found = dialog.querySelector(marked(name));
      if (found) return found;
    }
  }
  return scope ? scope.querySelector(focusable) : null;
}
