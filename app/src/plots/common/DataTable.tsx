// The text alternative of a plot: its data as tables. Whatever the drawing
// shows as a position, the table gives as a number, so nothing can be read
// only with a pointer or only by eye.
import type { ReactNode } from "react";

export interface TableColumn {
  readonly header: string;
  /** True for a column of numbers: right-aligned, figures of equal width. */
  readonly numeric?: boolean;
}

export interface TableSection {
  readonly key: string;
  readonly caption: string;
  readonly columns: readonly TableColumn[];
  /** One text per column in every row. */
  readonly rows: readonly (readonly string[])[];
  /** Said in place of the rows when there are none. */
  readonly empty: string;
}

export interface PlotDataTableProps {
  readonly id?: string;
  readonly label: string;
  readonly sections: readonly TableSection[];
}

export function PlotDataTable({ id, label, sections }: PlotDataTableProps): ReactNode {
  return (
    <div className="plot-table-wrap" id={id} role="region" aria-label={label} tabIndex={0}>
      {sections.map((section) => (
        <table key={section.key} className="plot-table" data-table={section.key}>
          <caption>{section.caption}</caption>
          <thead>
            <tr>
              {section.columns.map((column) => (
                <th key={column.header} scope="col" className={column.numeric ? "is-number" : undefined}>
                  {column.header}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {section.rows.length === 0 ? (
              <tr>
                <td colSpan={section.columns.length}>{section.empty}</td>
              </tr>
            ) : (
              section.rows.map((row, rowIndex) => (
                <tr key={rowIndex}>
                  {section.columns.map((column, columnIndex) => (
                    <td key={column.header} className={column.numeric ? "is-number" : undefined}>
                      {row[columnIndex] ?? ""}
                    </td>
                  ))}
                </tr>
              ))
            )}
          </tbody>
        </table>
      ))}
    </div>
  );
}
