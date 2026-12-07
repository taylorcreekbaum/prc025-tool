// Re-evaluation: the engine is asked again a short time after any project
// change. Debounced and latest-wins: a result that belongs to an older
// request never replaces a newer one, and the previous evaluation stays on
// screen while a new one is running.
import type { Evaluation, Project } from "../engine/bindings";
import type { EditorStore } from "./editor";

export const EVALUATION_DELAY_MS = 150;

export interface Evaluator {
  evaluate(project: Project): Promise<Evaluation>;
}

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/**
 * Start evaluating `store.project` whenever it changes. Returns a function
 * that stops the loop.
 */
export function startEvaluation(
  store: EditorStore,
  evaluator: Evaluator,
  delayMs: number = EVALUATION_DELAY_MS,
): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let latest = 0;
  let stopped = false;

  const run = async (project: Project) => {
    const request = ++latest;
    try {
      const evaluation = await evaluator.evaluate(project);
      if (stopped || request !== latest) return; // a newer request is under way
      store.getState().setEvaluation(evaluation);
    } catch (cause) {
      if (stopped || request !== latest) return;
      store.getState().setEngineError(messageOf(cause));
    }
  };

  const schedule = (project: Project) => {
    if (timer !== null) clearTimeout(timer);
    // Anything still running is now out of date.
    latest++;
    store.getState().setEvaluating(true);
    timer = setTimeout(() => {
      timer = null;
      void run(project);
    }, delayMs);
  };

  const unsubscribe = store.subscribe((state, previous) => {
    // A new project, or results that were dropped while the project stayed
    // the same object (the same document loaded again).
    const dropped = state.evaluation === null && previous.evaluation !== null && !state.evaluating;
    if (state.project !== previous.project || dropped) schedule(state.project);
  });
  schedule(store.getState().project);

  return () => {
    stopped = true;
    unsubscribe();
    if (timer !== null) clearTimeout(timer);
  };
}
