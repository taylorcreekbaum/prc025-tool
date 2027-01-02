// Form fields for property dialogs. Every field has a visible label tied to
// its control, an optional hint and an inline error message.
//
// For every field:
//  - `field` names the value it edits: its field path (rules, section 19),
//    as the engine gives it in `InputRef.path`, e.g. "component.nominalKv"
//    (see focus.ts for what the path is relative to); a dialog opened on that field
//    finds it by this name (see `initialFocus` of Dialog)
//  - `error` is an error the dialog decides (a rule across several fields);
//    it blocks OK like the field's own errors
//  - `warning` is shown the same way but blocks nothing
//  - `bare` drops the label row for use inside a table cell: the label
//    becomes the accessible name of the control, messages show under it
//    (`FieldTable` is the table to put such cells in)
//
// A number field shows how it read an entry that is not written in the
// plain form ("12,5" is read as 12.5, "1e3" as 1000): see number.ts.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useFieldValidity } from "./Dialog";
import { formatNumberInput, parseNumberInput, understoodAs, type NumberRules } from "./number";

export { formatNumberInput, parseNumberInput, understoodAs } from "./number";
export type { NumberParse, NumberRules } from "./number";

interface CommonFieldProps {
  label: string;
  /** Short help text under the control. */
  hint?: ReactNode;
  disabled?: boolean;
  /** `data-testid` of the control. */
  testId?: string;
  /** Focus this field when the dialog opens. */
  autoFocus?: boolean;
  /** Field path of the value this field edits, as in `InputRef.path` (see focus.ts). */
  field?: string;
  /** Something to check that does not stop the dialog from being confirmed. */
  warning?: string | null;
  /** No label row (table cells): the label names the control for assistive technology only. */
  bare?: boolean;
}

/** Ids of the texts that describe a control, for `aria-describedby`. */
function describedBy(
  id: string,
  parts: { error?: string | null; warning?: string | null; hint?: ReactNode; unit?: string },
): string | undefined {
  const ids: string[] = [];
  if (parts.unit) ids.push(`${id}-unit`);
  if (parts.error) ids.push(`${id}-error`);
  else {
    if (parts.warning) ids.push(`${id}-warning`);
    if (parts.hint) ids.push(`${id}-hint`);
  }
  return ids.length > 0 ? ids.join(" ") : undefined;
}

/** The frame of a field: a labelled row, or just the control and its messages in `bare` mode. */
function FieldFrame({
  bare,
  label,
  id,
  hint,
  error,
  warning,
  children,
}: {
  bare?: boolean;
  label: string;
  id: string;
  hint?: ReactNode;
  error?: string | null;
  warning?: string | null;
  children: ReactNode;
}) {
  if (!bare) {
    return (
      <FieldRow label={label} htmlFor={id} hint={hint} error={error} warning={warning}>
        {children}
      </FieldRow>
    );
  }
  return (
    <div className={`field-cell${error ? " field-row-invalid" : ""}`}>
      {children}
      <FieldMessages id={id} hint={hint} error={error} warning={warning} />
    </div>
  );
}

function FieldMessages({
  id,
  hint,
  error,
  warning,
}: {
  id?: string;
  hint?: ReactNode;
  error?: string | null;
  warning?: string | null;
}) {
  return (
    <>
      {error && (
        <div className="field-error" role="alert" id={id ? `${id}-error` : undefined}>
          {error}
        </div>
      )}
      {warning && !error && (
        <div className="field-warning" role="status" id={id ? `${id}-warning` : undefined}>
          {warning}
        </div>
      )}
      {hint && !error && (
        <div className="field-hint" id={id ? `${id}-hint` : undefined}>
          {hint}
        </div>
      )}
    </>
  );
}

// --- layout -----------------------------------------------------------------

/**
 * A titled group of fields. `field` anchors the group to a field path (a
 * list, or an object of several fields): a dialog opened on a path inside it
 * that has no field of its own lands on the group.
 */
export function FieldGroup({
  title,
  description,
  field,
  children,
}: {
  title: string;
  description?: ReactNode;
  field?: string;
  children: ReactNode;
}) {
  return (
    <fieldset className="field-group" data-field={field}>
      <legend className="field-group-title">{title}</legend>
      {description && <p className="field-group-description">{description}</p>}
      {children}
    </fieldset>
  );
}

/**
 * One labelled row. The field components below use it; use it directly to
 * put a custom control in line with them (`htmlFor` ties the label to it).
 */
export function FieldRow({
  label,
  htmlFor,
  hint,
  error,
  warning,
  children,
}: {
  label: ReactNode;
  htmlFor?: string;
  hint?: ReactNode;
  error?: string | null;
  warning?: string | null;
  children: ReactNode;
}) {
  return (
    <div className={`field-row${error ? " field-row-invalid" : ""}`}>
      {htmlFor ? (
        <label className="field-label" htmlFor={htmlFor}>
          {label}
        </label>
      ) : (
        <span className="field-label">{label}</span>
      )}
      <div className="field-control">
        {children}
        <FieldMessages id={htmlFor} hint={hint} error={error} warning={warning} />
      </div>
    </div>
  );
}

/**
 * A table whose cells are `bare` fields (curve points, measurements, a list
 * of elements). `children` are the `<tr>` rows: `<th scope="row">` for a
 * row heading, one `<td>` per field. Cells line up at the top, so a message
 * under one field does not push its neighbours out of line.
 */
export function FieldTable({
  caption,
  columns,
  children,
}: {
  /** What the table holds, for assistive technology (not shown). */
  caption: string;
  /** Column headings, in order; `""` for a column without one (a row of buttons). */
  columns: readonly string[];
  children: ReactNode;
}) {
  return (
    <table className="field-table">
      <caption className="sr-only">{caption}</caption>
      <thead>
        <tr>
          {columns.map((column, index) =>
            column === "" ? <td key={index} /> : (
              <th key={index} scope="col">
                {column}
              </th>
            ),
          )}
        </tr>
      </thead>
      <tbody>{children}</tbody>
    </table>
  );
}

/** A read-only value derived from other entries (shown, never edited). */
export function DerivedValue({
  label,
  value,
  unit,
  hint,
  testId,
}: {
  label: string;
  /** Text to show; `null` shows a dash. */
  value: string | number | null | undefined;
  unit?: string;
  hint?: ReactNode;
  testId?: string;
}) {
  const text = value == null || value === "" ? "–" : String(value);
  return (
    <FieldRow label={label} hint={hint}>
      <output className="field-derived" data-testid={testId}>
        <span className="field-derived-value">{text}</span>
        {unit && value != null && value !== "" && <span className="field-unit">{unit}</span>}
      </output>
    </FieldRow>
  );
}

// --- text -------------------------------------------------------------------

export interface TextFieldProps extends CommonFieldProps {
  value: string;
  onChange(value: string): void;
  placeholder?: string;
  /** An empty entry is an error. */
  required?: boolean;
  maxLength?: number;
  /** Error decided by the dialog (for example a duplicate name). */
  error?: string | null;
}

export function TextField({
  label,
  value,
  onChange,
  hint,
  disabled,
  testId,
  autoFocus,
  placeholder,
  required,
  maxLength,
  error,
  field,
  warning,
  bare,
}: TextFieldProps) {
  const id = useId();
  const message = error ?? (required && value.trim() === "" ? "Enter a value." : null);
  useFieldValidity(id, message !== null);
  return (
    <FieldFrame bare={bare} label={label} id={id} hint={hint} error={message} warning={warning}>
      <input
        id={id}
        className="input"
        type="text"
        value={value}
        placeholder={placeholder}
        maxLength={maxLength}
        disabled={disabled}
        spellCheck={false}
        autoComplete="off"
        aria-label={bare ? label : undefined}
        aria-invalid={message !== null}
        aria-describedby={describedBy(id, { error: message, warning, hint })}
        data-testid={testId}
        data-field={field}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
    </FieldFrame>
  );
}

export interface TextAreaProps extends CommonFieldProps {
  value: string;
  onChange(value: string): void;
  rows?: number;
  placeholder?: string;
}

export function TextArea({
  label,
  value,
  onChange,
  hint,
  disabled,
  testId,
  autoFocus,
  rows = 3,
  placeholder,
  field,
  warning,
  bare,
}: TextAreaProps) {
  const id = useId();
  return (
    <FieldFrame bare={bare} label={label} id={id} hint={hint} warning={warning}>
      <textarea
        id={id}
        className="input textarea"
        rows={rows}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        aria-label={bare ? label : undefined}
        aria-describedby={describedBy(id, { warning, hint })}
        data-testid={testId}
        data-field={field}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
    </FieldFrame>
  );
}

// --- number -----------------------------------------------------------------

export interface NumberFieldProps extends CommonFieldProps, NumberRules {
  /** `null` means "not entered", which is not the same as 0. */
  value: number | null;
  /**
   * Called with the new value when the entry is a valid number, and with
   * `null` when the field is cleared. Never called for a half-typed or
   * out-of-range entry: the stored value stays as it was.
   */
  onChange(value: number | null): void;
  /** Unit shown after the box, e.g. "MVA". It is read out with the field. */
  unit?: string;
  placeholder?: string;
  /**
   * Error decided by the dialog (a rule across several fields, for example
   * "must be below the maximum"). Shown when the entry itself is a valid number.
   */
  error?: string | null;
}

export function NumberField({
  label,
  value,
  onChange,
  unit,
  hint,
  disabled,
  testId,
  autoFocus,
  placeholder,
  required,
  min,
  max,
  minExclusive,
  maxExclusive,
  allowed,
  rangeMessage,
  positive,
  integer,
  error,
  field,
  warning,
  bare,
}: NumberFieldProps) {
  const id = useId();
  const rules: NumberRules = { required, min, max, minExclusive, maxExclusive, allowed, rangeMessage, positive, integer };
  const [text, setText] = useState(() => formatNumberInput(value));
  const focused = useRef(false);

  // Follow the stored value when it changes from outside (undo, a preset),
  // but leave what the user is typing alone when it already means that value.
  useEffect(() => {
    setText((current) => {
      const parsed = parseNumberInput(current, {});
      const shown = parsed.kind === "value" ? parsed.value : parsed.kind === "empty" ? null : undefined;
      return shown === value ? current : formatNumberInput(value);
    });
  }, [value]);

  const parsed = parseNumberInput(text, rules);
  const message = parsed.kind === "invalid" ? parsed.message : (error ?? null);
  useFieldValidity(id, message !== null);
  // How the entry was read, while it is written another way than the plain form.
  const read = understoodAs(text);

  const change = (next: string) => {
    setText(next);
    const result = parseNumberInput(next, rules);
    if (result.kind === "value") {
      if (result.value !== value) onChange(result.value);
    } else if (result.kind === "empty") {
      if (value !== null) onChange(null);
    }
    // invalid: keep the last valid value in the draft
  };

  return (
    <FieldFrame bare={bare} label={label} id={id} hint={hint} error={message} warning={warning}>
      <div className="input-with-unit">
        <input
          id={id}
          className="input input-number"
          type="text"
          inputMode={integer ? "numeric" : "decimal"}
          value={text}
          placeholder={placeholder}
          disabled={disabled}
          spellCheck={false}
          autoComplete="off"
          aria-label={bare ? label : undefined}
          aria-invalid={message !== null}
          aria-describedby={[describedBy(id, { error: message, warning, hint, unit }), read === null ? null : `${id}-read`]
            .filter(Boolean)
            .join(" ") || undefined}
          data-testid={testId}
          data-field={field}
          data-empty={value === null && text.trim() === "" ? "" : undefined}
          data-autofocus={autoFocus ? "" : undefined}
          onChange={(event) => change(event.target.value)}
          onFocus={() => {
            focused.current = true;
          }}
          onBlur={() => {
            focused.current = false;
            // Tidy a valid entry ("1e3" -> "1000", " 5 " -> "5").
            const result = parseNumberInput(text, rules);
            if (result.kind === "value") setText(formatNumberInput(result.value));
            else if (result.kind === "empty") setText("");
          }}
        />
        {unit && (
          <span className="field-unit" id={`${id}-unit`}>
            {unit}
          </span>
        )}
      </div>
      {read !== null && (
        <div className="field-read" id={`${id}-read`} data-testid={testId ? `${testId}-read` : undefined}>
          Read as {read}
          {unit ? ` ${unit}` : ""}
        </div>
      )}
    </FieldFrame>
  );
}

// --- choice -----------------------------------------------------------------

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
  /** Heading the option stands under. Options of one group follow each other. */
  group?: string;
}

/** The options as the list shows them: one after the other, or under the headings of their groups. */
function optionElements<T extends string>(options: ReadonlyArray<SelectOption<T>>): ReactNode {
  const item = (option: SelectOption<T>) => (
    <option key={option.value} value={option.value} disabled={option.disabled}>
      {option.label}
    </option>
  );
  if (!options.some((option) => option.group)) return options.map(item);
  const parts: ReactNode[] = [];
  let index = 0;
  while (index < options.length) {
    const group = options[index]?.group;
    let end = index;
    while (end < options.length && options[end]?.group === group) end++;
    const items = options.slice(index, end).map(item);
    parts.push(group ? <optgroup key={`group-${index}`} label={group}>{items}</optgroup> : items);
    index = end;
  }
  return parts;
}

export interface SelectFieldProps<T extends string> extends CommonFieldProps {
  value: T;
  onChange(value: T): void;
  options: ReadonlyArray<SelectOption<T>>;
  /** Error decided by the dialog (a choice that does not go with another entry). */
  error?: string | null;
}

export function SelectField<T extends string>({
  label,
  value,
  onChange,
  options,
  hint,
  disabled,
  testId,
  autoFocus,
  error,
  field,
  warning,
  bare,
}: SelectFieldProps<T>) {
  const id = useId();
  const message = error ?? null;
  useFieldValidity(id, message !== null);
  return (
    <FieldFrame bare={bare} label={label} id={id} hint={hint} error={message} warning={warning}>
      <select
        id={id}
        className="input select"
        value={value}
        disabled={disabled}
        aria-label={bare ? label : undefined}
        aria-invalid={message !== null}
        aria-describedby={describedBy(id, { error: message, warning, hint })}
        data-testid={testId}
        data-field={field}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value as T)}
      >
        {optionElements(options)}
      </select>
    </FieldFrame>
  );
}

export interface CheckboxFieldProps extends CommonFieldProps {
  checked: boolean;
  onChange(checked: boolean): void;
}

export function CheckboxField({
  label,
  checked,
  onChange,
  hint,
  disabled,
  testId,
  autoFocus,
  field,
  warning,
  bare,
}: CheckboxFieldProps) {
  const id = useId();
  const box = (
    <input
      id={id}
      type="checkbox"
      checked={checked}
      disabled={disabled}
      aria-label={bare ? label : undefined}
      aria-describedby={describedBy(id, { warning, hint })}
      data-testid={testId}
      data-field={field}
      data-autofocus={autoFocus ? "" : undefined}
      onChange={(event) => onChange(event.target.checked)}
    />
  );
  if (bare) {
    return (
      <div className="field-cell">
        {box}
        <FieldMessages id={id} hint={hint} warning={warning} />
      </div>
    );
  }
  return (
    <div className="field-row field-row-checkbox">
      <span className="field-label" aria-hidden="true" />
      <div className="field-control">
        <label className="checkbox" htmlFor={id}>
          {box}
          <span>{label}</span>
        </label>
        <FieldMessages id={id} hint={hint} warning={warning} />
      </div>
    </div>
  );
}
