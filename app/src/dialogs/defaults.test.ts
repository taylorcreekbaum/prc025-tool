import { describe, expect, it, vi } from "vitest";

// The engine singleton needs a platform; the function under test takes the engine as an argument.
vi.mock("../engine/api", () => ({ engine: {} }));

import type { Project } from "../engine/bindings";
import { defaultComponent, emptyProject } from "../test/fixtures";
import { completeComponent } from "./defaults";

/** Stands in for the engine: completes a breaker's trip unit the way the engine does. */
function fakeEngine(seen: string[]) {
  return {
    newProject: async () => emptyProject(),
    normalizeProject: async (json: string) => {
      seen.push(json);
      const project = JSON.parse(json) as Project;
      for (const node of project.nodes) {
        const component = node.component as { type: string; tripUnit?: object | null };
        if (component.type === "breaker" && component.tripUnit) {
          component.tripUnit = { manufacturer: "", model: "", sensorA: null, elements: [], ...component.tripUnit };
        }
      }
      return project;
    },
  };
}

describe("asking the engine for the defaults of a part a dialog adds", () => {
  it("sends the partial component in a project of its own and returns it completed", async () => {
    const seen: string[] = [];
    const breaker = await completeComponent({ ...defaultComponent("breaker"), tripUnit: { model: "X" } }, fakeEngine(seen));
    expect(breaker.type).toBe("breaker");
    expect(breaker.tripUnit).toMatchObject({ manufacturer: "", model: "X", sensorA: null, elements: [] });
    const sent = JSON.parse(seen[0]!) as Project;
    expect(sent.nodes).toHaveLength(1);
    expect(sent.edges).toEqual([]);
    expect(sent.schemaVersion).toBe(emptyProject().schemaVersion);
  });

  it("passes the engine's refusal on", async () => {
    const refusing = {
      newProject: async () => emptyProject(),
      normalizeProject: async () => {
        throw new Error("missing field `id`");
      },
    };
    await expect(completeComponent({ type: "relay", elements: [{}] }, refusing)).rejects.toThrow("missing field `id`");
  });
});
