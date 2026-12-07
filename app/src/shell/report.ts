// Writing the evidence report to a file. The report is produced on the
// engine side (`engine.report`); the interface supplies the one-line diagram
// as a drawing and asks where the file goes. `exportReport` in commands.ts is
// the command built on this.
import type { EngineApi, ReportFormat } from "../engine/adapter";
import type { Project } from "../engine/bindings";
import { PROJECT_EXTENSION, type PlatformFiles, type SavedFile } from "../platform/types";

/** "plant.prc025.json" and "pdf" give "plant report.pdf". */
export function reportFileName(projectFileName: string, extension: string): string {
  let base = projectFileName.trim();
  const lower = base.toLowerCase();
  if (lower.endsWith(PROJECT_EXTENSION)) base = base.slice(0, -PROJECT_EXTENSION.length);
  else if (lower.endsWith(".json")) base = base.slice(0, -".json".length);
  return `${base.trim() || "Untitled"} report.${extension}`;
}

/** What `writeReport` works with (the application's own in commands.ts, stand-ins in tests). */
export interface ReportIo {
  engine: Pick<EngineApi, "report">;
  files: Pick<PlatformFiles, "saveBinaryFile">;
  /** The one-line diagram as a standalone SVG document. */
  diagramSvg(project: Project): string;
}

/**
 * Produce the report of `project` in `format` (one of
 * `engine.reportFormats()`) and ask where to keep it. Resolves `null` when
 * the file dialog was cancelled; rejects with the reason when the report
 * could not be produced or written.
 */
export async function writeReport(
  project: Project,
  projectFileName: string,
  format: ReportFormat,
  io: ReportIo,
): Promise<SavedFile | null> {
  const bytes = await io.engine.report({ project, format: format.id, diagramSvg: io.diagramSvg(project) });
  return io.files.saveBinaryFile(bytes, reportFileName(projectFileName, format.extension), [
    { name: format.label, extensions: [format.extension] },
  ]);
}
