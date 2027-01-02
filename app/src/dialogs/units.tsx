// The unit of a setting, selected by the user (rules, section 11.2).
//
// A setting is stored as the number the user entered and the unit it was
// entered in; the engine converts. Changing the unit therefore changes what
// the stored number means. The list never does that silently: when a number
// is entered in the unit, the user is asked first. The number can be kept
// (it then reads in the new unit) or the change can be dropped. Converting
// the number is the engine's work and it offers no function for it yet, so
// the question says that the converted value has to be entered by the user.
import { ui, type PromptRequest } from "../store/ui";
import { SelectField, type SelectOption } from "./fields";
import type { UnitText } from "./labels";
import { formatNumberInput } from "./number";

/** The options of a unit list: every unit of the enumeration of the setting, in its order. */
export function unitOptions<T extends string>(texts: Record<T, UnitText>): SelectOption<T>[] {
  return (Object.keys(texts) as T[]).map((value) => ({ value, label: `${texts[value].label} (${texts[value].symbol})` }));
}

export interface UnitChange {
  /** What the unit belongs to, as the question names it: "the pickup", "the reach and the offset". */
  setting: string;
  from: UnitText;
  to: UnitText;
  /** The numbers entered in the unit; those not entered are left out. */
  numbers: readonly number[];
}

/**
 * The question to ask before the unit of a setting changes, or `null` when
 * none is needed: nothing is entered in the unit, so no number changes its
 * meaning.
 */
export function unitChangeQuestion(change: UnitChange): Omit<PromptRequest, "resolve"> | null {
  if (change.numbers.length === 0) return null;
  const values = change.numbers.map((value) => formatNumberInput(value)).join(", ");
  const one = change.numbers.length === 1;
  return {
    title: "Change the unit",
    message:
      `The unit of ${change.setting} changes from "${change.from.label}" to "${change.to.label}". ` +
      `${one ? "The number entered is" : "The numbers entered are"} not converted: ` +
      `${values} ${change.from.symbol} would be read as ${values} ${change.to.symbol}. ` +
      `Keep ${one ? "the number" : "the numbers"} only if ${one ? "it is" : "they are"} already in the new unit; ` +
      "otherwise change the unit and enter the converted value, or leave the unit as it is. " +
      "This version cannot convert a setting for the user.",
    buttons: [
      { id: "keep", label: one ? "Change the unit, keep the number" : "Change the unit, keep the numbers", primary: true },
      { id: "cancel", label: "Leave the unit as it is" },
    ],
    cancelId: "cancel",
    testId: "unit-change",
  };
}

export interface UnitSelectProps<T extends string> {
  label: string;
  /** Field path of the unit (`function.unit`, `function.voltageUnit`). */
  field: string;
  /** The unit selected; `null` while none is (a unit the engine gives no default). */
  value: T | null;
  texts: Record<T, UnitText>;
  /** What the unit belongs to, for the question: "the pickup". */
  setting: string;
  /** The numbers entered in this unit (`null` for one that is not entered). */
  numbers: ReadonlyArray<number | null>;
  onChange(unit: T): void;
  hint?: string;
}

/** The list of units of a setting. Asks before a change that gives an entered number another meaning. */
export function UnitSelect<T extends string>({ label, field, value, texts, setting, numbers, onChange, hint }: UnitSelectProps<T>) {
  const options: SelectOption<T | "">[] = unitOptions(texts);
  if (value === null) options.unshift({ value: "", label: "Not selected" });
  const change = async (next: T | "") => {
    if (next === "" || next === value) return;
    const entered = numbers.filter((number): number is number => number !== null);
    const question = value === null ? null : unitChangeQuestion({ setting, from: texts[value], to: texts[next], numbers: entered });
    if (question !== null && (await ui().ask(question)) !== "keep") return;
    onChange(next);
  };
  return (
    <SelectField<T | "">
      label={label}
      field={field}
      value={value ?? ""}
      options={options}
      onChange={(next) => void change(next)}
      hint={hint}
    />
  );
}
