// Evaluation -> per-component status shown on the diagram.
//
// The engine rolls the results up per node (`Evaluation.nodes`, rules,
// section 17.2): the diagnostics located on the node counted by severity,
// the missing inputs, and for a relay or a breaker with a trip unit the
// status of the device. The interface shows that roll-up; it does not count
// diagnostics or rank statuses itself.
import type { Evaluation, NodeResult, Severity, Status } from "../engine/bindings";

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
      severity: node.errors > 0 ? "error" : node.warnings > 0 ? "warning" : null,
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
