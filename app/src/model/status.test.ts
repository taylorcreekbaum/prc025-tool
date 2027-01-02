import { describe, expect, it } from "vitest";
import type { Diagnostic, ElementResult, InputRef, NodeResult } from "../engine/bindings";
import { evaluation } from "../test/fixtures";
import { buildStatusMap, listDiagnostics, sameStatus, summaryCounts } from "./status";

const at = (nodeId: string, path = ""): InputRef => ({ target: "node", nodeId, elementId: null, edgeId: null, path });

const diagnostic = (severity: Diagnostic["severity"], place: InputRef | null, message = "message"): Diagnostic => ({
  severity,
  code: "value-out-of-range",
  message,
  at: place,
  related: [],
});

/** The roll-up of one node as the engine gives it. */
const nodeResult = (nodeId: string, extra: Partial<NodeResult> = {}): NodeResult => ({
  nodeId,
  worstSeverity: null,
  errors: 0,
  warnings: 0,
  infos: 0,
  missingRequired: 0,
  missingOptional: 0,
  status: null,
  ...extra,
});

describe("evaluation to node status", () => {
  it("is empty without an evaluation or without a roll-up", () => {
    expect(buildStatusMap(null).size).toBe(0);
    // Today's engine: no node has anything to show.
    expect(buildStatusMap(evaluation()).size).toBe(0);
  });

  it("shows the roll-up of the engine for each node and counts nothing itself", () => {
    const map = buildStatusMap(
      evaluation({
        nodes: [
          nodeResult("t1", { worstSeverity: "error", errors: 1, warnings: 2 }),
          nodeResult("ct1", { worstSeverity: "warning", warnings: 1 }),
          nodeResult("g1", { worstSeverity: "info", infos: 1 }),
          nodeResult("r1", { status: "nonCompliant" }),
          nodeResult("cb1", { status: "incomplete", worstSeverity: "error", errors: 1, missingRequired: 2 }),
        ],
        // Diagnostics are not tallied here: the list plays no part in the marks.
        diagnostics: [diagnostic("error", at("g1"))],
      }),
    );
    expect(map.get("t1")).toMatchObject({ severity: "error", errors: 1, warnings: 2, worst: null });
    expect(map.get("ct1")).toMatchObject({ severity: "warning", errors: 0, warnings: 1 });
    expect(map.has("g1")).toBe(false); // information alone does not mark a component
    expect(map.get("r1")).toMatchObject({ worst: "nonCompliant", severity: null });
    expect(map.get("r1")?.title).toBe("Non-compliant");
    expect(map.get("cb1")?.title).toBe("Incomplete, 1 error, 2 required inputs missing");
    expect(map.size).toBe(4);
  });

  it("marks a node on which only a required input is missing", () => {
    const map = buildStatusMap(evaluation({ nodes: [nodeResult("ct1", { missingRequired: 1 }), nodeResult("vt1", { missingOptional: 3 })] }));
    expect(map.get("ct1")?.title).toBe("1 required input missing");
    expect(map.has("vt1")).toBe(false);
  });

  it("compares statuses by value", () => {
    const of = (extra: Partial<NodeResult>) => buildStatusMap(evaluation({ nodes: [nodeResult("r1", extra)] })).get("r1");
    const a = of({ status: "compliant" });
    const b = of({ status: "compliant" });
    const c = of({ status: "nonCompliant" });
    expect(a).not.toBe(b);
    expect(sameStatus(a, b)).toBe(true);
    expect(sameStatus(a, c)).toBe(false);
    expect(sameStatus(a, undefined)).toBe(false);
    expect(sameStatus(undefined, undefined)).toBe(true);
  });
});

describe("the counts of the summary", () => {
  const summary = evaluation().summary;

  it("shows the count of compliant elements always and the others when they are not 0", () => {
    expect(summaryCounts(summary).map((entry) => [entry.key, entry.count])).toEqual([["compliant", 0]]);
    const counts = summaryCounts({ ...summary, total: 9, compliant: 2, nonCompliant: 1, notSupported: 3, entityEvaluated: 1, excluded: 2 });
    expect(counts.map((entry) => [entry.label, entry.count])).toEqual([
      ["Compliant", 2],
      ["Non-compliant", 1],
      ["Not supported", 3],
      ["Evaluated by the user", 1],
      ["Excluded", 2],
    ]);
  });

  it("keeps a result by the user's override apart from the tool's own verdicts", () => {
    const counts = summaryCounts({ ...summary, total: 3, compliant: 1, compliantByOverride: 2 });
    expect(counts.map((entry) => [entry.key, entry.label, entry.count])).toEqual([
      ["compliant", "Compliant", 1],
      ["compliantByOverride", "Compliant by the user's override", 2],
    ]);
  });
});

describe("the diagnostics of an evaluation in one list", () => {
  it("holds those of the study and those of each element, errors first, in the engine's order within a severity", () => {
    const element = {
      deviceId: "r1",
      elementId: "e1",
      diagnostics: [diagnostic("error", null, "of the element"), diagnostic("info", at("ct1"), "placed")],
    } as ElementResult;
    const list = listDiagnostics(
      evaluation({
        elements: [element],
        diagnostics: [diagnostic("warning", at("g1"), "first warning"), diagnostic("warning", null, "second warning")],
      }),
    );
    expect(list.map((entry) => entry.message)).toEqual(["of the element", "first warning", "second warning", "placed"]);
    // A diagnostic of an element without a place of its own is located on the element.
    expect(list[0]?.at).toEqual({ target: "element", nodeId: "r1", elementId: "e1", edgeId: null, path: "" });
    expect(list[3]?.at).toEqual(at("ct1"));
    expect(listDiagnostics(null)).toEqual([]);
  });
});
