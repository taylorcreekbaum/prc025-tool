// The reference data of the engine, for code that is not a React component.
//
// The engine describes what it reads: every numeric field with its label,
// unit and range (`Catalog.fields`), the protective elements it knows with
// their labels (`Catalog.elementTemplates`), its choices, diagnostics and
// notices. The interface shows these descriptions and types none of them
// again. The catalogue is fetched once at start (boot.ts) and handed over
// through the editor store (`setEngineInfo`), which keeps the same object for
// React (`useEditor((state) => state.catalog)`). It is also kept here because
// the drawing code is made of pure functions that no store reaches: the name
// tag of a component carries units, and the routing of the wires needs the
// size of that tag.
import type { Catalog, ElementFunction, ElementTemplate, FieldScope, FieldSpec } from "../engine/bindings";

let current: Catalog | null = null;
let specs: ReadonlyMap<string, FieldSpec> = new Map();

const NO_TEMPLATES: readonly ElementTemplate[] = [];

const specKey = (scope: FieldScope, kind: string, path: string) => `${scope}|${kind}|${path}`;

/** Hand over the catalogue of the engine (once, at start; tests pass their own). */
export function setEngineCatalog(catalog: Catalog | null): void {
  current = catalog;
  const next = new Map<string, FieldSpec>();
  for (const spec of catalog?.fields ?? []) next.set(specKey(spec.scope, spec.kind, spec.path), spec);
  specs = next;
}

/** The catalogue of the engine, or `null` before it has answered. */
export function engineCatalog(): Catalog | null {
  return current;
}

/**
 * A field path as the catalogue writes it: every position of a list replaced
 * by `[]` (`component.inputs[1].config.vtRatio` is described under
 * `component.inputs[].config.vtRatio`).
 */
export function specPath(path: string): string {
  return path.replace(/\[[^\]]*\]/g, "[]");
}

/**
 * The engine's description of a numeric field: label, unit, range, usual
 * range and allowed values. `scope` and `path` are those of an `InputRef`
 * (rules, section 19): a path on a node (`component.nominalKv`) or on a
 * protective element (`function.pickup`). `kind` is the component type of the
 * node, or the function type of the element; the fields every element has
 * are found whatever the kind. `null` when the engine describes no such
 * field (text, choices and lists have no description).
 */
export function fieldSpec(scope: FieldScope, kind: string, path: string): FieldSpec | null {
  const normal = specPath(path);
  return specs.get(specKey(scope, kind, normal)) ?? specs.get(specKey(scope, "", normal)) ?? null;
}

/** The unit the engine prints next to a field, or "" when it has none or the field is not described. */
export function fieldUnit(scope: FieldScope, kind: string, path: string): string {
  return fieldSpec(scope, kind, path)?.unit ?? "";
}

/** One default-valued protective element of every type, with the label the engine gives it. */
export function elementTemplates(): readonly ElementTemplate[] {
  return current?.elementTemplates ?? NO_TEMPLATES;
}

/**
 * The template of the engine for a function: the one of the same type and,
 * for an overcurrent function, of the same kind.
 */
export function templateOf(fn: ElementFunction): ElementTemplate | null {
  for (const template of elementTemplates()) {
    const other = template.element.function;
    if (other.type !== fn.type) continue;
    if (other.type === "overcurrent" && fn.type === "overcurrent" && other.kind !== fn.kind) continue;
    return template;
  }
  return null;
}
