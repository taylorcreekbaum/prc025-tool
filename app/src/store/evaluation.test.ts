import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Evaluation, Project } from "../engine/bindings";
import { DEFAULTS, emptyProject } from "../test/fixtures";
import { createEditorStore } from "./editor";
import { EVALUATION_DELAY_MS, startEvaluation } from "./evaluation";

const result = (tag: string): Evaluation => ({
  engineVersion: tag,
  standard: "PRC-025-2",
  summary: { total: 0, compliant: 0, nonCompliant: 0, incomplete: 0, excluded: 0, notApplicable: 0, reviewRequired: 0 },
  elements: [],
  diagnostics: [],
});

/** An evaluator whose calls are resolved by hand, in any order. */
function manualEvaluator() {
  const calls: Array<{ project: Project; resolve(value: Evaluation): void; reject(cause: unknown): void }> = [];
  return {
    calls,
    evaluate(project: Project): Promise<Evaluation> {
      return new Promise<Evaluation>((resolve, reject) => calls.push({ project, resolve, reject }));
    },
  };
}

function setup() {
  const store = createEditorStore();
  store.getState().setEngineInfo(DEFAULTS, "test");
  store.getState().loadProject(emptyProject());
  const evaluator = manualEvaluator();
  const stop = startEvaluation(store, evaluator);
  return { store, evaluator, stop };
}

const flush = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("re-evaluation", () => {
  it("evaluates 150 ms after a change, once for a burst of changes", async () => {
    const { store, evaluator, stop } = setup();
    expect(EVALUATION_DELAY_MS).toBe(150);
    await vi.advanceTimersByTimeAsync(150);
    expect(evaluator.calls).toHaveLength(1); // the initial project
    evaluator.calls[0]!.resolve(result("initial"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("initial");
    expect(store.getState().evaluating).toBe(false);

    store.getState().place("bus", { x: 0, y: 0 });
    await vi.advanceTimersByTimeAsync(100);
    store.getState().place("grid", { x: 0, y: 200 });
    await vi.advanceTimersByTimeAsync(100);
    store.getState().place("load", { x: 0, y: 400 });
    expect(evaluator.calls).toHaveLength(1); // still waiting: each change restarts the delay
    expect(store.getState().evaluating).toBe(true);
    await vi.advanceTimersByTimeAsync(149);
    expect(evaluator.calls).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(evaluator.calls).toHaveLength(2);
    expect(evaluator.calls[1]!.project).toBe(store.getState().project);
    expect(evaluator.calls[1]!.project.nodes).toHaveLength(3);
    stop();
  });

  it("keeps the previous evaluation on screen while a new one is running", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[0]!.resolve(result("first"));
    await flush();

    store.getState().place("bus", { x: 0, y: 0 });
    expect(store.getState().evaluation?.engineVersion).toBe("first");
    await vi.advanceTimersByTimeAsync(150);
    expect(store.getState().evaluating).toBe(true);
    expect(store.getState().evaluation?.engineVersion).toBe("first");
    evaluator.calls[1]!.resolve(result("second"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("second");
    expect(store.getState().evaluating).toBe(false);
    stop();
  });

  it("never lets a stale result overwrite a newer one", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150); // request A starts
    store.getState().place("bus", { x: 0, y: 0 });
    await vi.advanceTimersByTimeAsync(150); // request B starts while A is still running
    expect(evaluator.calls).toHaveLength(2);

    evaluator.calls[1]!.resolve(result("B"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("B");

    evaluator.calls[0]!.resolve(result("A")); // the old request finishes late
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("B");
    stop();
  });

  it("drops a result that arrives after the project changed again", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150);
    store.getState().place("bus", { x: 0, y: 0 }); // changed while the first request is running
    evaluator.calls[0]!.resolve(result("outdated"));
    await flush();
    expect(store.getState().evaluation).toBeNull();
    expect(store.getState().evaluating).toBe(true);
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[1]!.resolve(result("current"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("current");
    stop();
  });

  it("reports an engine failure, and shows no results of an earlier state beside it", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[0]!.resolve(result("good"));
    await flush();
    store.getState().place("bus", { x: 0, y: 0 });
    await vi.advanceTimersByTimeAsync(150);
    // Still the earlier results while the engine is working ...
    expect(store.getState().evaluation?.engineVersion).toBe("good");
    evaluator.calls[1]!.reject(new Error("engine failed"));
    await flush();
    // ... and none once it has failed: they are not results of what is on screen.
    expect(store.getState().engineError).toBe("engine failed");
    expect(store.getState().evaluation).toBeNull();
    expect(store.getState().evaluating).toBe(false);
    // The failure is not a reason to ask again: only a change is.
    await vi.advanceTimersByTimeAsync(1000);
    expect(evaluator.calls).toHaveLength(2);

    store.getState().place("grid", { x: 0, y: 200 });
    // The error stays until the engine has answered for the new state.
    expect(store.getState().engineError).toBe("engine failed");
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[2]!.resolve(result("recovered"));
    await flush();
    expect(store.getState().engineError).toBeNull();
    expect(store.getState().evaluation?.engineVersion).toBe("recovered");
    stop();
  });

  it("evaluates a document that is loaded, also when it is the same project as before", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[0]!.resolve(result("first"));
    await flush();
    const project = store.getState().project;

    // Loaded again (reverted to the file, say): the results go at once and are asked for anew.
    store.getState().loadProject(project);
    expect(store.getState().evaluation).toBeNull();
    expect(store.getState().evaluating).toBe(true);
    await vi.advanceTimersByTimeAsync(150);
    expect(evaluator.calls).toHaveLength(2);
    expect(evaluator.calls[1]!.project).toBe(project);
    evaluator.calls[1]!.resolve(result("again"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("again");

    // An answer for the document before does not land on the one loaded after it.
    store.getState().place("bus", { x: 0, y: 0 });
    await vi.advanceTimersByTimeAsync(150);
    store.getState().loadProject(emptyProject());
    evaluator.calls[2]!.resolve(result("of the old document"));
    await flush();
    expect(store.getState().evaluation).toBeNull();
    await vi.advanceTimersByTimeAsync(150);
    evaluator.calls[3]!.resolve(result("of the new document"));
    await flush();
    expect(store.getState().evaluation?.engineVersion).toBe("of the new document");
    stop();
  });

  it("does not evaluate for selection changes and stops when asked", async () => {
    const { store, evaluator, stop } = setup();
    await vi.advanceTimersByTimeAsync(150);
    store.getState().selectAll();
    store.getState().clearSelection();
    await vi.advanceTimersByTimeAsync(1000);
    expect(evaluator.calls).toHaveLength(1);
    stop();
    store.getState().place("bus", { x: 0, y: 0 });
    await vi.advanceTimersByTimeAsync(1000);
    expect(evaluator.calls).toHaveLength(1);
  });
});
