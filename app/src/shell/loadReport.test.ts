import { describe, expect, it } from "vitest";
import type { LoadWarning } from "../engine/bindings";
import { emptyProject } from "../test/fixtures";
import { describeLoad } from "./loadReport";

const warning = (code: string, path: string, message: string): LoadWarning => ({ code, path, message });
const nothing = { repairs: [], warnings: [] };

describe("what the user is told about a file that was opened", () => {
  it("is nothing for a file that was read as it is", () => {
    expect(describeLoad("plant.prc025.json", { project: emptyProject(), migratedFrom: null, warnings: [] }, nothing)).toBeNull();
  });

  it("says that an older file was converted, and lists what the loader reports with path and message as given", () => {
    const report = describeLoad(
      "old.prc025.json",
      {
        project: emptyProject(),
        migratedFrom: 1,
        warnings: [
          warning("migration-note", "nodes[4].component.detc", "The tap changer was read as off-circuit."),
          warning("unknown-field", "info.plantCode", "This field is not known and is dropped when the project is saved."),
          warning("display-value-reset", "nodes[0].rotation", "The rotation was set to 90."),
        ],
      },
      nothing,
    )!;
    expect(report.title).toBe("The file was converted");
    expect(report.message).toContain('"old.prc025.json" was written in file format 1');
    expect(report.message).toContain(`current format ${emptyProject().schemaVersion}`);
    expect(report.message).toContain("unchanged until you save");
    expect(report.items).toEqual([
      { kind: "Converted", path: "nodes[4].component.detc", message: "The tap changer was read as off-circuit." },
      { kind: "Not read", path: "info.plantCode", message: "This field is not known and is dropped when the project is saved." },
      { kind: "Reset", path: "nodes[0].rotation", message: "The rotation was set to 90." },
    ]);
    expect(report.modified).toBe(true);
    // The text for the clipboard holds every entry, one line each.
    const lines = report.copyText.split("\n");
    expect(lines[0]).toBe("The file was converted");
    expect(lines).toContain("- Converted, nodes[4].component.detc: The tap changer was read as off-circuit.");
    expect(lines.filter((line) => line.startsWith("- "))).toHaveLength(3);
  });

  it("reports a conversion that left nothing to say", () => {
    const report = describeLoad("old.json", { project: emptyProject(), migratedFrom: 1, warnings: [] }, nothing)!;
    expect(report.items).toEqual([]);
    expect(report.modified).toBe(true);
    expect(report.copyText).not.toContain("- ");
  });

  it("adds what the editor put right, and marks the document as changed", () => {
    const report = describeLoad(
      "edited.json",
      { project: emptyProject(), migratedFrom: null, warnings: [] },
      { repairs: ["Removed 2 wires that named components or terminals that do not exist."], warnings: ["Two components are named G1."] },
    )!;
    expect(report.title).toBe("The file was changed on opening");
    expect(report.items.map((item) => [item.kind, item.path])).toEqual([
      ["Repaired", ""],
      ["Check", ""],
    ]);
    expect(report.modified).toBe(true);
    expect(report.copyText).toContain("- Repaired: Removed 2 wires");
  });

  it("does not call a file changed that only needs a look", () => {
    const report = describeLoad(
      "plant.json",
      { project: emptyProject(), migratedFrom: null, warnings: [] },
      { repairs: [], warnings: ["Two components are named G1."] },
    )!;
    expect(report.title).toBe("The file needs a look");
    expect(report.modified).toBe(false);
  });

  it("shows a warning code it has no word for as the engine names it", () => {
    const report = describeLoad(
      "plant.json",
      { project: emptyProject(), migratedFrom: null, warnings: [warning("something-new", "study", "A message.")] },
      nothing,
    )!;
    expect(report.items[0]).toEqual({ kind: "something-new", path: "study", message: "A message." });
  });
});
