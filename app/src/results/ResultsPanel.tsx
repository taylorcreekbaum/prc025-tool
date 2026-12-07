// Results panel at the bottom of the window: collapsible and resizable.
//
// `ResultsPanel` is the frame (header with the summary, collapse button,
// height handle). `ResultsContent` is what it shows; it receives the latest
// evaluation, a callback that selects a component and brings it into view,
// and one that opens the properties of a component on the field a finding
// is about. `ResultsActions` is the place for commands of the results at
// the right end of the header (it gets the same props and shows nothing
// yet). For a report: `engine.reportFormats()` lists what this build can
// write, `exportReport(format)` of shell/commands.ts writes one;
// `diagramSvg(project)` of canvas/export.tsx is the one-line diagram as a
// standalone drawing, `saveBinaryFile` of platform/files.ts writes any file.
import { useRef, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { revealNode } from "../canvas/bridge";
import type { Diagnostic, ElementResult, Evaluation, Project } from "../engine/bindings";
import { indexNodes } from "../model/geometry";
import { SEVERITY_LABELS, STATUS_LABELS } from "../model/status";
import { ChevronDownIcon, ChevronUpIcon } from "../shell/icons";
import { editor, useEditor } from "../store/editor";
import { RESULTS_MIN_HEIGHT, resultsMaxHeight, ui, useUi, type DialogFocus } from "../store/ui";

export interface ResultsContentProps {
  /** Latest evaluation; stays on screen while a newer one is running. */
  evaluation: Evaluation | null;
  /** True while the engine is working on a newer evaluation. */
  evaluating: boolean;
  /** Message of the last engine failure, or `null`. */
  engineError: string | null;
  project: Project;
  /** Select a component on the diagram and centre it. Unknown ids are ignored. */
  onRevealNode(nodeId: string): void;
  /**
   * Select a component, centre it and open its properties, on the field the
   * finding is about when `focus` names one. Unknown ids are ignored.
   */
  onOpenProperties(nodeId: string, focus?: DialogFocus): void;
}

/** Select a component and bring it to the middle of the canvas. */
export function selectAndReveal(nodeId: string): void {
  if (!indexNodes(editor().project.nodes).has(nodeId)) return;
  editor().setSelection([nodeId], []);
  revealNode(nodeId);
}

/** Where the properties dialog should open for a finding: its field and protection element, if it names any. */
export function focusOfDiagnostic(diagnostic: Pick<Diagnostic, "field" | "elementId">): DialogFocus | undefined {
  if (diagnostic.field === null && diagnostic.elementId === null) return undefined;
  return { field: diagnostic.field ?? undefined, elementId: diagnostic.elementId ?? undefined };
}

/** Select a component, bring it into view and open its properties (on a field, when `focus` names one). */
export function openPropertiesAt(nodeId: string, focus?: DialogFocus): void {
  if (!indexNodes(editor().project.nodes).has(nodeId)) return;
  selectAndReveal(nodeId);
  ui().openDialog({ kind: "component", nodeId, focus });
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
  const counts: Array<[string, number, string]> = [
    ["Elements", summary.total, ""],
    [STATUS_LABELS.compliant, summary.compliant, "ok"],
    [STATUS_LABELS.nonCompliant, summary.nonCompliant, "error"],
    [STATUS_LABELS.incomplete, summary.incomplete, "warning"],
    [STATUS_LABELS.reviewRequired, summary.reviewRequired, "warning"],
    [STATUS_LABELS.excluded, summary.excluded, ""],
    [STATUS_LABELS.notApplicable, summary.notApplicable, ""],
  ];
  return (
    <dl className="results-summary" data-testid="results-summary">
      {counts.map(([label, value, tone]) => (
        <div key={label} className={`results-count${tone && value > 0 ? ` results-count-${tone}` : ""}`}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function ElementRow({ element, onReveal }: { element: ElementResult; onReveal(nodeId: string): void }) {
  return (
    <tr>
      <td>
        <button
          type="button"
          className="results-link"
          data-testid={`result-element-${element.elementId}`}
          onClick={() => onReveal(element.deviceId)}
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

function DiagnosticRow({
  diagnostic,
  nodeName,
  onReveal,
  onOpen,
}: {
  diagnostic: Diagnostic;
  nodeName: string | null;
  onReveal(nodeId: string): void;
  onOpen(nodeId: string, focus?: DialogFocus): void;
}) {
  const nodeId = diagnostic.nodeId;
  const content = (
    <>
      <span className={`severity-tag severity-${diagnostic.severity}`}>{SEVERITY_LABELS[diagnostic.severity]}</span>
      {nodeName && <span className="results-diagnostic-node">{nodeName}</span>}
      <span className="results-diagnostic-message">{diagnostic.message}</span>
    </>
  );
  return (
    <li className="results-diagnostic" data-code={diagnostic.code}>
      {nodeId && nodeName ? (
        <>
          <button
            type="button"
            className="results-diagnostic-button"
            title="Show on the diagram. Double-click to open the properties."
            onClick={() => onReveal(nodeId)}
            onDoubleClick={() => onOpen(nodeId, focusOfDiagnostic(diagnostic))}
          >
            {content}
          </button>
          <button
            type="button"
            className="results-link results-diagnostic-open"
            data-testid="diagnostic-open"
            aria-label={`Open the properties of ${nodeName}`}
            onClick={() => onOpen(nodeId, focusOfDiagnostic(diagnostic))}
          >
            Properties
          </button>
        </>
      ) : (
        <div className="results-diagnostic-button">{content}</div>
      )}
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
export function ResultsContent({ evaluation, engineError, project, onRevealNode, onOpenProperties }: ResultsContentProps) {
  if (engineError) {
    return (
      <div className="results-message results-error" role="alert" data-testid="results-engine-error">
        <strong>The engine could not evaluate the project.</strong>
        <pre>{engineError}</pre>
      </div>
    );
  }
  if (!evaluation) return <div className="results-message">The project has not been evaluated yet.</div>;

  const nodes = indexNodes(project.nodes);
  const diagnostics: Diagnostic[] = [
    ...evaluation.diagnostics,
    ...evaluation.elements.flatMap((element) =>
      element.diagnostics.map((diagnostic) => ({ ...diagnostic, nodeId: diagnostic.nodeId ?? element.deviceId })),
    ),
  ];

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
                <ElementRow key={`${element.deviceId}:${element.elementId}`} element={element} onReveal={onRevealNode} />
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
              <DiagnosticRow
                key={`${diagnostic.code}:${diagnostic.nodeId ?? ""}:${diagnostic.elementId ?? ""}:${index}`}
                diagnostic={diagnostic}
                nodeName={diagnostic.nodeId ? (nodes.get(diagnostic.nodeId)?.name ?? null) : null}
                onReveal={onRevealNode}
                onOpen={onOpenProperties}
              />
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
    onRevealNode: selectAndReveal,
    onOpenProperties: openPropertiesAt,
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
