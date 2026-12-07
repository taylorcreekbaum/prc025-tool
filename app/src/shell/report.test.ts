import { describe, expect, it } from "vitest";
import type { ReportRequest } from "../engine/adapter";
import type { FileFilter, SavedFile } from "../platform/types";
import { node, project } from "../test/fixtures";
import { reportFileName, writeReport } from "./report";

const PDF = { id: "pdf", label: "PDF document", extension: "pdf" };

describe("the name of a report file", () => {
  it("is the project's name without its extension, marked as the report", () => {
    expect(reportFileName("Plant A.prc025.json", "pdf")).toBe("Plant A report.pdf");
    expect(reportFileName("plant.PRC025.JSON", "csv")).toBe("plant report.csv");
    expect(reportFileName("export.json", "pdf")).toBe("export report.pdf");
    expect(reportFileName("notes.txt", "pdf")).toBe("notes.txt report.pdf");
    expect(reportFileName("  ", "pdf")).toBe("Untitled report.pdf");
    expect(reportFileName(".prc025.json", "pdf")).toBe("Untitled report.pdf");
  });
});

describe("writing a report", () => {
  const plant = project([node("g", "syncGenerator", 0, 0, { name: "G1" })]);

  function io(saved: SavedFile | null) {
    const requests: ReportRequest[] = [];
    const writes: Array<{ bytes: Uint8Array; name: string; filters: FileFilter[] }> = [];
    return {
      requests,
      writes,
      engine: {
        report: async (request: ReportRequest) => {
          requests.push(request);
          return new Uint8Array([1, 2, 3]);
        },
      },
      files: {
        saveBinaryFile: async (bytes: Uint8Array, name: string, filters: FileFilter[]) => {
          writes.push({ bytes, name, filters });
          return saved;
        },
      },
      diagramSvg: () => "<svg/>",
    };
  }

  it("asks the engine side for the report with the drawing, then asks where to keep it", async () => {
    const used = io({ name: "Plant A report.pdf" });
    const saved = await writeReport(plant, "Plant A.prc025.json", PDF, used);
    expect(saved).toEqual({ name: "Plant A report.pdf" });
    expect(used.requests).toEqual([{ project: plant, format: "pdf", diagramSvg: "<svg/>" }]);
    expect(used.writes).toHaveLength(1);
    expect([...used.writes[0]!.bytes]).toEqual([1, 2, 3]);
    expect(used.writes[0]!.name).toBe("Plant A report.pdf");
    expect(used.writes[0]!.filters).toEqual([{ name: "PDF document", extensions: ["pdf"] }]);
  });

  it("is nothing written when the file dialog is cancelled, and the reason when the report fails", async () => {
    expect(await writeReport(plant, "p.prc025.json", PDF, io(null))).toBeNull();
    const failing = io(null);
    failing.engine.report = async () => {
      throw new Error("This version cannot write reports yet.");
    };
    await expect(writeReport(plant, "p.prc025.json", PDF, failing)).rejects.toThrow("cannot write reports yet");
    expect(failing.writes).toEqual([]);
  });
});
