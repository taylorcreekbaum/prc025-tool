import { describe, expect, it } from "vitest";
import { completePath, createDesktopFiles, PROJECT_FILTERS, toBase64, type DesktopIo } from "./files-tauri-core";

interface Fake extends DesktopIo {
  disk: Map<string, string | Uint8Array>;
  /** What the save dialog returns, call by call. */
  typed: Array<string | null>;
  /** How the "replace?" question is answered, call by call. */
  replace: boolean[];
  asked: string[];
  proposals: string[];
}

function fake(typed: Array<string | null>, replace: boolean[] = [], onDisk: string[] = []): Fake {
  const disk = new Map<string, string | Uint8Array>(onDisk.map((path) => [path, "old"]));
  const io: Fake = {
    disk,
    typed,
    replace,
    asked: [],
    proposals: [],
    openDialog: async () => "/work/plant.prc025.json",
    saveDialog: async (defaultPath) => {
      io.proposals.push(defaultPath);
      return typed.shift() ?? null;
    },
    confirmReplace: async (path) => {
      io.asked.push(path);
      return replace.shift() ?? false;
    },
    exists: async (path) => disk.has(path),
    readText: async (path) => String(disk.get(path) ?? ""),
    writeText: async (path, contents) => void disk.set(path, contents),
    writeBinary: async (path, bytes) => void disk.set(path, bytes),
  };
  return io;
}

describe("completing the name typed in a save dialog", () => {
  it("adds the project extension only when none of the known ones is there", () => {
    expect(completePath("/work/plant", PROJECT_FILTERS)).toBe("/work/plant.prc025.json");
    expect(completePath("C:\\work\\plant", PROJECT_FILTERS)).toBe("C:\\work\\plant.prc025.json");
    expect(completePath("/work/plant.prc025.json", PROJECT_FILTERS)).toBe("/work/plant.prc025.json");
    expect(completePath("/work/plant.JSON", PROJECT_FILTERS)).toBe("/work/plant.JSON");
    expect(completePath("/work/plant.v2", PROJECT_FILTERS)).toBe("/work/plant.v2.prc025.json");
    // A folder with a dot in its name does not count as an extension.
    expect(completePath("/work.json/plant", PROJECT_FILTERS)).toBe("/work.json/plant.prc025.json");
  });

  it("finishes an extension that was typed in part", () => {
    expect(completePath("/work/plant.prc025", PROJECT_FILTERS)).toBe("/work/plant.prc025.json");
    expect(completePath("/work/plant.PRC025", PROJECT_FILTERS)).toBe("/work/plant.PRC025.json");
    // A file called just ".prc025" has no name yet: it gets the whole extension.
    expect(completePath("/work/.prc025", PROJECT_FILTERS)).toBe("/work/.prc025.prc025.json");
  });

  it("uses the first extension of the filters given, and leaves the path alone without filters", () => {
    const pdf = [{ name: "PDF document", extensions: ["pdf"] }];
    expect(completePath("/out/report", pdf)).toBe("/out/report.pdf");
    expect(completePath("/out/report.PDF", pdf)).toBe("/out/report.PDF");
    expect(completePath("/out/report", [])).toBe("/out/report");
  });
});

describe("saving on the desktop", () => {
  it("writes straight to the file the document came from", async () => {
    const io = fake([]);
    const saved = await createDesktopFiles(io).saveProjectFile("{}", "plant.prc025.json", "/work/plant.prc025.json");
    expect(saved).toEqual({ name: "plant.prc025.json", path: "/work/plant.prc025.json", ref: "/work/plant.prc025.json" });
    expect(io.proposals).toEqual([]);
    expect(io.disk.get("/work/plant.prc025.json")).toBe("{}");
  });

  it("does not replace an existing file the user was never asked about", async () => {
    // The user types "plant"; the dialog saw no file of that name. "plant.prc025.json" exists.
    const io = fake(["/work/plant", null], [false], ["/work/plant.prc025.json"]);
    const saved = await createDesktopFiles(io).saveProjectFile("new", "Untitled.prc025.json");
    expect(io.asked).toEqual(["/work/plant.prc025.json"]);
    expect(saved).toBeNull();
    expect(io.disk.get("/work/plant.prc025.json")).toBe("old");
    // "No" went back to the dialog, proposing the completed name.
    expect(io.proposals).toEqual(["Untitled.prc025.json", "/work/plant.prc025.json"]);
  });

  it("asks as well when the name typed stops halfway through the extension", async () => {
    const io = fake(["/work/plant.prc025", null], [false], ["/work/plant.prc025.json"]);
    expect(await createDesktopFiles(io).saveProjectFile("new", "Untitled.prc025.json")).toBeNull();
    expect(io.asked).toEqual(["/work/plant.prc025.json"]);
    expect(io.disk.get("/work/plant.prc025.json")).toBe("old");
  });

  it("replaces it when the user says so, and asks nothing when the dialog already did", async () => {
    const io = fake(["/work/plant"], [true], ["/work/plant.prc025.json"]);
    const saved = await createDesktopFiles(io).saveProjectFile("new", "Untitled.prc025.json");
    expect(saved?.path).toBe("/work/plant.prc025.json");
    expect(io.disk.get("/work/plant.prc025.json")).toBe("new");

    // The full name typed: the native dialog has asked; no second question.
    const direct = fake(["/work/plant.prc025.json"], [], ["/work/plant.prc025.json"]);
    await createDesktopFiles(direct).saveProjectFile("new", "Untitled.prc025.json");
    expect(direct.asked).toEqual([]);
    expect(direct.disk.get("/work/plant.prc025.json")).toBe("new");

    // A new name: nothing to ask.
    const fresh = fake(["/work/other"]);
    expect((await createDesktopFiles(fresh).saveProjectFile("new", "x"))?.name).toBe("other.prc025.json");
    expect(fresh.asked).toEqual([]);
  });

  it("gives an export the extension of its kind, with the same care", async () => {
    const pdf = [{ name: "PDF document", extensions: ["pdf"] }];
    const io = fake(["/out/report"], [true], ["/out/report.pdf"]);
    const bytes = new Uint8Array([37, 80, 68, 70]);
    const saved = await createDesktopFiles(io).saveBinaryFile(bytes, "report.pdf", pdf);
    expect(saved).toEqual({ name: "report.pdf", path: "/out/report.pdf", ref: "/out/report.pdf" });
    expect(io.asked).toEqual(["/out/report.pdf"]);
    expect(io.disk.get("/out/report.pdf")).toBe(bytes);
    expect(await createDesktopFiles(fake([null])).saveBinaryFile(bytes, "report.pdf", pdf)).toBeNull();
  });

  it("opens a file with its name, path and text", async () => {
    const io = fake([], [], []);
    io.disk.set("/work/plant.prc025.json", "{}");
    expect(await createDesktopFiles(io).openProjectFile()).toEqual({
      name: "plant.prc025.json",
      path: "/work/plant.prc025.json",
      ref: "/work/plant.prc025.json",
      text: "{}",
    });
  });
});

describe("binary data for the desktop shell", () => {
  it("is base64, also for files larger than one chunk", () => {
    expect(toBase64(new Uint8Array([]))).toBe("");
    expect(toBase64(new Uint8Array([37, 80, 68, 70]))).toBe("JVBERg==");
    const large = new Uint8Array(100_000).map((_, index) => index % 251);
    const decoded = Uint8Array.from(atob(toBase64(large)), (c) => c.charCodeAt(0));
    expect(decoded).toEqual(large);
  });
});
