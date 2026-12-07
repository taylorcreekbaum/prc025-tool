import { describe, expect, it } from "vitest";
import { emptyProject } from "../test/fixtures";
import { createEngineApi, NO_REPORT_GENERATOR, toError, type EngineBackend } from "./adapter";

/** A platform whose engine answers fixed JSON. */
function backend(extra: Partial<EngineBackend> = {}): EngineBackend {
  return {
    engineVersion: async () => "1.2.3",
    evaluateJson: async () => "{}",
    newProjectJson: async () => JSON.stringify(emptyProject()),
    exampleProjectsJson: async () => "[]",
    defaultComponentsJson: async () => "[]",
    normalizeProjectJson: async (json) => json,
    ...extra,
  };
}

describe("the engine as the interface sees it", () => {
  it("parses what the platform answers and passes the project as JSON", async () => {
    const seen: string[] = [];
    const api = createEngineApi(
      backend({
        evaluateJson: async (json) => {
          seen.push(json);
          return '{"elements":[]}';
        },
      }),
    );
    expect(await api.version()).toBe("1.2.3");
    expect(await api.newProject()).toEqual(emptyProject());
    expect(await api.evaluate(emptyProject())).toEqual({ elements: [] });
    expect(JSON.parse(seen[0]!)).toEqual(emptyProject());
  });

  it("turns whatever a platform throws into an Error with the message", async () => {
    // The WebAssembly build throws Error objects, the desktop commands plain strings.
    const asString = createEngineApi(
      backend({
        normalizeProjectJson: async () => {
          throw "the project file could not be read: expected value";
        },
      }),
    );
    await expect(asString.normalizeProject("x")).rejects.toThrow("the project file could not be read: expected value");
    expect(toError({ message: "from an object" }).message).toBe("from an object");
    expect(toError(new Error("kept")).message).toBe("kept");
  });
});

describe("the report generator", () => {
  it("is absent on a platform that has none: no formats, and asking for a report says so", async () => {
    const api = createEngineApi(backend());
    expect(await api.reportFormats()).toEqual([]);
    await expect(api.report({ project: emptyProject(), format: "pdf" })).rejects.toThrow(NO_REPORT_GENERATOR);
  });

  it("lists the formats of the platform, leaving out entries that could not be offered", async () => {
    const api = createEngineApi(
      backend({
        reportFormatsJson: async () =>
          JSON.stringify([
            { id: "pdf", label: "PDF document", extension: "pdf" },
            { id: "csv", label: "Table (CSV)", extension: "csv" },
            { id: "", label: "No id", extension: "x" },
            { id: "odd", label: "Extension with a path", extension: "../x" },
            "pdf",
            null,
          ]),
        report: async () => new Uint8Array(),
      }),
    );
    expect(await api.reportFormats()).toEqual([
      { id: "pdf", label: "PDF document", extension: "pdf" },
      { id: "csv", label: "Table (CSV)", extension: "csv" },
    ]);
    // Not a list at all: nothing to offer.
    const odd = createEngineApi(backend({ reportFormatsJson: async () => '{"pdf":true}', report: async () => new Uint8Array() }));
    expect(await odd.reportFormats()).toEqual([]);
    // Half a generator is none.
    const half = createEngineApi(backend({ reportFormatsJson: async () => '[{"id":"pdf","label":"PDF","extension":"pdf"}]' }));
    expect(await half.reportFormats()).toEqual([]);
  });

  it("sends the project, the format and the drawing, and returns the bytes of the file", async () => {
    const seen: string[] = [];
    const bytes = new Uint8Array([0x25, 0x50, 0x44, 0x46]);
    const api = createEngineApi(
      backend({
        reportFormatsJson: async () => "[]",
        report: async (json) => {
          seen.push(json);
          return bytes;
        },
      }),
    );
    const svg = '<svg xmlns="http://www.w3.org/2000/svg"/>';
    expect(await api.report({ project: emptyProject(), format: "pdf", diagramSvg: svg })).toBe(bytes);
    expect(JSON.parse(seen[0]!)).toEqual({ project: emptyProject(), format: "pdf", diagramSvg: svg });
  });

  it("passes on why a report could not be written", async () => {
    const api = createEngineApi(
      backend({
        reportFormatsJson: async () => "[]",
        report: async () => {
          throw "report typesetting failed: unknown font";
        },
      }),
    );
    await expect(api.report({ project: emptyProject(), format: "pdf" })).rejects.toThrow("report typesetting failed: unknown font");
  });
});
