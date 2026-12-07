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
  /**
   * The formats this build can write the evidence report in. Empty when the
   * platform has no report generator (which is the case until the desktop
   * shell and the WebAssembly package expose one: see `EngineBackend`).
   */
  reportFormats(): Promise<ReportFormat[]>;
  /**
   * Write the evidence report of a project. The report is produced by the
   * engine side from the project alone, like the evaluation; the interface
   * only supplies the drawing. Rejects with an `Error` carrying the message
   * when the report cannot be written or the platform has no generator.
   */
  report(request: ReportRequest): Promise<Uint8Array>;
}

/** A format the evidence report can be written in, as the platform describes it. */
export interface ReportFormat {
  /** What to pass back in `ReportRequest.format`, e.g. "pdf". */
  id: string;
  /** Name for menus and for the file dialog, e.g. "PDF document". */
  label: string;
  /** File extension without the dot, e.g. "pdf". */
  extension: string;
}

export interface ReportRequest {
  project: Project;
  /** `id` of one of `reportFormats()`. */
  format: string;
  /**
   * The one-line diagram to embed, as a standalone SVG document
   * (`diagramSvg` of canvas/export.tsx). Left out, the report has no drawing.
   */
  diagramSvg?: string;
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
  /**
   * The report generator, where the platform has one (both methods or
   * neither). `reportFormatsJson` answers a JSON array of `ReportFormat`;
   * `report` takes a `ReportRequest` as JSON and answers the file's bytes.
   */
  reportFormatsJson?(): Promise<string>;
  report?(requestJson: string): Promise<Uint8Array>;
}

/** Message of `EngineApi.report` on a platform without a report generator. */
export const NO_REPORT_GENERATOR = "This version cannot write reports yet.";

function isReportFormat(value: unknown): value is ReportFormat {
  if (typeof value !== "object" || value === null) return false;
  const format = value as Partial<Record<keyof ReportFormat, unknown>>;
  return (
    typeof format.id === "string" &&
    format.id !== "" &&
    typeof format.label === "string" &&
    typeof format.extension === "string" &&
    /^[A-Za-z0-9]+$/.test(format.extension)
  );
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
    async reportFormats() {
      if (!backend.reportFormatsJson || !backend.report) return [];
      const listed = await call<unknown>(() => backend.reportFormatsJson!());
      // Only entries that can be offered: a name to pass back and a usable file extension.
      return Array.isArray(listed) ? listed.filter(isReportFormat) : [];
    },
    async report(request) {
      if (!backend.report) throw new Error(NO_REPORT_GENERATOR);
      try {
        return await backend.report(JSON.stringify(request));
      } catch (cause) {
        throw toError(cause);
      }
    },
  };
}
