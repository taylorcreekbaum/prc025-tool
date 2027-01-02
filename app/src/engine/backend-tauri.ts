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
  loadProjectJson: (projectJson) => invoke<string>("load_project_json", { projectJson }),
  catalogJson: () => invoke<string>("catalog_json"),
  defaultElementsJson: () => invoke<string>("default_elements_json"),
  studyFingerprint: (projectJson) => invoke<string>("study_fingerprint", { projectJson }),
  confirmationState: (projectJson) => invoke<string>("confirmation_state", { projectJson }),
  buildReportJson: (projectJson, evaluationJson, assetsJson) =>
    invoke<string>("build_report_json", { projectJson, evaluationJson, assetsJson }),
  buildRecommendationsJson: (projectJson, evaluationJson) =>
    invoke<string>("build_recommendations_json", { projectJson, evaluationJson }),
  ratiosEqual: (a, b) => invoke<boolean>("ratios_equal", { a, b }),
  distanceOutlineJson: (settingsJson) => invoke<string>("distance_outline_json", { settingsJson }),
};
