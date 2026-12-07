import type { Component, Evaluation, ExampleProject, Project } from "./bindings";

/**
 * The calculation engine as the UI sees it. Every method is asynchronous so
 * the WebAssembly build and the desktop (Tauri command) build are
 * interchangeable. The UI never calculates: it sends the project and renders
 * what comes back.
 */
export interface EngineApi {
  /** Engine version string. */
  version(): Promise<string>;
  /** An empty project at the current schema version. */
  newProject(): Promise<Project>;
  /** One default-valued component of every kind, in palette order. */
  defaultComponents(): Promise<Component[]>;
  /**
   * Parse a project file and return it with every default filled in.
   * Rejects with an `Error` carrying the engine's message when the file
   * cannot be read.
   */
  normalizeProject(json: string): Promise<Project>;
  /** Evaluate a project. Total: bad data becomes diagnostics, not errors. */
  evaluate(project: Project): Promise<Evaluation>;
  /** Built-in example projects. */
  exampleProjects(): Promise<ExampleProject[]>;
}

/**
 * What a platform has to provide: the engine's JSON-string entry points.
 * Implemented by `backend-wasm.ts` and `backend-tauri.ts`; the build picks
 * one through the `@backend/engine` alias.
 */
export interface EngineBackend {
  engineVersion(): Promise<string>;
  evaluateJson(projectJson: string): Promise<string>;
  newProjectJson(): Promise<string>;
  exampleProjectsJson(): Promise<string>;
  defaultComponentsJson(): Promise<string>;
  normalizeProjectJson(projectJson: string): Promise<string>;
}

/** Turn whatever a backend throws (Error, string, object) into an Error. */
export function toError(cause: unknown): Error {
  if (cause instanceof Error) return cause;
  if (typeof cause === "string") return new Error(cause);
  if (cause && typeof cause === "object" && "message" in cause) {
    return new Error(String((cause as { message: unknown }).message));
  }
  return new Error(String(cause));
}

async function call<T>(run: () => Promise<string>): Promise<T> {
  let json: string;
  try {
    json = await run();
  } catch (cause) {
    throw toError(cause);
  }
  return JSON.parse(json) as T;
}

/** Typed engine API on top of a JSON-string backend. */
export function createEngineApi(backend: EngineBackend): EngineApi {
  return {
    async version() {
      try {
        return await backend.engineVersion();
      } catch (cause) {
        throw toError(cause);
      }
    },
    newProject: () => call<Project>(() => backend.newProjectJson()),
    defaultComponents: () => call<Component[]>(() => backend.defaultComponentsJson()),
    normalizeProject: (json) => call<Project>(() => backend.normalizeProjectJson(json)),
    evaluate: (project) => call<Evaluation>(() => backend.evaluateJson(JSON.stringify(project))),
    exampleProjects: () => call<ExampleProject[]>(() => backend.exampleProjectsJson()),
  };
}
