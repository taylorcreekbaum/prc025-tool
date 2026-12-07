// Evaluation -> per-component status shown on the diagram.
import type { Diagnostic, Evaluation, Severity, Status } from "../engine/bindings";

export interface NodeStatus {
  /** Worst diagnostic severity for this component (info does not mark it). */
  severity: "error" | "warning" | null;
  errors: number;
  warnings: number;
  /** Worst status of the protective elements of this relay / trip unit. */
  worst: Status | null;
  /** Number of evaluated elements on this device. */
  elements: number;
  /** Short text for the marker tooltip. */
  title: string;
}

/** Worst first. */
const STATUS_ORDER: readonly Status[] = [
  "nonCompliant",
  "incomplete",
  "reviewRequired",
  "compliant",
  "excluded",
  "notApplicable",
];

export const STATUS_LABELS: Record<Status, string> = {
  compliant: "Compliant",
  nonCompliant: "Non-compliant",
  incomplete: "Incomplete",
  excluded: "Excluded",
  notApplicable: "Not applicable",
  reviewRequired: "Review required",
};

export const SEVERITY_LABELS: Record<Severity, string> = {
  error: "Error",
  warning: "Warning",
  info: "Information",
};

/** The worse of two statuses. */
export function worseStatus(a: Status | null, b: Status | null): Status | null {
  if (a === null) return b;
  if (b === null) return a;
  return STATUS_ORDER.indexOf(a) <= STATUS_ORDER.indexOf(b) ? a : b;
}

interface Tally {
  errors: number;
  warnings: number;
  worst: Status | null;
  elements: number;
}

function describe(tally: Tally): string {
  const parts: string[] = [];
  if (tally.worst) parts.push(STATUS_LABELS[tally.worst]);
  if (tally.errors > 0) parts.push(`${tally.errors} error${tally.errors === 1 ? "" : "s"}`);
  if (tally.warnings > 0) parts.push(`${tally.warnings} warning${tally.warnings === 1 ? "" : "s"}`);
  return parts.join(", ");
}

/**
 * Status per node id from the latest evaluation:
 * - diagnostics (project-level and element-level) are counted on the node
 *   they name; an element diagnostic without a node id counts on its device;
 * - a relay (or a breaker with a trip unit) gets the worst status of its
 *   elements (`ElementResult.deviceId` equals the node id).
 * Nodes with nothing to show are absent from the map.
 */
export function buildStatusMap(evaluation: Evaluation | null): Map<string, NodeStatus> {
  const tallies = new Map<string, Tally>();
  if (!evaluation) return new Map();
  const tallyFor = (id: string): Tally => {
    let tally = tallies.get(id);
    if (!tally) {
      tally = { errors: 0, warnings: 0, worst: null, elements: 0 };
      tallies.set(id, tally);
    }
    return tally;
  };
  const count = (diagnostic: Diagnostic, fallbackId: string | null) => {
    const id = diagnostic.nodeId ?? fallbackId;
    if (!id) return;
    if (diagnostic.severity === "error") tallyFor(id).errors++;
    else if (diagnostic.severity === "warning") tallyFor(id).warnings++;
  };

  for (const diagnostic of evaluation.diagnostics) count(diagnostic, null);
  for (const element of evaluation.elements) {
    const tally = tallyFor(element.deviceId);
    tally.elements++;
    tally.worst = worseStatus(tally.worst, element.status);
    for (const diagnostic of element.diagnostics) count(diagnostic, element.deviceId);
  }

  const result = new Map<string, NodeStatus>();
  for (const [id, tally] of tallies) {
    if (tally.errors === 0 && tally.warnings === 0 && tally.worst === null) continue;
    result.set(id, {
      severity: tally.errors > 0 ? "error" : tally.warnings > 0 ? "warning" : null,
      errors: tally.errors,
      warnings: tally.warnings,
      worst: tally.worst,
      elements: tally.elements,
      title: describe(tally),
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
    a.elements === b.elements
  );
}
