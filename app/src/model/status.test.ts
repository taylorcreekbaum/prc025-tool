import { describe, expect, it } from "vitest";
import type { Diagnostic, ElementResult, Evaluation, Status } from "../engine/bindings";
import { buildStatusMap, sameStatus, worseStatus } from "./status";

const diagnostic = (severity: Diagnostic["severity"], nodeId: string | null, extra: Partial<Diagnostic> = {}): Diagnostic => ({
  severity,
  code: "test",
  message: "message",
  nodeId,
  elementId: null,
  field: null,
  ...extra,
});

const elementResult = (deviceId: string, status: Status, diagnostics: Diagnostic[] = []): ElementResult => ({
  deviceId,
  deviceName: deviceId.toUpperCase(),
  elementId: `${deviceId}-${status}`,
  elementLabel: "51",
  function: "51",
  status,
  statusReason: "",
  application: null,
  applicationBasis: "",
  location: null,
  generation: null,
  setting: null,
  options: [],
  governingOption: null,
  exclusion: null,
  rxPlot: null,
  tccPlot: null,
  diagnostics,
});

const evaluation = (elements: ElementResult[], diagnostics: Diagnostic[]): Evaluation => ({
  engineVersion: "0.0.0",
  standard: "PRC-025-2",
  summary: { total: 0, compliant: 0, nonCompliant: 0, incomplete: 0, excluded: 0, notApplicable: 0, reviewRequired: 0 },
  elements,
  diagnostics,
});

describe("evaluation to node status", () => {
  it("is empty without an evaluation or without findings", () => {
    expect(buildStatusMap(null).size).toBe(0);
    expect(buildStatusMap(evaluation([], [])).size).toBe(0);
    // Today's placeholder engine: one project-level information message.
    expect(buildStatusMap(evaluation([], [diagnostic("info", null)])).size).toBe(0);
  });

  it("marks a component with the worst severity of its diagnostics", () => {
    const map = buildStatusMap(
      evaluation(
        [],
        [
          diagnostic("warning", "t1"),
          diagnostic("error", "t1"),
          diagnostic("warning", "t1"),
          diagnostic("warning", "ct1"),
          diagnostic("info", "g1"),
          diagnostic("error", null),
        ],
      ),
    );
    expect(map.get("t1")).toMatchObject({ severity: "error", errors: 1, warnings: 2, worst: null });
    expect(map.get("ct1")).toMatchObject({ severity: "warning", errors: 0, warnings: 1 });
    expect(map.has("g1")).toBe(false); // information alone does not mark a component
    expect(map.size).toBe(2);
  });

  it("gives a relay the worst status of its elements", () => {
    const map = buildStatusMap(
      evaluation(
        [
          elementResult("r1", "compliant"),
          elementResult("r1", "nonCompliant"),
          elementResult("r1", "excluded"),
          elementResult("r2", "compliant"),
          elementResult("r2", "reviewRequired"),
          elementResult("r3", "notApplicable"),
          elementResult("cb1", "incomplete"),
        ],
        [],
      ),
    );
    expect(map.get("r1")).toMatchObject({ worst: "nonCompliant", elements: 3, severity: null });
    expect(map.get("r2")?.worst).toBe("reviewRequired");
    expect(map.get("r3")?.worst).toBe("notApplicable");
    expect(map.get("cb1")?.worst).toBe("incomplete"); // breaker with a trip unit
    expect(map.get("r1")?.title).toBe("Non-compliant");
  });

  it("counts element diagnostics on the node they name, or on the device", () => {
    const map = buildStatusMap(
      evaluation(
        [
          elementResult("r1", "incomplete", [
            diagnostic("warning", "ct1", { code: "ct-ratio-mismatch" }),
            diagnostic("error", null),
          ]),
        ],
        [],
      ),
    );
    expect(map.get("ct1")).toMatchObject({ severity: "warning", warnings: 1, worst: null });
    expect(map.get("r1")).toMatchObject({ severity: "error", errors: 1, worst: "incomplete" });
    expect(map.get("r1")?.title).toBe("Incomplete, 1 error");
  });

  it("orders statuses from worst to best", () => {
    const order: Status[] = ["nonCompliant", "incomplete", "reviewRequired", "compliant", "excluded", "notApplicable"];
    for (let i = 0; i < order.length; i++) {
      for (let j = i; j < order.length; j++) {
        expect(worseStatus(order[i]!, order[j]!)).toBe(order[i]);
        expect(worseStatus(order[j]!, order[i]!)).toBe(order[i]);
      }
    }
    expect(worseStatus(null, "compliant")).toBe("compliant");
    expect(worseStatus("excluded", null)).toBe("excluded");
    expect(worseStatus(null, null)).toBeNull();
  });

  it("compares statuses by value", () => {
    const a = buildStatusMap(evaluation([elementResult("r1", "compliant")], [])).get("r1");
    const b = buildStatusMap(evaluation([elementResult("r1", "compliant")], [])).get("r1");
    const c = buildStatusMap(evaluation([elementResult("r1", "nonCompliant")], [])).get("r1");
    expect(a).not.toBe(b);
    expect(sameStatus(a, b)).toBe(true);
    expect(sameStatus(a, c)).toBe(false);
    expect(sameStatus(a, undefined)).toBe(false);
    expect(sameStatus(undefined, undefined)).toBe(true);
  });
});
