// The parts of a long form, shown one at a time under a strip of tabs: the
// settings, the time curve, the exclusion and the user's determination of a
// protective element.
//
// Every part stays mounted, so an entry that has to be corrected keeps the
// dialog from being confirmed whichever part is in view, and the strip marks
// the part that holds it. A form opened on a field path (dialogs/focus.ts)
// starts on the part that holds the path: each part names the paths it
// holds, and `partOfPath` picks the one the path lies in.
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { pathAncestors } from "./focus";

export interface FormPart {
  id: string;
  label: string;
  /** The field paths the part holds: a path at or below one of them is on this part. */
  paths: readonly string[];
  content: ReactNode;
}

/**
 * The part a field path is on: the one that names the path itself or the
 * nearest path it lies within. `null` when no part holds it.
 */
export function partOfPath(parts: ReadonlyArray<Pick<FormPart, "id" | "paths">>, path: string | undefined): string | null {
  if (!path) return null;
  for (const ancestor of pathAncestors(path)) {
    const found = parts.find((part) => part.paths.includes(ancestor));
    if (found) return found.id;
  }
  return null;
}

export function FormParts({
  parts,
  label,
  focusPath,
  testId,
}: {
  parts: readonly FormPart[];
  /** What the parts belong to, for assistive technology: "Element 21". */
  label: string;
  /** The field path the form was opened on, if any: its part is shown first. */
  focusPath?: string;
  testId: string;
}) {
  const baseId = useId();
  const [selected, setSelected] = useState<string>(() => partOfPath(parts, focusPath) ?? parts[0]?.id ?? "");
  const current = parts.some((part) => part.id === selected) ? selected : (parts[0]?.id ?? "");
  const panels = useRef(new Map<string, HTMLDivElement>());
  const [invalid, setInvalid] = useState<ReadonlySet<string>>(() => new Set());

  // Which parts hold an entry to correct: read from the page after every
  // render, so that it follows whatever the fields decide.
  useEffect(() => {
    const next = new Set<string>();
    for (const [id, panel] of panels.current) {
      if (panel.querySelector('[aria-invalid="true"]')) next.add(id);
    }
    setInvalid((before) => (before.size === next.size && [...next].every((id) => before.has(id)) ? before : next));
  });

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = parts.findIndex((part) => part.id === current);
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    const target =
      event.key === "Home" ? parts[0] : event.key === "End" ? parts[parts.length - 1] : step !== 0 ? parts[(index + step + parts.length) % parts.length] : undefined;
    if (!target) return;
    event.preventDefault();
    setSelected(target.id);
    document.getElementById(`${baseId}-tab-${target.id}`)?.focus();
  };

  return (
    <div className="form-parts">
      <div className="form-parts-strip" role="tablist" aria-label={label} onKeyDown={onKeyDown} data-enter-ignore="">
        {parts.map((part) => (
          <button
            key={part.id}
            type="button"
            role="tab"
            id={`${baseId}-tab-${part.id}`}
            className="form-part-tab"
            aria-selected={part.id === current}
            aria-controls={`${baseId}-panel-${part.id}`}
            tabIndex={part.id === current ? 0 : -1}
            data-testid={`${testId}-${part.id}`}
            onClick={() => setSelected(part.id)}
          >
            {part.label}
            {invalid.has(part.id) && (
              <>
                <span className="dialog-tab-mark" aria-hidden="true" />
                <span className="sr-only"> (an entry to correct)</span>
              </>
            )}
          </button>
        ))}
      </div>
      {parts.map((part) => (
        <div
          key={part.id}
          role="tabpanel"
          id={`${baseId}-panel-${part.id}`}
          aria-labelledby={`${baseId}-tab-${part.id}`}
          className="form-part-panel"
          hidden={part.id !== current}
          ref={(element) => {
            if (element) panels.current.set(part.id, element);
            else panels.current.delete(part.id);
          }}
        >
          {part.content}
        </div>
      ))}
    </div>
  );
}
