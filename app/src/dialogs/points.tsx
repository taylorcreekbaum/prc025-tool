// A small table of points: the points of a time curve, of a capability
// curve, of a restraint characteristic, the corners of a polygon.
//
// Every cell is a number of the project and is drawn from the engine's
// description of it (engineField.tsx): its range is enforced in the cell.
// A point of the project file always has both of its numbers, so a row that
// is not complete is not a point yet: its empty cell asks for a value and
// the dialog cannot be confirmed until the row is filled or removed.
//
// Rows copied from a spreadsheet can be pasted into a cell: they fill the
// table from that row on (`parsePastedTable`). Numbers are read as in every
// number field, so a decimal comma is understood.
import { useRef, useState, type ClipboardEvent } from "react";
import { EngineNumber, useSpecLookup } from "./engineField";
import { parseNumberInput } from "./number";

/** What was pasted, read as a table of numbers. */
export type PastedTable =
  /** Not a table: one value, or nothing. The box takes it as typed text. */
  | { kind: "single" }
  | { kind: "rows"; rows: number[][] }
  | { kind: "error"; message: string };

/**
 * Read text copied from a spreadsheet as rows of `columns` numbers. Cells
 * are separated by tabs (a spreadsheet), else by semicolons, else by
 * blanks; a first row that holds no number is a heading and is skipped;
 * empty rows are skipped. One column of numbers is also accepted (it fills
 * one column of the table). Any other row is an error and nothing is
 * pasted: half a table is worse than none.
 */
export function parsePastedTable(text: string, columns: number): PastedTable {
  const lines = text.split(/\r\n|\r|\n/).filter((line) => line.trim() !== "");
  if (lines.length === 0) return { kind: "single" };
  const separator = lines.some((line) => line.includes("\t")) ? /\t/ : lines.some((line) => line.includes(";")) ? /;/ : /\s+/;
  const cells = lines.map((line) => line.trim().split(separator).map((cell) => cell.trim()));
  if (cells.length === 1 && (cells[0]?.length ?? 0) <= 1) return { kind: "single" };
  const numberOf = (cell: string) => {
    const parsed = parseNumberInput(cell);
    return parsed.kind === "value" ? parsed.value : null;
  };
  const rows: number[][] = [];
  for (const [index, line] of cells.entries()) {
    const values = line.map(numberOf);
    // A heading: the first row, with no number in it.
    if (index === 0 && values.every((value) => value === null)) continue;
    if (line.length > columns || values.some((value) => value === null)) {
      return {
        kind: "error",
        message: `Row ${index + 1} of what was pasted is not ${columns === 2 ? "two numbers" : `${columns} numbers`}. Nothing was pasted.`,
      };
    }
    rows.push(values as number[]);
  }
  if (rows.length === 0) return { kind: "single" };
  const width = rows[0]?.length ?? 0;
  if (rows.some((row) => row.length !== width)) {
    return { kind: "error", message: "The rows that were pasted do not all have the same number of values. Nothing was pasted." };
  }
  return { kind: "rows", rows };
}

export interface PointColumn<K extends string> {
  /** Key of the number in a point: `timeS`, `multiple`, `r`. */
  key: K;
  /** Replaces the unit of the engine's description (the unit the user selected for the setting). */
  unit?: string;
}

interface Row<K extends string> {
  id: number;
  values: Record<K, number | null>;
}

export interface PointTableProps<K extends string> {
  /** Field path of the list: `function.curve.points`. The cells are at `<field>[n].<key>`. */
  field: string;
  /** What the table holds, for assistive technology and the buttons: "points of the curve". */
  caption: string;
  columns: readonly [PointColumn<K>, PointColumn<K>];
  points: ReadonlyArray<Record<K, number>>;
  onChange(points: Array<Record<K, number>>): void;
  /** Shown while the table has no row. */
  emptyText: string;
}

const complete = <K extends string>(row: Row<K>, keys: readonly K[]): row is Row<K> & { values: Record<K, number> } =>
  keys.every((key) => row.values[key] !== null);

/** A table of points of two numbers each: see the top of this file. */
export function PointTable<K extends string>({ field, caption, columns, points, onChange, emptyText }: PointTableProps<K>) {
  const specOf = useSpecLookup();
  const keys = columns.map((column) => column.key) as [K, K];
  const nextId = useRef(0);
  const toRows = (list: ReadonlyArray<Record<K, number>>): Row<K>[] =>
    list.map((point) => ({ id: nextId.current++, values: { ...point } as Record<K, number | null> }));
  const [rows, setRows] = useState<Row<K>[]>(() => toRows(points));
  const [pasteMessage, setPasteMessage] = useState<{ text: string; error: boolean } | null>(null);

  // The complete rows are the points of the project. When the list changes
  // from outside (a preset filled it in), the rows follow it.
  const emitted = useRef(JSON.stringify(points));
  const given = JSON.stringify(points);
  if (given !== emitted.current) {
    emitted.current = given;
    setRows(toRows(points));
  }

  const store = (next: Row<K>[]) => {
    setRows(next);
    const list = next.filter((row) => complete(row, keys)).map((row) => ({ ...row.values }) as Record<K, number>);
    const text = JSON.stringify(list);
    if (text !== emitted.current) {
      emitted.current = text;
      onChange(list);
    }
  };

  const setCell = (id: number, key: K, value: number | null) =>
    store(rows.map((row) => (row.id === id ? { ...row, values: { ...row.values, [key]: value } } : row)));

  const emptyRow = (): Row<K> => ({
    id: nextId.current++,
    values: Object.fromEntries(keys.map((key) => [key, null])) as Record<K, number | null>,
  });

  const paste = (event: ClipboardEvent<HTMLTableElement>) => {
    const target = event.target as HTMLElement;
    const cell = target.closest<HTMLElement>("[data-point-row]");
    if (!cell) return;
    const pasted = parsePastedTable(event.clipboardData.getData("text/plain"), keys.length);
    if (pasted.kind === "single") return;
    event.preventDefault();
    if (pasted.kind === "error") {
      setPasteMessage({ text: pasted.message, error: true });
      return;
    }
    const startRow = Number(cell.dataset.pointRow);
    const startColumn = pasted.rows[0]?.length === keys.length ? 0 : Number(cell.dataset.pointColumn);
    const next = rows.map((row) => ({ ...row, values: { ...row.values } }));
    for (const [offset, values] of pasted.rows.entries()) {
      const index = startRow + offset;
      while (next.length <= index) next.push(emptyRow());
      const row = next[index];
      if (!row) continue;
      for (const [column, value] of values.entries()) {
        const key = keys[startColumn + column];
        if (key !== undefined) row.values[key] = value;
      }
    }
    store(next);
    setPasteMessage({
      text: `${pasted.rows.length} ${pasted.rows.length === 1 ? "row" : "rows"} pasted from row ${startRow + 1} on.`,
      error: false,
    });
  };

  const heading = (column: PointColumn<K>) => {
    const spec = specOf(`${field}[].${column.key}`);
    const unit = column.unit ?? spec?.unit ?? "";
    return `${spec?.label ?? column.key}${unit === "" ? "" : ` (${unit})`}`;
  };

  return (
    <div className="point-table" data-field={field} data-testid={`points-${field}`}>
      {rows.length === 0 ? (
        <p className="point-table-empty">{emptyText}</p>
      ) : (
        <table className="field-table" onPaste={paste}>
          <caption className="sr-only">{caption}</caption>
          <thead>
            <tr>
              <th scope="col">#</th>
              <th scope="col">{heading(columns[0])}</th>
              <th scope="col">{heading(columns[1])}</th>
              <td />
            </tr>
          </thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={row.id}>
                <th scope="row">{index + 1}</th>
                {columns.map((column, columnIndex) => (
                  <td key={column.key} data-point-row={index} data-point-column={columnIndex}>
                    <EngineNumber
                      bare
                      required
                      path={`${field}[${index}].${column.key}`}
                      label={`${heading(column)}, point ${index + 1}`}
                      unit={column.unit}
                      value={row.values[column.key]}
                      onChange={(value) => setCell(row.id, column.key, value)}
                    />
                  </td>
                ))}
                <td>
                  <button
                    type="button"
                    className="btn btn-small"
                    aria-label={`Remove point ${index + 1}`}
                    title="Remove this point"
                    data-testid={`points-${field}-remove-${index}`}
                    onClick={() => store(rows.filter((other) => other.id !== row.id))}
                  >
                    Remove
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="point-table-actions">
        <button type="button" className="btn btn-small" data-testid={`points-${field}-add`} onClick={() => store([...rows, emptyRow()])}>
          Add point
        </button>
        <span className="field-hint">Rows copied from a spreadsheet can be pasted into a cell.</span>
      </div>
      {pasteMessage && (
        <div className={pasteMessage.error ? "field-error" : "field-hint"} role="status" data-testid={`points-${field}-pasted`}>
          {pasteMessage.text}
        </div>
      )}
    </div>
  );
}
