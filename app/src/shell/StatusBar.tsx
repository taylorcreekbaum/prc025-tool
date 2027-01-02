// Status bar: file, size of the diagram, evaluation summary, engine version.
// The counts of errors and warnings are buttons: each goes to the place of
// the first such diagnostic (shell/goto.ts) with the results open beside it.
import type { Diagnostic, Severity } from "../engine/bindings";
import { listDiagnostics, summaryCounts } from "../model/status";
import { selectDirty, useEditor } from "../store/editor";
import { ui } from "../store/ui";
import { goToInput } from "./goto";

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** "3 errors": opens the results and goes to the place of the first one that has a place. */
function ProblemsChip({
  diagnostics,
  severity,
  one,
  many,
}: {
  diagnostics: readonly Diagnostic[];
  severity: Severity;
  one: string;
  many: string;
}) {
  const matching = diagnostics.filter((diagnostic) => diagnostic.severity === severity);
  if (matching.length === 0) return null;
  const first = matching.find((diagnostic) => diagnostic.at !== null);
  return (
    <button
      type="button"
      className={`chip chip-button chip-${severity}`}
      data-testid={`status-${severity}s`}
      title={first ? `Go to the first ${one}: ${first.message}` : `Show the ${many} in the results`}
      onClick={() => {
        ui().setResultsOpen(true);
        if (first?.at) goToInput(first.at);
      }}
    >
      {plural(matching.length, one, many)}
    </button>
  );
}

export function StatusBar() {
  const fileName = useEditor((state) => state.file.name);
  const filePath = useEditor((state) => state.file.path);
  const dirty = useEditor(selectDirty);
  const nodeCount = useEditor((state) => state.project.nodes.length);
  const wireCount = useEditor((state) => state.project.edges.length);
  const evaluation = useEditor((state) => state.evaluation);
  const evaluating = useEditor((state) => state.evaluating);
  const engineError = useEditor((state) => state.engineError);
  const engineVersion = useEditor((state) => state.engineVersion);

  const summary = evaluation?.summary;
  const diagnostics = listDiagnostics(evaluation);

  return (
    <footer className="statusbar" data-testid="statusbar">
      <span className="status-file" data-testid="status-file" title={filePath ?? fileName}>
        {fileName}
        {dirty && (
          <span className="status-modified" data-testid="status-modified">
            {" "}
            (modified)
          </span>
        )}
      </span>
      <span className="status-sep" aria-hidden="true" />
      <span data-testid="status-counts">
        {plural(nodeCount, "component", "components")}, {plural(wireCount, "wire", "wires")}
      </span>
      <span className="status-sep" aria-hidden="true" />
      <span className="status-evaluation" data-testid="status-evaluation" aria-live="polite" aria-busy={evaluating}>
        {engineError ? (
          <span className="chip chip-error" data-testid="engine-error" title={engineError}>
            Engine error
          </span>
        ) : summary ? (
          <>
            <span className="chip" data-testid="chip-total">
              {plural(summary.total, "element", "elements")}
            </span>
            {summaryCounts(summary)
              .filter((entry) => entry.count > 0)
              .map((entry) => (
                <span key={entry.key} className={`chip${entry.tone ? ` chip-${entry.tone}` : ""}`} data-count={entry.key}>
                  {entry.count} {entry.label.charAt(0).toLowerCase() + entry.label.slice(1)}
                </span>
              ))}
            <ProblemsChip diagnostics={diagnostics} severity="error" one="error" many="errors" />
            <ProblemsChip diagnostics={diagnostics} severity="warning" one="warning" many="warnings" />
          </>
        ) : (
          <span className="status-muted">Not evaluated yet</span>
        )}
        <span className="status-busy" data-testid="status-evaluating" data-active={evaluating ? "true" : "false"}>
          Evaluating
        </span>
      </span>
      <span className="status-spacer" />
      <span className="status-muted" data-testid="status-engine">
        Engine {engineVersion}
      </span>
    </footer>
  );
}
