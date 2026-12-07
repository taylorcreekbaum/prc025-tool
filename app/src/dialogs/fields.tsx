// Form fields for property dialogs. Every field has a visible label tied to
// its control, an optional hint and an inline error message.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useFieldValidity } from "./Dialog";
import { formatNumberInput, parseNumberInput, type NumberRules } from "./number";

export { formatNumberInput, parseNumberInput } from "./number";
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
}

// --- layout -----------------------------------------------------------------

/** A titled group of fields. */
export function FieldGroup({
  title,
  description,
  children,
}: {
  title: string;
  description?: ReactNode;
  children: ReactNode;
}) {
  return (
    <fieldset className="field-group">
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
  children,
}: {
  label: ReactNode;
  htmlFor?: string;
  hint?: ReactNode;
  error?: string | null;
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
        {error && (
          <div className="field-error" role="alert" id={htmlFor ? `${htmlFor}-error` : undefined}>
            {error}
          </div>
        )}
        {hint && !error && (
          <div className="field-hint" id={htmlFor ? `${htmlFor}-hint` : undefined}>
            {hint}
          </div>
        )}
      </div>
    </div>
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
}: TextFieldProps) {
  const id = useId();
  const message = error ?? (required && value.trim() === "" ? "Enter a value." : null);
  useFieldValidity(id, message !== null);
  return (
    <FieldRow label={label} htmlFor={id} hint={hint} error={message}>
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
        aria-invalid={message !== null}
        aria-describedby={message ? `${id}-error` : hint ? `${id}-hint` : undefined}
        data-testid={testId}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
    </FieldRow>
  );
}

export interface TextAreaProps extends CommonFieldProps {
  value: string;
  onChange(value: string): void;
  rows?: number;
  placeholder?: string;
}

export function TextArea({ label, value, onChange, hint, disabled, testId, autoFocus, rows = 3, placeholder }: TextAreaProps) {
  const id = useId();
  return (
    <FieldRow label={label} htmlFor={id} hint={hint}>
      <textarea
        id={id}
        className="input textarea"
        rows={rows}
        value={value}
        placeholder={placeholder}
        disabled={disabled}
        aria-describedby={hint ? `${id}-hint` : undefined}
        data-testid={testId}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
    </FieldRow>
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
  /** Unit shown after the box, e.g. "MVA". */
  unit?: string;
  placeholder?: string;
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
  positive,
  integer,
}: NumberFieldProps) {
  const id = useId();
  const rules: NumberRules = { required, min, max, positive, integer };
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
  const message = parsed.kind === "invalid" ? parsed.message : null;
  useFieldValidity(id, message !== null);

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
    <FieldRow label={label} htmlFor={id} hint={hint} error={message}>
      <div className="input-with-unit">
        <input
          id={id}
          className="input input-number"
          type="text"
          inputMode="decimal"
          value={text}
          placeholder={placeholder}
          disabled={disabled}
          spellCheck={false}
          autoComplete="off"
          aria-invalid={message !== null}
          aria-describedby={message ? `${id}-error` : hint ? `${id}-hint` : undefined}
          data-testid={testId}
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
          <span className="field-unit" aria-hidden="true">
            {unit}
          </span>
        )}
      </div>
    </FieldRow>
  );
}

// --- choice -----------------------------------------------------------------

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
}

export interface SelectFieldProps<T extends string> extends CommonFieldProps {
  value: T;
  onChange(value: T): void;
  options: ReadonlyArray<SelectOption<T>>;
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
}: SelectFieldProps<T>) {
  const id = useId();
  return (
    <FieldRow label={label} htmlFor={id} hint={hint}>
      <select
        id={id}
        className="input select"
        value={value}
        disabled={disabled}
        aria-describedby={hint ? `${id}-hint` : undefined}
        data-testid={testId}
        data-autofocus={autoFocus ? "" : undefined}
        onChange={(event) => onChange(event.target.value as T)}
      >
        {options.map((option) => (
          <option key={option.value} value={option.value} disabled={option.disabled}>
            {option.label}
          </option>
        ))}
      </select>
    </FieldRow>
  );
}

export interface CheckboxFieldProps extends CommonFieldProps {
  checked: boolean;
  onChange(checked: boolean): void;
}

export function CheckboxField({ label, checked, onChange, hint, disabled, testId, autoFocus }: CheckboxFieldProps) {
  const id = useId();
  return (
    <div className="field-row field-row-checkbox">
      <span className="field-label" aria-hidden="true" />
      <div className="field-control">
        <label className="checkbox" htmlFor={id}>
          <input
            id={id}
            type="checkbox"
            checked={checked}
            disabled={disabled}
            aria-describedby={hint ? `${id}-hint` : undefined}
            data-testid={testId}
            data-autofocus={autoFocus ? "" : undefined}
            onChange={(event) => onChange(event.target.checked)}
          />
          <span>{label}</span>
        </label>
        {hint && (
          <div className="field-hint" id={`${id}-hint`}>
            {hint}
          </div>
        )}
      </div>
    </div>
  );
}
