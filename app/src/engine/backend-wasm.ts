// Browser backend: the engine compiled to WebAssembly (wasm-bindgen --target web).
import init, {
  build_recommendations_json,
  build_report_json,
  catalog_json,
  confirmation_state,
  default_components_json,
  default_elements_json,
  distance_outline_json,
  engine_version,
  evaluate_json,
  example_projects_json,
  load_project_json,
  new_project_json,
  normalize_project_json,
  ratios_equal,
  study_fingerprint,
} from "@wasm/prc025_wasm";
import type { EngineBackend } from "./adapter";

let ready: Promise<unknown> | null = null;

/** Instantiate the module once; every call waits for it. */
function load(): Promise<unknown> {
  ready ??= init();
  return ready;
}

async function run<T>(fn: () => T): Promise<T> {
  await load();
  return fn();
}

export const backend: EngineBackend = {
  engineVersion: () => run(() => engine_version()),
  evaluateJson: (projectJson) => run(() => evaluate_json(projectJson)),
  newProjectJson: () => run(() => new_project_json()),
  exampleProjectsJson: () => run(() => example_projects_json()),
  defaultComponentsJson: () => run(() => default_components_json()),
  normalizeProjectJson: (projectJson) => run(() => normalize_project_json(projectJson)),
  loadProjectJson: (projectJson) => run(() => load_project_json(projectJson)),
  catalogJson: () => run(() => catalog_json()),
  defaultElementsJson: () => run(() => default_elements_json()),
  studyFingerprint: (projectJson) => run(() => study_fingerprint(projectJson)),
  confirmationState: (projectJson) => run(() => confirmation_state(projectJson)),
  buildReportJson: (projectJson, evaluationJson, assetsJson) =>
    run(() => build_report_json(projectJson, evaluationJson, assetsJson)),
  buildRecommendationsJson: (projectJson, evaluationJson) =>
    run(() => build_recommendations_json(projectJson, evaluationJson)),
  ratiosEqual: (a, b) => run(() => ratios_equal(a, b)),
  distanceOutlineJson: (settingsJson) => run(() => distance_outline_json(settingsJson)),
};
