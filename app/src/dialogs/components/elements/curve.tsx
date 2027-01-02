// The time characteristic of an overcurrent element (rules, section 14.1)
// and its tolerances (section 14.2).
//
// Which values a family of curves reads is the table of the rules, section
// 14.1; the engine does not hand it over yet, so `FAMILY_SETTINGS` repeats
// it to show a value only where its family reads it. No value is filled
// in: a time dial, a delay or a tolerance that is not entered stays empty,
// and the engine reports it as missing where a test needs it.
import type { CurveFamily, PickupTolerance, ProtectionElement, RelayPreset, TimeCurve, TimeTolerance } from "../../../engine/bindings";
import { EngineNumber } from "../../engineField";
import { copyOf, type EngineParts } from "../../engineParts";
import { FieldGroup, SelectField, type SelectOption } from "../../fields";
import { CURVE_FAMILY_LABELS, TOLERANCE_FORM_LABELS } from "../../labels";
import { PointTable } from "../../points";

type CurveSetting = "timeDial" | "definiteTimeS" | "referenceMultiple" | "equation" | "points";

/** The values each family reads (rules, section 14.1). A family not named here reads the time dial. */
const FAMILY_SETTINGS: Partial<Record<CurveFamily, readonly CurveSetting[]>> = {
  definiteTime: ["definiteTimeS"],
  i2t: ["definiteTimeS", "referenceMultiple"],
  parametric: ["timeDial", "equation"],
  custom: ["points"],
};

const settingsOf = (family: CurveFamily): readonly CurveSetting[] => FAMILY_SETTINGS[family] ?? ["timeDial"];

/** The families of the list: those of the preset of the relay first, under its name, then the others. */
export function familyOptions(preset: RelayPreset | null): SelectOption<CurveFamily | "">[] {
  const all = Object.keys(CURVE_FAMILY_LABELS) as CurveFamily[];
  const none: SelectOption<CurveFamily | ""> = { value: "", label: "No curve entered" };
  if (preset === null || preset.curveFamilies.length === 0) {
    return [none, ...all.map((family) => ({ value: family, label: CURVE_FAMILY_LABELS[family] }))];
  }
  const own = all.filter((family) => preset.curveFamilies.includes(family));
  const others = all.filter((family) => !preset.curveFamilies.includes(family));
  return [
    none,
    ...own.map((family) => ({ value: family, label: CURVE_FAMILY_LABELS[family], group: `Curves of ${preset.label}` })),
    ...others.map((family) => ({ value: family, label: CURVE_FAMILY_LABELS[family], group: "Other curves" })),
  ];
}

export function CurveFields({
  curve,
  onChange,
  parts,
  preset,
}: {
  curve: TimeCurve | null;
  onChange(next: TimeCurve | null): void;
  parts: EngineParts | null;
  preset: RelayPreset | null;
}) {
  const shown = new Set(curve === null ? [] : settingsOf(curve.family));
  const changeFamily = (family: CurveFamily | "") => {
    if (!parts) return;
    if (family === "") return onChange(null);
    const next: TimeCurve = { ...(curve ?? copyOf(parts.curve)), family };
    // The constants of an equation exist only with the family that reads them.
    if (settingsOf(family).includes("equation")) next.equation ??= copyOf(parts.equation);
    onChange(next);
  };
  return (
    <FieldGroup title="Time characteristic" field="function.curve">
      <SelectField<CurveFamily | "">
        label="Curve"
        field="function.curve.family"
        value={curve?.family ?? ""}
        options={familyOptions(preset)}
        disabled={parts === null}
        onChange={changeFamily}
        hint={curve === null ? "Without a curve the element has no operating time on record." : undefined}
      />
      {curve !== null && (
        <>
          {shown.has("timeDial") && (
            <EngineNumber path="function.curve.timeDial" value={curve.timeDial} onChange={(timeDial) => onChange({ ...curve, timeDial })} />
          )}
          {shown.has("definiteTimeS") && (
            <EngineNumber
              path="function.curve.definiteTimeS"
              value={curve.definiteTimeS}
              onChange={(definiteTimeS) => onChange({ ...curve, definiteTimeS })}
              hint={curve.family === "definiteTime" ? "Enter 0 for an element without intentional delay." : "The time at the reference multiple."}
            />
          )}
          {shown.has("referenceMultiple") && (
            <EngineNumber
              path="function.curve.referenceMultiple"
              value={curve.referenceMultiple}
              onChange={(referenceMultiple) => onChange({ ...curve, referenceMultiple })}
            />
          )}
          {shown.has("equation") && curve.equation !== null && (
            <>
              <EngineNumber
                path="function.curve.equation.a"
                value={curve.equation.a}
                onChange={(a) => onChange({ ...curve, equation: curve.equation && { ...curve.equation, a } })}
              />
              <EngineNumber
                path="function.curve.equation.b"
                value={curve.equation.b}
                onChange={(b) => onChange({ ...curve, equation: curve.equation && { ...curve.equation, b } })}
              />
              <EngineNumber
                path="function.curve.equation.p"
                value={curve.equation.p}
                onChange={(p) => onChange({ ...curve, equation: curve.equation && { ...curve.equation, p } })}
              />
            </>
          )}
          {shown.has("points") && (
            <>
              <h4 className="field-subtitle">Points of the published curve</h4>
              <PointTable
                field="function.curve.points"
                caption="Points of the curve"
                columns={[{ key: "multiple" }, { key: "timeS" }]}
                points={curve.points}
                onChange={(points) => onChange({ ...curve, points })}
                emptyText="No point is entered."
              />
              <h4 className="field-subtitle">Fastest operating times, where the manufacturer publishes a band</h4>
              <PointTable
                field="function.curve.pointsLower"
                caption="Points of the fastest operating times"
                columns={[{ key: "multiple" }, { key: "timeS" }]}
                points={curve.pointsLower}
                onChange={(pointsLower) => onChange({ ...curve, pointsLower })}
                emptyText="No fastest times are entered: the time tolerance is applied to the points above."
              />
            </>
          )}
        </>
      )}
    </FieldGroup>
  );
}

/** The tolerances of the pickup and of the operating time. */
export function ToleranceFields({
  element,
  update,
  parts,
}: {
  element: ProtectionElement;
  update(patch: Partial<ProtectionElement>): void;
  parts: EngineParts | null;
}) {
  const pickup = element.pickupTolerance;
  const time = element.timeTolerance;
  const pickupOptions: SelectOption<PickupTolerance["type"] | "">[] = [
    { value: "", label: "Not entered" },
    { value: "percent", label: TOLERANCE_FORM_LABELS.percent },
    { value: "band", label: TOLERANCE_FORM_LABELS.band },
  ];
  // The time tolerance exists once one of its two terms is entered, and is gone when both are empty again.
  const setTime = (patch: Partial<TimeTolerance>) => {
    if (!parts) return;
    const next = { ...(time ?? copyOf(parts.timeTolerance)), ...patch };
    update({ timeTolerance: next.minusPercent === null && next.minusSeconds === null ? null : next });
  };
  return (
    <>
      <FieldGroup
        title="Pickup tolerance"
        field="pickupTolerance"
        description="Read where the lowest pickup of the element decides. A tolerance that is not entered is never taken as zero."
      >
        <SelectField<PickupTolerance["type"] | "">
          label="Stated as"
          field="pickupTolerance.type"
          value={pickup?.type ?? ""}
          options={pickupOptions}
          disabled={parts === null}
          onChange={(type) => {
            if (!parts) return;
            update({ pickupTolerance: type === "" ? null : copyOf(parts.pickupTolerance[type]) });
          }}
        />
        {pickup?.type === "percent" && (
          <>
            <EngineNumber
              path="pickupTolerance.minusPercent"
              value={pickup.minusPercent}
              onChange={(minusPercent) => update({ pickupTolerance: { ...pickup, minusPercent } })}
              hint="Enter 0 for an element without tolerance on the low side."
            />
            <EngineNumber
              path="pickupTolerance.plusPercent"
              value={pickup.plusPercent}
              onChange={(plusPercent) => update({ pickupTolerance: { ...pickup, plusPercent } })}
            />
          </>
        )}
        {pickup?.type === "band" && (
          <>
            <EngineNumber
              path="pickupTolerance.noTripMultiple"
              value={pickup.noTripMultiple}
              onChange={(noTripMultiple) => update({ pickupTolerance: { ...pickup, noTripMultiple } })}
              hint="The element does not trip below this multiple of its setting."
            />
            <EngineNumber
              path="pickupTolerance.mustTripMultiple"
              value={pickup.mustTripMultiple}
              onChange={(mustTripMultiple) => update({ pickupTolerance: { ...pickup, mustTripMultiple } })}
              hint="The element trips above this multiple of its setting."
            />
          </>
        )}
      </FieldGroup>
      <FieldGroup
        title="Time tolerance"
        field="timeTolerance"
        description="Both terms are applied together. A manufacturer who states one of them has the other entered as 0."
      >
        <EngineNumber
          path="timeTolerance.minusPercent"
          value={time?.minusPercent ?? null}
          onChange={(minusPercent) => setTime({ minusPercent })}
          disabled={parts === null}
        />
        <EngineNumber
          path="timeTolerance.minusSeconds"
          value={time?.minusSeconds ?? null}
          onChange={(minusSeconds) => setTime({ minusSeconds })}
          disabled={parts === null}
        />
      </FieldGroup>
    </>
  );
}
