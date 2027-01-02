import type {
  Catalog,
  Component,
  ConfirmationState,
  DistanceSettings,
  ElementTemplate,
  Evaluation,
  ExampleProject,
  LoadedProject,
  Project,
  ReportAssets,
  ReportError,
  ReportModel,
  RxShape,
} from "./bindings";

/**
 * The outline of a distance characteristic as it is entered, drawn by the
 * engine for the sketch in the dialog of the element: in the element's own
 * forward direction and in the unit of its settings. A picture of the input
 * only: no limit, no load point and no verdict.
 */
export interface DistanceOutline {
  /** The lines of the engine's plot; empty while the characteristic cannot be built. */
  shapes: RxShape[];
  /** Field paths (rules, section 19, on the element) of the settings that are not entered. */
  missing: string[];
  /** Field paths of the settings that cannot be used. */
  invalid: string[];
}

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
   * Read a project file (rules, section 20.2): a file of an older format
   * version is migrated, and what the loader found is returned with the
   * project: the version it was migrated from and its warnings (keys it does
   * not know, notes of the migration, display values it reset), each with
   * the path in the file. Rejects with an `Error` carrying the engine's
   * message when the file is refused; for a refused value the message names
   * its path.
   */
  loadProject(json: string): Promise<LoadedProject>;
  /**
   * Parse a project file and return it with every default filled in, without
   * the loader's report. Rejects like `loadProject`.
   */
  normalizeProject(json: string): Promise<Project>;
  /**
   * The reference data of the engine: options, exclusions, diagnostics,
   * status codes, the description of every numeric field (label, unit,
   * range), relay presets, element templates, compliance choices, the
   * register of assumptions and the fixed notices. It does not change while
   * the application runs.
   */
  catalog(): Promise<Catalog>;
  /** One default-valued protective element of every type, with its label and the device it belongs to. */
  defaultElements(): Promise<ElementTemplate[]>;
  /** Fingerprint of the study data of a project (what a confirmation and a report are tied to). */
  studyFingerprint(project: Project): Promise<string>;
  /** Whether the plant information of a project is confirmed, not confirmed, or confirmed for other inputs. */
  confirmationState(project: Project): Promise<ConfirmationState>;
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
  /**
   * The report of an evaluation as a model to show (rules, section 21.1).
   * Rejects when the report side refuses: the evaluation does not belong to
   * the project, was made by another engine version, the plant information
   * is not confirmed, or the report is not built in this version. The reason
   * is read from the rejection with `reportErrorOf`.
   */
  buildReport(project: Project, evaluation: Evaluation, assets: ReportAssets): Promise<ReportModel>;
  /** The document "Recommendations" of an evaluation (rules, section 21.4). Rejects like `buildReport`. */
  buildRecommendations(project: Project, evaluation: Evaluation): Promise<ReportModel>;
  /**
   * Whether two ratios are equal by the engine's one comparison of ratios
   * (rules, section 11.3): the ratio programmed for a relay input against
   * the ratio installed. False when one of them is not a number above 0.
   */
  ratiosEqual(a: number, b: number): Promise<boolean>;
  /** The outline of a distance characteristic as entered (rules, section 12.1), for a sketch. */
  distanceOutline(settings: DistanceSettings): Promise<DistanceOutline>;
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
  loadProjectJson(projectJson: string): Promise<string>;
  catalogJson(): Promise<string>;
  defaultElementsJson(): Promise<string>;
  /** Answers the fingerprint as text, not as JSON. */
  studyFingerprint(projectJson: string): Promise<string>;
  /** Answers the name of the state as text (`notConfirmed`, `confirmed`, `lapsed`), not as JSON. */
  confirmationState(projectJson: string): Promise<string>;
  /** Both reject with the `ReportError` as JSON. */
  buildReportJson(projectJson: string, evaluationJson: string, assetsJson: string): Promise<string>;
  buildRecommendationsJson(projectJson: string, evaluationJson: string): Promise<string>;
  /** Answers the truth value itself, not JSON. */
  ratiosEqual(a: number, b: number): Promise<boolean>;
  distanceOutlineJson(settingsJson: string): Promise<string>;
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

async function text(run: () => Promise<string>): Promise<string> {
  try {
    return await run();
  } catch (cause) {
    throw toError(cause);
  }
}

async function call<T>(run: () => Promise<string>): Promise<T> {
  return JSON.parse(await text(run)) as T;
}

const CONFIRMATION_STATES: readonly ConfirmationState[] = ["notConfirmed", "confirmed", "lapsed"];

/**
 * Why `buildReport` or `buildRecommendations` was refused: the engine side
 * hands the reason over as JSON in the message of the rejection. `null` for
 * a failure of another kind.
 */
export function reportErrorOf(cause: unknown): ReportError | null {
  try {
    return JSON.parse(toError(cause).message) as ReportError;
  } catch {
    return null;
  }
}

/** Typed engine API on top of a JSON-string backend. */
export function createEngineApi(backend: EngineBackend): EngineApi {
  return {
    version: () => text(() => backend.engineVersion()),
    newProject: () => call<Project>(() => backend.newProjectJson()),
    defaultComponents: () => call<Component[]>(() => backend.defaultComponentsJson()),
    loadProject: (json) => call<LoadedProject>(() => backend.loadProjectJson(json)),
    normalizeProject: (json) => call<Project>(() => backend.normalizeProjectJson(json)),
    catalog: () => call<Catalog>(() => backend.catalogJson()),
    defaultElements: () => call<ElementTemplate[]>(() => backend.defaultElementsJson()),
    studyFingerprint: (project) => text(() => backend.studyFingerprint(JSON.stringify(project))),
    async confirmationState(project) {
      const state = await text(() => backend.confirmationState(JSON.stringify(project)));
      const known = CONFIRMATION_STATES.find((candidate) => candidate === state);
      if (!known) throw new Error(`The engine answered a confirmation state this version does not know: ${state}`);
      return known;
    },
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
    buildReport: (project, evaluation, assets) =>
      call<ReportModel>(() =>
        backend.buildReportJson(JSON.stringify(project), JSON.stringify(evaluation), JSON.stringify(assets)),
      ),
    buildRecommendations: (project, evaluation) =>
      call<ReportModel>(() => backend.buildRecommendationsJson(JSON.stringify(project), JSON.stringify(evaluation))),
    async ratiosEqual(a, b) {
      try {
        return (await backend.ratiosEqual(a, b)) === true;
      } catch (cause) {
        throw toError(cause);
      }
    },
    distanceOutline: (settings) => call<DistanceOutline>(() => backend.distanceOutlineJson(JSON.stringify(settings))),
  };
}
