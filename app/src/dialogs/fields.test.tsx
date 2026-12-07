// What the form fields write into the page: how a control is named and
// described for assistive technology, and how errors, warnings and the
// table-cell form show. Rendered to markup, so no browser is needed.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { CheckboxField, DerivedValue, FieldTable, NumberField, SelectField, TextArea, TextField } from "./fields";

const nothing = () => undefined;

/** The first tag with this name, and one of its attributes. */
function attribute(markup: string, tag: string, name: string): string | null {
  const open = new RegExp(`<${tag}\\b[^>]*>`).exec(markup)?.[0] ?? "";
  return new RegExp(`\\s${name}="([^"]*)"`).exec(open)?.[1] ?? null;
}

/** The text of the element with this id. */
function textOf(markup: string, id: string): string | null {
  return new RegExp(`id="${id}"[^>]*>([^<]*)<`).exec(markup)?.[1] ?? null;
}

describe("a number field", () => {
  it("is read out with its unit: the unit describes the input and is not hidden", () => {
    const markup = renderToStaticMarkup(<NumberField label="Rating" unit="MVA" value={903} onChange={nothing} />);
    const id = attribute(markup, "input", "id")!;
    expect(markup).toContain(`<label class="field-label" for="${id}">Rating</label>`);
    expect(attribute(markup, "input", "aria-describedby")).toBe(`${id}-unit`);
    expect(textOf(markup, `${id}-unit`)).toBe("MVA");
    expect(markup).not.toContain("aria-hidden");
    expect(attribute(markup, "input", "value")).toBe("903");
    expect(attribute(markup, "input", "aria-invalid")).toBe("false");
  });

  it("names the value it edits, so a finding can lead to it", () => {
    const markup = renderToStaticMarkup(<NumberField label="Impedance" field="zPercent" value={null} onChange={nothing} />);
    expect(attribute(markup, "input", "data-field")).toBe("zPercent");
    // Not entered is an empty box, not 0.
    expect(attribute(markup, "input", "value")).toBe("");
  });

  it("shows an error decided by the dialog, described with the unit, and marks the row", () => {
    const markup = renderToStaticMarkup(
      <NumberField label="LV voltage" unit="kV" value={400} onChange={nothing} error="Must be below the HV voltage." hint="Line to line." />,
    );
    const id = attribute(markup, "input", "id")!;
    expect(attribute(markup, "input", "aria-invalid")).toBe("true");
    expect(attribute(markup, "input", "aria-describedby")).toBe(`${id}-unit ${id}-error`);
    expect(textOf(markup, `${id}-error`)).toBe("Must be below the HV voltage.");
    expect(markup).toContain("field-row-invalid");
    // The hint gives way to the error.
    expect(markup).not.toContain("Line to line.");
  });

  it("puts its own check of the entry before the dialog's", () => {
    const markup = renderToStaticMarkup(
      <NumberField label="Count" value={-2} positive onChange={nothing} error="Does not match the other entry." />,
    );
    expect(attribute(markup, "input", "aria-invalid")).toBe("true");
    expect(markup).not.toContain("Does not match the other entry.");
    expect(markup).toContain('role="alert"');
  });

  it("shows a warning without calling the entry invalid", () => {
    const markup = renderToStaticMarkup(
      <NumberField label="Pickup" unit="A" value={12} onChange={nothing} warning="Above the CT rating." hint="Secondary amperes." />,
    );
    const id = attribute(markup, "input", "id")!;
    expect(attribute(markup, "input", "aria-invalid")).toBe("false");
    expect(attribute(markup, "input", "aria-describedby")).toBe(`${id}-unit ${id}-warning ${id}-hint`);
    expect(textOf(markup, `${id}-warning`)).toBe("Above the CT rating.");
    expect(markup).not.toContain("field-row-invalid");
    expect(markup).not.toContain('role="alert"');
  });

  it("fits a table cell: no label row, the label is the name of the input", () => {
    const markup = renderToStaticMarkup(
      <NumberField bare label="Point 3 current" unit="A" value={5} onChange={nothing} error="Must rise from point to point." />,
    );
    const id = attribute(markup, "input", "id")!;
    expect(markup).not.toContain("<label");
    expect(markup).not.toContain("field-row ");
    expect(markup.startsWith('<div class="field-cell field-row-invalid">')).toBe(true);
    expect(attribute(markup, "input", "aria-label")).toBe("Point 3 current");
    expect(attribute(markup, "input", "aria-describedby")).toBe(`${id}-unit ${id}-error`);
    expect(textOf(markup, `${id}-error`)).toBe("Must rise from point to point.");
  });
});

describe("the other fields", () => {
  it("a choice takes an error and a warning from the dialog like a number does", () => {
    const options = [
      { value: "wye", label: "Wye" },
      { value: "delta", label: "Delta" },
    ] as const;
    const wrong = renderToStaticMarkup(
      <SelectField label="Connection" field="connection" value="delta" options={options} onChange={nothing} error="Does not go with the vector group." />,
    );
    const id = attribute(wrong, "select", "id")!;
    expect(attribute(wrong, "select", "aria-invalid")).toBe("true");
    expect(attribute(wrong, "select", "aria-describedby")).toBe(`${id}-error`);
    expect(attribute(wrong, "select", "data-field")).toBe("connection");
    const doubtful = renderToStaticMarkup(
      <SelectField label="Connection" value="delta" options={options} onChange={nothing} warning="Unusual for this relay." />,
    );
    expect(attribute(doubtful, "select", "aria-invalid")).toBe("false");
    expect(doubtful).toContain("Unusual for this relay.");
  });

  it("text, long text and a tick box have a table-cell form with the label as their name", () => {
    const text = renderToStaticMarkup(<TextField bare label="Revision note" value="" onChange={nothing} />);
    expect(attribute(text, "input", "aria-label")).toBe("Revision note");
    expect(text).not.toContain("<label");
    const area = renderToStaticMarkup(<TextArea bare label="Justification" value="" onChange={nothing} />);
    expect(attribute(area, "textarea", "aria-label")).toBe("Justification");
    const box = renderToStaticMarkup(<CheckboxField bare label="Enabled" checked onChange={nothing} />);
    expect(attribute(box, "input", "aria-label")).toBe("Enabled");
    expect(box).not.toContain("<label");
    // In a row the visible label is the name; no second one is added.
    const row = renderToStaticMarkup(<TextField label="Name" value="G1" onChange={nothing} />);
    expect(attribute(row, "input", "aria-label")).toBeNull();
  });

  it("a required text that is empty is an error; an error from the dialog shows on a filled one", () => {
    const empty = renderToStaticMarkup(<TextField label="Name" value="  " required onChange={nothing} />);
    expect(attribute(empty, "input", "aria-invalid")).toBe("true");
    expect(empty).toContain("Enter a value.");
    const taken = renderToStaticMarkup(
      <TextField label="Name" value="G1" required onChange={nothing} error="Another component already has this name." />,
    );
    expect(taken).toContain("Another component already has this name.");
  });

  it("a derived value shows a dash until there is one, and its unit only with a value", () => {
    const without = renderToStaticMarkup(<DerivedValue label="Base current" value={null} unit="A" />);
    expect(without).toContain("–");
    expect(without).not.toContain("field-unit");
    const withValue = renderToStaticMarkup(<DerivedValue label="Base current" value="23 694" unit="A" />);
    expect(withValue).toContain("23 694");
    expect(withValue).toContain('<span class="field-unit">A</span>');
  });
});

describe("a table of fields", () => {
  it("has a caption for assistive technology, column headings, and the rows it is given", () => {
    const markup = renderToStaticMarkup(
      <FieldTable caption="Time-current points" columns={["Point", "Current", "Time", ""]}>
        <tr>
          <th scope="row">1</th>
          <td>
            <NumberField bare label="Point 1 current" unit="A" value={2} onChange={nothing} />
          </td>
          <td>
            <NumberField bare label="Point 1 time" unit="s" value={10} onChange={nothing} />
          </td>
          <td>
            <button type="button">Remove</button>
          </td>
        </tr>
      </FieldTable>,
    );
    expect(markup.startsWith('<table class="field-table"><caption class="sr-only">Time-current points</caption>')).toBe(true);
    expect(markup).toContain('<th scope="col">Point</th><th scope="col">Current</th><th scope="col">Time</th><td></td>');
    expect(markup).toContain('<tbody><tr><th scope="row">1</th>');
    expect((markup.match(/class="field-cell"/g) ?? []).length).toBe(2);
    expect(markup).toContain('aria-label="Point 1 time"');
  });
});
