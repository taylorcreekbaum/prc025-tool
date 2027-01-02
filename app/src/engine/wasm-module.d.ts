// Type declaration of the wasm-bindgen output (`npm run wasm` writes it to
// src/engine/wasm-pkg, which is not committed). Declared here so the project
// type-checks whether or not the package has been built. `@wasm/prc025_wasm`
// is a Vite alias for ./wasm-pkg/prc025_wasm.js.
declare module "@wasm/prc025_wasm" {
  export default function init(input?: unknown): Promise<unknown>;
  /** Synchronous initialisation from the bytes of the .wasm file (used by tests in Node). */
  export function initSync(input: { module: BufferSource | WebAssembly.Module }): unknown;
  export function engine_version(): string;
  export function evaluate_json(project_json: string): string;
  export function new_project_json(): string;
  export function example_projects_json(): string;
  export function default_components_json(): string;
  export function normalize_project_json(project_json: string): string;
  export function load_project_json(project_json: string): string;
  export function catalog_json(): string;
  export function default_elements_json(): string;
  export function study_fingerprint(project_json: string): string;
  export function confirmation_state(project_json: string): string;
  export function build_report_json(project_json: string, evaluation_json: string, assets_json: string): string;
  export function build_recommendations_json(project_json: string, evaluation_json: string): string;
  export function ratios_equal(a: number, b: number): boolean;
  export function distance_outline_json(settings_json: string): string;
}
