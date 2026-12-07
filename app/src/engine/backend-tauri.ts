// Desktop backend: the native engine behind Tauri commands (app/src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";
import type { EngineBackend } from "./adapter";

export const backend: EngineBackend = {
  engineVersion: () => invoke<string>("engine_version"),
  evaluateJson: (projectJson) => invoke<string>("evaluate_json", { projectJson }),
  newProjectJson: () => invoke<string>("new_project_json"),
  exampleProjectsJson: () => invoke<string>("example_projects_json"),
  defaultComponentsJson: () => invoke<string>("default_components_json"),
  normalizeProjectJson: (projectJson) => invoke<string>("normalize_project_json", { projectJson }),
};
