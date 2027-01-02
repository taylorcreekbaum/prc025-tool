// The settings of a distance element (rules, section 12.1): the shape, its
// lengths in the unit the user selects, its angles, blinders and load
// encroachment, with a sketch of the characteristic as it is entered.
//
// Which settings a shape has is the table of the rules, section 12.1; the
// engine does not hand it over yet, so `SHAPE_SETTINGS` repeats it to show
// a setting only where its shape reads it. The sketch is drawn by the
// engine from what is entered.
import type { DistanceShape, ElementFunction, LoadEncroachment } from "../../../engine/bindings";
import { EngineNumber, useSpecLookup } from "../../engineField";
import { copyOf, type EngineParts } from "../../engineParts";
import { useDistanceOutline } from "../../engineQueries";
import { CheckboxField, FieldGroup, SelectField, type SelectOption } from "../../fields";
import {
  BLINDER_MEASURE_LABELS,
  DISTANCE_SHAPE_LABELS,
  IMPEDANCE_UNIT_TEXTS,
  LOAD_ENCROACHMENT_LABELS,
  OFFSET_FORM_LABELS,
} from "../../labels";
import { PointTable } from "../../points";
import { RxSketch } from "../../RxSketch";
import { UnitSelect } from "../../units";
import { EnumField } from "../frame";

export type DistanceFunction = Extract<ElementFunction, { type: "distance" }>;

type ShapeSetting = "offsetForm" | "reach" | "offset" | "resistiveReach" | "mtaDeg" | "comparatorAngleDeg" | "polygon";

/** The settings each shape reads (rules, section 12.1). */
const SHAPE_SETTINGS: Record<DistanceShape, readonly ShapeSetting[]> = {
  mho: ["offsetForm", "reach", "offset", "mtaDeg"],
  lens: ["offsetForm", "reach", "offset", "mtaDeg", "comparatorAngleDeg"],
  quadrilateral: ["reach", "offset", "resistiveReach", "mtaDeg"],
  polygon: ["polygon"],
};

/** The numbers of a distance element that are entered in the unit of its settings. */
export function distanceLengths(fn: DistanceFunction): Array<number | null> {
  const encroachment = fn.loadEncroachment;
  return [
    fn.reach,
    fn.offset,
    fn.resistiveReach,
    fn.blinders?.resistiveReach ?? null,
    encroachment?.type === "impedanceArc" ? encroachment.reach : null,
    encroachment?.type === "resistiveReach" ? encroachment.resistiveReach : null,
    ...fn.polygon.flatMap((point) => [point.r, point.x]),
  ];
}

export function DistanceFields({
  fn,
  onChange,
  parts,
}: {
  fn: DistanceFunction;
  onChange(next: DistanceFunction): void;
  parts: EngineParts | null;
}) {
  const set = (patch: Partial<DistanceFunction>) => onChange({ ...fn, ...patch });
  const specOf = useSpecLookup();
  const shown = new Set(SHAPE_SETTINGS[fn.shape]);
  const unit = IMPEDANCE_UNIT_TEXTS[fn.unit].symbol;
  const { type: _type, ...settings } = fn;
  const { outline, error } = useDistanceOutline(settings);
  const encroachment = fn.loadEncroachment;
  const encroachmentOptions: SelectOption<LoadEncroachment["type"] | "">[] = [
    { value: "", label: "None" },
    { value: "impedanceArc", label: LOAD_ENCROACHMENT_LABELS.impedanceArc },
    { value: "resistiveReach", label: LOAD_ENCROACHMENT_LABELS.resistiveReach },
  ];

  return (
    <div className="distance-fields">
      <div className="distance-settings">
        <FieldGroup title="Characteristic" field="function">
          <EnumField label="Shape" field="function.shape" value={fn.shape} labels={DISTANCE_SHAPE_LABELS} onChange={(shape) => set({ shape })} />
          <UnitSelect
            label="Unit of the settings"
            field="function.unit"
            value={fn.unit}
            texts={IMPEDANCE_UNIT_TEXTS}
            setting="the reaches of this element"
            numbers={distanceLengths(fn)}
            onChange={(next) => set({ unit: next })}
          />
          {shown.has("offsetForm") && (
            <EnumField
              label="Entered as"
              field="function.offsetForm"
              value={fn.offsetForm}
              labels={OFFSET_FORM_LABELS}
              onChange={(offsetForm) => set({ offsetForm })}
            />
          )}
          {shown.has("reach") && <EngineNumber path="function.reach" unit={unit} value={fn.reach} onChange={(reach) => set({ reach })} />}
          {shown.has("offset") && (
            <EngineNumber
              path="function.offset"
              unit={unit}
              value={fn.offset}
              onChange={(offset) => set({ offset })}
              hint="Enter 0 for a characteristic through the origin. An empty box is not read as 0."
            />
          )}
          {shown.has("resistiveReach") && (
            <EngineNumber path="function.resistiveReach" unit={unit} value={fn.resistiveReach} onChange={(resistiveReach) => set({ resistiveReach })} />
          )}
          {shown.has("mtaDeg") && <EngineNumber path="function.mtaDeg" value={fn.mtaDeg} onChange={(mtaDeg) => set({ mtaDeg })} />}
          {shown.has("comparatorAngleDeg") && (
            <EngineNumber
              path="function.comparatorAngleDeg"
              value={fn.comparatorAngleDeg}
              onChange={(comparatorAngleDeg) => set({ comparatorAngleDeg })}
            />
          )}
          {shown.has("polygon") && (
            <PointTable
              field="function.polygon"
              caption="Corners of the polygon"
              columns={[
                { key: "r", unit },
                { key: "x", unit },
              ]}
              points={fn.polygon}
              onChange={(polygon) => set({ polygon })}
              emptyText="No corner is entered. The corners are joined in the order entered, the last to the first."
            />
          )}
        </FieldGroup>

        <FieldGroup title="Blinders" field="function.blinders">
          <CheckboxField
            label="The element has blinders"
            testId="blinders-entered"
            checked={fn.blinders !== null}
            disabled={parts === null}
            onChange={(entered) => set({ blinders: entered && parts ? copyOf(parts.blinders) : null })}
          />
          {fn.blinders !== null && (
            <>
              <EngineNumber
                path="function.blinders.resistiveReach"
                unit={unit}
                value={fn.blinders.resistiveReach}
                onChange={(resistiveReach) => set({ blinders: fn.blinders && { ...fn.blinders, resistiveReach } })}
              />
              <EngineNumber
                path="function.blinders.angleDeg"
                value={fn.blinders.angleDeg}
                onChange={(angleDeg) => set({ blinders: fn.blinders && { ...fn.blinders, angleDeg } })}
              />
              <EnumField
                label="Reach measured"
                field="function.blinders.measure"
                value={fn.blinders.measure}
                labels={BLINDER_MEASURE_LABELS}
                onChange={(measure) => set({ blinders: fn.blinders && { ...fn.blinders, measure } })}
              />
            </>
          )}
        </FieldGroup>

        <FieldGroup title="Load encroachment" field="function.loadEncroachment">
          <SelectField<LoadEncroachment["type"] | "">
            label="Entered as"
            field="function.loadEncroachment.type"
            value={encroachment?.type ?? ""}
            options={encroachmentOptions}
            disabled={parts === null}
            onChange={(type) => {
              if (!parts) return;
              set({ loadEncroachment: type === "" ? null : copyOf(parts.loadEncroachment[type]) });
            }}
          />
          {encroachment?.type === "impedanceArc" && (
            <>
              <EngineNumber
                path="function.loadEncroachment.reach"
                unit={unit}
                value={encroachment.reach}
                onChange={(reach) => set({ loadEncroachment: { ...encroachment, reach } })}
              />
              <EngineNumber
                path="function.loadEncroachment.positiveAngleDeg"
                value={encroachment.positiveAngleDeg}
                onChange={(positiveAngleDeg) => set({ loadEncroachment: { ...encroachment, positiveAngleDeg } })}
              />
              <EngineNumber
                path="function.loadEncroachment.negativeAngleDeg"
                value={encroachment.negativeAngleDeg}
                onChange={(negativeAngleDeg) => set({ loadEncroachment: { ...encroachment, negativeAngleDeg } })}
              />
            </>
          )}
          {encroachment?.type === "resistiveReach" && (
            <>
              <EngineNumber
                path="function.loadEncroachment.resistiveReach"
                unit={unit}
                value={encroachment.resistiveReach}
                onChange={(resistiveReach) => set({ loadEncroachment: { ...encroachment, resistiveReach } })}
              />
              <EngineNumber
                path="function.loadEncroachment.angleDeg"
                value={encroachment.angleDeg}
                onChange={(angleDeg) => set({ loadEncroachment: { ...encroachment, angleDeg } })}
              />
            </>
          )}
        </FieldGroup>
      </div>
      <RxSketch
        outline={outline}
        error={error}
        unit={unit}
        labelOf={(path) => specOf(path)?.label ?? (path === "function.polygon" ? "Corners of the polygon" : path)}
      />
    </div>
  );
}
