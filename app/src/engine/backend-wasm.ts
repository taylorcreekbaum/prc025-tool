// Browser backend: the engine compiled to WebAssembly (wasm-bindgen --target web).
import init, {
  default_components_json,
  engine_version,
  evaluate_json,
  example_projects_json,
  new_project_json,
  normalize_project_json,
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
};
