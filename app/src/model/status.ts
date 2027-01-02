// Evaluation -> per-component status shown on the diagram.
//
// The engine rolls the results up per node (`Evaluation.nodes`, rules,
// section 17.2): the diagnostics located on the node counted by severity,
// the missing inputs, and for a relay or a breaker with a trip unit the
// status of the device. The interface shows that roll-up; it does not count
// diagnostics or rank statuses itself.
import type { Diagnostic, Evaluation, InputRef, NodeResult, Severity, Status, Summary } from "../engine/bindings";

export interface NodeStatus {
  /** Worst diagnostic severity for this component (info does not mark it). */
  severity: "error" | "warning" | null;
  errors: number;
  warnings: number;
  /** Status of this relay or trip unit: the worst of its enabled elements, as the engine ranks them. */
  worst: Status | null;
  /** Inputs missing on this component that keep an element without a verdict. */
  missingRequired: number;
  /** Short text for the marker tooltip. */
  title: string;
}

/**
 * The words for a status (rules, section 21.1, table of the status texts,
 * without the part in brackets that an override adds).
 */
export const STATUS_LABELS: Record<Status, string> = {
  compliant: "Compliant",
  nonCompliant: "Non-compliant",
  incomplete: "Incomplete",
  notSupported: "Not supported",
  entityEvaluated: "Evaluated by the user",
  excluded: "Excluded",
  notApplicable: "Not applicable",
};

export const SEVERITY_LABELS: Record<Severity, string> = {
  error: "Error",
  warning: "Warning",
  info: "Information",
};

const counted = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

function describe(node: NodeResult): string {
  const parts: string[] = [];
  if (node.status) parts.push(STATUS_LABELS[node.status]);
  if (node.errors > 0) parts.push(counted(node.errors, "error", "errors"));
  if (node.warnings > 0) parts.push(counted(node.warnings, "warning", "warnings"));
  if (node.missingRequired > 0) parts.push(counted(node.missingRequired, "required input missing", "required inputs missing"));
  return parts.join(", ");
}

/**
 * Status per node id, from the roll-up of the latest evaluation. Nodes with
 * nothing to mark (no status, no error or warning, no required input
 * missing) are absent from the map.
 */
export function buildStatusMap(evaluation: Evaluation | null): Map<string, NodeStatus> {
  const result = new Map<string, NodeStatus>();
  for (const node of evaluation?.nodes ?? []) {
    if (node.errors === 0 && node.warnings === 0 && node.status === null && node.missingRequired === 0) continue;
    result.set(node.nodeId, {
      severity: node.worstSeverity === "info" ? null : node.worstSeverity,
      errors: node.errors,
      warnings: node.warnings,
      worst: node.status,
      missingRequired: node.missingRequired,
      title: describe(node),
    });
  }
  return result;
}

export function sameStatus(a: NodeStatus | undefined, b: NodeStatus | undefined): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.severity === b.severity &&
    a.errors === b.errors &&
    a.warnings === b.warnings &&
    a.worst === b.worst &&
    a.missingRequired === b.missingRequired
  );
}

/** One count of the summary, as the results header and the status bar show it. */
export interface SummaryCount {
  key: keyof Summary;
  label: string;
  count: number;
  tone: "ok" | "error" | "warning" | "";
}

/**
 * The counts of the engine's summary one by one, in the order and with the
 * words of the headline (rules, section 21.1, rule 5): the count of
 * compliant elements always, the others when they are not 0. Nothing is
 * added up here: a result by the user's override, a statement or an own
 * evaluation stays a count of its own and never joins "compliant".
 */
export function summaryCounts(summary: Summary): SummaryCount[] {
  const all: SummaryCount[] = [
    { key: "compliant", label: STATUS_LABELS.compliant, count: summary.compliant, tone: "ok" },
    { key: "compliantByOverride", label: "Compliant by the user's override", count: summary.compliantByOverride, tone: "" },
    { key: "nonCompliant", label: STATUS_LABELS.nonCompliant, count: summary.nonCompliant, tone: "error" },
    {
      key: "nonCompliantByOverride",
      label: "Non-compliant by the user's override",
      count: summary.nonCompliantByOverride,
      tone: "error",
    },
    { key: "incomplete", label: STATUS_LABELS.incomplete, count: summary.incomplete, tone: "warning" },
    { key: "notSupported", label: STATUS_LABELS.notSupported, count: summary.notSupported, tone: "warning" },
    { key: "entityEvaluated", label: STATUS_LABELS.entityEvaluated, count: summary.entityEvaluated, tone: "" },
    { key: "excluded", label: STATUS_LABELS.excluded, count: summary.excluded, tone: "" },
    { key: "notApplicable", label: STATUS_LABELS.notApplicable, count: summary.notApplicable, tone: "" },
  ];
  return all.filter((entry, index) => index === 0 || entry.count > 0);
}

const SEVERITY_RANK: Record<Severity, number> = { error: 0, warning: 1, info: 2 };

/**
 * Every diagnostic of an evaluation in one list, errors first: those that
 * concern no element (`Evaluation.diagnostics`) and those of each element
 * (`ElementResult.diagnostics`); the engine lists none in both places. A
 * diagnostic of an element that names no place is located on the element.
 */
export function listDiagnostics(evaluation: Evaluation | null): Diagnostic[] {
  if (!evaluation) return [];
  const all: Diagnostic[] = [...evaluation.diagnostics];
  for (const element of evaluation.elements) {
    const place: InputRef = { target: "element", nodeId: element.deviceId, elementId: element.elementId, edgeId: null, path: "" };
    for (const diagnostic of element.diagnostics) all.push(diagnostic.at ? diagnostic : { ...diagnostic, at: place });
  }
  // A stable sort: within one severity the order of the engine stays.
  return all.sort((a, b) => SEVERITY_RANK[a.severity] - SEVERITY_RANK[b.severity]);
}
