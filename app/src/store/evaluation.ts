// Re-evaluation: the engine is asked again a short time after any project
// change. Debounced and latest-wins: a result that belongs to an older
// request never replaces a newer one, and the previous evaluation stays on
// screen while a new one is running. When the engine fails there are no
// results for the document as it is, and none are shown (see setEngineError
// of the editor store).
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
    // A changed project, or a document loaded (its results were dropped,
    // even when it is the same project object as before).
    if (state.project !== previous.project || state.documentSerial !== previous.documentSerial) schedule(state.project);
  });
  schedule(store.getState().project);

  return () => {
    stopped = true;
    unsubscribe();
    if (timer !== null) clearTimeout(timer);
  };
}
