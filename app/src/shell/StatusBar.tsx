// Status bar: file, size of the diagram, evaluation summary, engine version.
import { STATUS_LABELS } from "../model/status";
import { selectDirty, useEditor } from "../store/editor";

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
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
  let errors = 0;
  let warnings = 0;
  if (evaluation) {
    const all = [...evaluation.diagnostics, ...evaluation.elements.flatMap((element) => element.diagnostics)];
    errors = all.filter((diagnostic) => diagnostic.severity === "error").length;
    warnings = all.filter((diagnostic) => diagnostic.severity === "warning").length;
  }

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
            {summary.compliant > 0 && (
              <span className="chip chip-ok">
                {summary.compliant} {STATUS_LABELS.compliant.toLowerCase()}
              </span>
            )}
            {summary.nonCompliant > 0 && (
              <span className="chip chip-error">
                {summary.nonCompliant} {STATUS_LABELS.nonCompliant.toLowerCase()}
              </span>
            )}
            {summary.incomplete > 0 && (
              <span className="chip chip-warning">
                {summary.incomplete} {STATUS_LABELS.incomplete.toLowerCase()}
              </span>
            )}
            {summary.reviewRequired > 0 && (
              <span className="chip chip-warning">
                {summary.reviewRequired} {STATUS_LABELS.reviewRequired.toLowerCase()}
              </span>
            )}
            {summary.excluded > 0 && (
              <span className="chip">
                {summary.excluded} {STATUS_LABELS.excluded.toLowerCase()}
              </span>
            )}
            {errors > 0 && <span className="chip chip-error">{plural(errors, "error", "errors")}</span>}
            {warnings > 0 && <span className="chip chip-warning">{plural(warnings, "warning", "warnings")}</span>}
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
