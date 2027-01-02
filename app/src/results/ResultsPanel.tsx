// Results panel at the bottom of the window: collapsible and resizable.
//
// `ResultsPanel` is the frame (header with the summary, collapse button,
// height handle). `ResultsContent` is what it shows; it receives the latest
// evaluation and `onGoTo`, which brings the user to the place of an input
// (`goToInput` of shell/goto.ts): every link of the results to the diagram,
// to a dialog or to a page of the study goes through it. `ResultsActions` is
// the place for commands of the results at the right end of the header (it
// gets the same props and shows nothing yet). For a report:
// `engine.reportFormats()` lists what this build can write,
// `exportReport(format)` of shell/commands.ts writes one;
// `diagramSvg(project)` of canvas/export.tsx is the one-line diagram as a
// standalone drawing, `saveBinaryFile` of platform/files.ts writes any file.
import { useRef, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import type { Diagnostic, ElementResult, Evaluation, InputRef, Project } from "../engine/bindings";
import { listDiagnostics, SEVERITY_LABELS, STATUS_LABELS, summaryCounts } from "../model/status";
import { describeInput, goToInput } from "../shell/goto";
import { ChevronDownIcon, ChevronUpIcon } from "../shell/icons";
import { useEditor } from "../store/editor";
import { RESULTS_MIN_HEIGHT, resultsMaxHeight, ui, useUi } from "../store/ui";

export interface ResultsContentProps {
  /** Latest evaluation; stays on screen while a newer one is running. */
  evaluation: Evaluation | null;
  /** True while the engine is working on a newer evaluation. */
  evaluating: boolean;
  /** Message of the last engine failure, or `null`. */
  engineError: string | null;
  project: Project;
  /**
   * Bring the user to the place of an input: the component or the wire on
   * the diagram, the dialog on the field, or the page of the study. A place
   * that no longer exists is said in the notice line.
   */
  onGoTo(ref: InputRef): void;
}

function SummaryCounts({ evaluation, failed }: { evaluation: Evaluation | null; failed: boolean }) {
  // After a failure there is nothing on the way, so "yet" would promise too much.
  if (failed) {
    return (
      <span className="results-muted" data-testid="results-not-evaluated">
        Not evaluated
      </span>
    );
  }
  if (!evaluation) return <span className="results-muted">No evaluation yet</span>;
  const { summary } = evaluation;
  return (
    <dl className="results-summary" data-testid="results-summary">
      <div className="results-count">
        <dt>Elements</dt>
        <dd>{summary.total}</dd>
      </div>
      {summaryCounts(summary).map((entry) => (
        <div
          key={entry.key}
          className={`results-count${entry.tone && entry.count > 0 ? ` results-count-${entry.tone}` : ""}`}
          data-count={entry.key}
        >
          <dt>{entry.label}</dt>
          <dd>{entry.count}</dd>
        </div>
      ))}
    </dl>
  );
}

function ElementRow({ element, onGoTo }: { element: ElementResult; onGoTo(ref: InputRef): void }) {
  return (
    <tr>
      <td>
        <button
          type="button"
          className="results-link"
          data-testid={`result-element-${element.elementId}`}
          title="Show on the diagram"
          onClick={() => onGoTo({ target: "node", nodeId: element.deviceId, elementId: null, edgeId: null, path: "" })}
        >
          {element.deviceName}
        </button>
      </td>
      <td>{element.elementLabel}</td>
      <td>
        <span className={`status-tag status-${element.status}`}>{STATUS_LABELS[element.status]}</span>
      </td>
    </tr>
  );
}

/**
 * One diagnostic: its severity, the place it is about and the message of the
 * engine. A click goes to the place (`at`); the other inputs involved
 * (`related`) follow as links of their own.
 */
function DiagnosticRow({
  diagnostic,
  project,
  onGoTo,
}: {
  diagnostic: Diagnostic;
  project: Project;
  onGoTo(ref: InputRef): void;
}) {
  const at = diagnostic.at;
  const place = at ? describeInput(at, project) : null;
  const related = diagnostic.related
    .map((ref) => ({ ref, name: describeInput(ref, project) }))
    .filter((entry): entry is { ref: InputRef; name: string } => entry.name !== null);
  const content = (
    <>
      <span className={`severity-tag severity-${diagnostic.severity}`}>{SEVERITY_LABELS[diagnostic.severity]}</span>
      {place && <span className="results-diagnostic-node">{place}</span>}
      <span className="results-diagnostic-message">{diagnostic.message}</span>
    </>
  );
  return (
    <li className="results-diagnostic" data-code={diagnostic.code}>
      {at && place ? (
        <button
          type="button"
          className="results-diagnostic-button"
          data-testid="diagnostic-open"
          title={`Go to ${place}`}
          onClick={() => onGoTo(at)}
        >
          {content}
        </button>
      ) : (
        <div className="results-diagnostic-button">{content}</div>
      )}
      {related.map(({ ref, name }, index) => (
        <button
          key={index}
          type="button"
          className="results-link results-diagnostic-open"
          data-testid="diagnostic-related"
          aria-label={`Go to ${name}, which this is also about`}
          title={`Also about ${name}`}
          onClick={() => onGoTo(ref)}
        >
          {name}
        </button>
      ))}
    </li>
  );
}

/**
 * Commands of the results, at the right end of the panel header: export the
 * report, copy, filter. Shown whether the panel is open or collapsed. Empty
 * for now.
 */
export function ResultsActions(_props: ResultsContentProps) {
  return null;
}

/** The inside of the results panel. */
export function ResultsContent({ evaluation, engineError, project, onGoTo }: ResultsContentProps) {
  if (engineError) {
    return (
      <div className="results-message results-error" role="alert" data-testid="results-engine-error">
        <strong>The engine could not evaluate the project.</strong>
        <pre>{engineError}</pre>
      </div>
    );
  }
  if (!evaluation) return <div className="results-message">The project has not been evaluated yet.</div>;

  const diagnostics = listDiagnostics(evaluation);

  return (
    <div className="results-columns">
      <section className="results-section" aria-labelledby="results-elements-title">
        <h3 id="results-elements-title">Protective elements</h3>
        {evaluation.elements.length === 0 ? (
          <p className="results-muted" data-testid="results-no-elements">
            No load-responsive elements were evaluated.
          </p>
        ) : (
          <table className="results-table" data-testid="results-elements">
            <thead>
              <tr>
                <th scope="col">Device</th>
                <th scope="col">Element</th>
                <th scope="col">Status</th>
              </tr>
            </thead>
            <tbody>
              {evaluation.elements.map((element) => (
                <ElementRow key={`${element.deviceId}:${element.elementId}`} element={element} onGoTo={onGoTo} />
              ))}
            </tbody>
          </table>
        )}
      </section>
      <section className="results-section" aria-labelledby="results-diagnostics-title">
        <h3 id="results-diagnostics-title">Diagnostics</h3>
        {diagnostics.length === 0 ? (
          <p className="results-muted">No diagnostics.</p>
        ) : (
          <ul className="results-diagnostics" data-testid="results-diagnostics">
            {diagnostics.map((diagnostic, index) => (
              <DiagnosticRow key={`${diagnostic.code}:${index}`} diagnostic={diagnostic} project={project} onGoTo={onGoTo} />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

const KEY_STEP = 24;

/** The bottom panel frame. */
export function ResultsPanel() {
  const open = useUi((state) => state.resultsOpen);
  const height = useUi((state) => state.resultsHeight);
  const evaluation = useEditor((state) => state.evaluation);
  const evaluating = useEditor((state) => state.evaluating);
  const engineError = useEditor((state) => state.engineError);
  const project = useEditor((state) => state.project);
  const drag = useRef<{ startY: number; startHeight: number } | null>(null);

  // The store keeps the height within the window (at most half of it).
  const setHeight = (next: number) => ui().setResultsHeight(next);

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { startY: event.clientY, startHeight: height };
  };
  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!drag.current) return;
    setHeight(drag.current.startHeight + (drag.current.startY - event.clientY));
  };
  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    drag.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowUp") setHeight(height + KEY_STEP);
    else if (event.key === "ArrowDown") setHeight(height - KEY_STEP);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  const content: ResultsContentProps = {
    evaluation,
    evaluating,
    engineError,
    project,
    onGoTo: goToInput,
  };

  return (
    <section
      className={`results${open ? " is-open" : ""}`}
      aria-label="Results"
      data-testid="results-panel"
      style={open ? { height } : undefined}
    >
      {open && (
        <div
          className="results-resizer"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Results panel height"
          aria-valuenow={height}
          aria-valuemin={RESULTS_MIN_HEIGHT}
          aria-valuemax={resultsMaxHeight()}
          tabIndex={0}
          data-testid="results-resizer"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
          onKeyDown={onKeyDown}
        />
      )}
      <header className="results-header">
        <button
          type="button"
          className="results-toggle"
          data-testid="results-toggle"
          aria-expanded={open}
          aria-controls="results-body"
          title={open ? "Hide the results" : "Show the results"}
          onClick={() => ui().setResultsOpen(!open)}
        >
          {open ? <ChevronDownIcon /> : <ChevronUpIcon />}
          <span>Results</span>
        </button>
        <SummaryCounts evaluation={evaluation} failed={engineError !== null} />
        <div className="results-actions" data-testid="results-actions">
          <ResultsActions {...content} />
        </div>
      </header>
      {open && (
        <div className="results-body" id="results-body" data-testid="results-body">
          <ResultsContent {...content} />
        </div>
      )}
    </section>
  );
}
