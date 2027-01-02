import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { emptyProject, evaluation } from "../test/fixtures";
import { createEngineApi, NO_REPORT_GENERATOR, reportErrorOf, toError, type EngineBackend } from "./adapter";

/** A platform whose engine answers fixed JSON. */
function backend(extra: Partial<EngineBackend> = {}): EngineBackend {
  return {
    engineVersion: async () => "1.2.3",
    evaluateJson: async () => "{}",
    newProjectJson: async () => JSON.stringify(emptyProject()),
    exampleProjectsJson: async () => "[]",
    defaultComponentsJson: async () => "[]",
    normalizeProjectJson: async (json) => json,
    loadProjectJson: async (json) => JSON.stringify({ project: JSON.parse(json), migratedFrom: null, warnings: [] }),
    catalogJson: async () => "{}",
    defaultElementsJson: async () => "[]",
    studyFingerprint: async () => "abc123",
    confirmationState: async () => "notConfirmed",
    buildReportJson: async () => {
      throw new Error('"notImplemented"');
    },
    buildRecommendationsJson: async () => {
      throw new Error('"notImplemented"');
    },
    ratiosEqual: async (a, b) => a === b,
    distanceOutlineJson: async () => '{"shapes":[],"missing":["function.reach"],"invalid":[]}',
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

describe("files, fingerprint and confirmation", () => {
  it("hands the text of a file to the loader and returns its report with the project", async () => {
    const seen: string[] = [];
    const api = createEngineApi(
      backend({
        loadProjectJson: async (json) => {
          seen.push(json);
          return JSON.stringify({
            project: emptyProject(),
            migratedFrom: 1,
            warnings: [{ code: "migration-note", path: "study", message: "A choice is to be made." }],
          });
        },
      }),
    );
    // The text goes to the loader as it was read: a byte order mark is the loader's to skip.
    const loaded = await api.loadProject("\ufeff{}");
    expect(seen).toEqual(["\ufeff{}"]);
    expect(loaded.migratedFrom).toBe(1);
    expect(loaded.warnings).toEqual([{ code: "migration-note", path: "study", message: "A choice is to be made." }]);
    expect(loaded.project).toEqual(emptyProject());
  });

  it("rejects with the loader's message for a file it refuses", async () => {
    const api = createEngineApi(
      backend({
        loadProjectJson: async () => {
          throw "the project file could not be read: nodes[3].component.maxMva: invalid type";
        },
      }),
    );
    await expect(api.loadProject("{}")).rejects.toThrow("nodes[3].component.maxMva");
  });

  it("answers the fingerprint and the confirmation state as the engine names them", async () => {
    const api = createEngineApi(backend());
    expect(await api.studyFingerprint(emptyProject())).toBe("abc123");
    expect(await api.confirmationState(emptyProject())).toBe("notConfirmed");
    const lapsed = createEngineApi(backend({ confirmationState: async () => "lapsed" }));
    expect(await lapsed.confirmationState(emptyProject())).toBe("lapsed");
    // A state this version has no words for is an error, never read as one it knows.
    const odd = createEngineApi(backend({ confirmationState: async () => "halfConfirmed" }));
    await expect(odd.confirmationState(emptyProject())).rejects.toThrow("halfConfirmed");
  });

  it("asks the engine whether two ratios are equal, and for the outline of a distance characteristic", async () => {
    let sent = "";
    const api = createEngineApi(
      backend({
        ratiosEqual: async (a, b) => Math.abs(a - b) < 1,
        distanceOutlineJson: async (json) => {
          sent = json;
          return '{"shapes":[{"id":"characteristic-0","role":"characteristic","closed":true,"openEnded":false,"points":[]}],"missing":[],"invalid":["function.mtaDeg"]}';
        },
      }),
    );
    expect(await api.ratiosEqual(80, 80.5)).toBe(true);
    expect(await api.ratiosEqual(80, 60)).toBe(false);
    const settings = { shape: "mho", reach: 10 } as unknown as Parameters<typeof api.distanceOutline>[0];
    const outline = await api.distanceOutline(settings);
    expect(JSON.parse(sent)).toEqual({ shape: "mho", reach: 10 });
    expect(outline.shapes.map((shape) => shape.id)).toEqual(["characteristic-0"]);
    expect(outline.invalid).toEqual(["function.mtaDeg"]);
    // What the platform throws comes back as an Error with its message.
    const failing = createEngineApi(backend({ ratiosEqual: () => Promise.reject("no engine"), distanceOutlineJson: () => Promise.reject("bad settings") }));
    await expect(failing.ratiosEqual(1, 1)).rejects.toThrow("no engine");
    await expect(failing.distanceOutline(settings)).rejects.toThrow("bad settings");
  });
});

describe("the report as a model", () => {
  it("passes project, evaluation and assets as JSON and returns the model", async () => {
    const seen: string[][] = [];
    const api = createEngineApi(
      backend({
        buildReportJson: async (...parts) => {
          seen.push(parts);
          return '{"sections":[]}';
        },
      }),
    );
    const assets = { diagramSvg: "<svg/>" };
    expect(await api.buildReport(emptyProject(), evaluation(), assets)).toEqual({ sections: [] });
    expect(seen[0]?.map((part) => JSON.parse(part))).toEqual([emptyProject(), evaluation(), assets]);
  });

  it("gives the reason of a refusal as the report side states it", async () => {
    const api = createEngineApi(backend());
    const refusal = await api.buildRecommendations(emptyProject(), evaluation()).catch((cause: unknown) => cause);
    expect(reportErrorOf(refusal)).toBe("notImplemented");
    // The desktop shell rejects with a plain string, the browser build with an Error.
    expect(reportErrorOf('{"notConfirmed":"lapsed"}')).toEqual({ notConfirmed: "lapsed" });
    // A failure of another kind is not a refusal of the report.
    expect(reportErrorOf(new Error("out of memory"))).toBeNull();
  });
});

describe("the two platforms", () => {
  const source = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
  const exported = [...source("../../../crates/wasm/src/lib.rs").matchAll(/#\[wasm_bindgen\]\s*pub fn (\w+)/g)].map((match) => match[1] as string);

  it("offer the same engine functions: every export of the browser build is a command of the desktop shell", () => {
    expect(exported.length).toBeGreaterThan(10);
    const shell = source("../../src-tauri/src/lib.rs");
    const commands = new Set([...shell.matchAll(/#\[tauri::command\]\s*(?:pub )?(?:async )?fn (\w+)/g)].map((match) => match[1] as string));
    const registered = /generate_handler!\[([^\]]*)\]/.exec(shell)?.[1]?.split(",").map((name) => name.trim()) ?? [];
    for (const name of exported) {
      expect(commands.has(name), `desktop command ${name}`).toBe(true);
      expect(registered, `registered command ${name}`).toContain(name);
    }
  });

  it("are reached through the one adapter: each backend calls every engine function", () => {
    const desktop = source("./backend-tauri.ts");
    const browser = source("./backend-wasm.ts");
    for (const name of exported) {
      expect(desktop, `backend-tauri.ts invokes ${name}`).toContain(`"${name}"`);
      expect(browser, `backend-wasm.ts calls ${name}`).toMatch(new RegExp(`\\b${name}\\b`));
    }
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
