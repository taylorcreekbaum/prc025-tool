import { beforeEach, describe, expect, it } from "vitest";
import { registerProjectDialog, registerProjectPaths } from "../dialogs/registry";
import type { InputRef } from "../engine/bindings";
import { editor } from "../store/editor";
import { ui } from "../store/ui";
import { defaultComponent, edge, element, node, project } from "../test/fixtures";
import { describeInput, findElement, goToInput } from "./goto";

const ref = (target: InputRef["target"], extra: Partial<InputRef> = {}): InputRef => ({
  target,
  nodeId: null,
  elementId: null,
  edgeId: null,
  path: "",
  ...extra,
});

const relay = node("r", "relay", 200, 0, {
  name: "R1",
  component: { ...defaultComponent("relay"), elements: [element("el_1", { label: "51-1" }), element("el_2", { label: "" })] },
});
const plant = () =>
  project(
    [node("g", "syncGenerator", 0, 0, { name: "G1" }), node("bus", "bus", 0, 200, { name: "BUS1" }), relay],
    [edge("w", ["g", "t"], ["bus", "p0"])],
  );

beforeEach(() => {
  editor().loadProject(plant());
  ui().closeDialog();
  ui().clearNotice();
});

const selected = () => ({ nodes: [...editor().selection.nodes], edges: [...editor().selection.edges] });

describe("going to the place of an input", () => {
  it("selects a component, and opens its dialog on the field when the path names one", () => {
    expect(goToInput(ref("node", { nodeId: "g" }))).toEqual({ found: true, place: "component" });
    expect(selected()).toEqual({ nodes: ["g"], edges: [] });
    expect(ui().dialog).toBeNull();

    goToInput(ref("node", { nodeId: "bus", path: "component.nominalKv" }));
    expect(selected().nodes).toEqual(["bus"]);
    expect(ui().dialog).toEqual({ kind: "component", nodeId: "bus", focus: { field: "component.nominalKv" } });
  });

  it("opens the relay of a protective element on the element and its field", () => {
    expect(goToInput(ref("element", { nodeId: "r", elementId: "el_2", path: "function.pickup" }))).toEqual({
      found: true,
      place: "element",
    });
    expect(selected().nodes).toEqual(["r"]);
    expect(ui().dialog).toEqual({ kind: "component", nodeId: "r", focus: { field: "function.pickup", elementId: "el_2" } });
    // The element is found by its id when the reference does not name its relay.
    ui().closeDialog();
    goToInput(ref("element", { elementId: "el_1" }));
    expect(ui().dialog).toEqual({ kind: "component", nodeId: "r", focus: { field: undefined, elementId: "el_1" } });
    expect(findElement(editor().project, "el_1")?.node.id).toBe("r");
  });

  it("selects a wire", () => {
    expect(goToInput(ref("edge", { edgeId: "w" }))).toEqual({ found: true, place: "wire" });
    expect(selected()).toEqual({ nodes: [], edges: ["w"] });
  });

  it("opens the page of the study that holds a path of the project, on that path", () => {
    goToInput(ref("project", { path: "operatingConfigurations.changes[2].realPower[0].mw" }));
    expect(ui().dialog).toEqual({
      kind: "project",
      slot: "operatingConfigurations",
      focus: { field: "operatingConfigurations.changes[2].realPower[0].mw" },
    });
    goToInput(ref("project", { path: "study.capabilitySum" }));
    expect(ui().dialog).toMatchObject({ slot: "studySettings", focus: { field: "study.capabilitySum" } });
    goToInput(ref("project", { path: "info.facilityName" }));
    expect(ui().dialog).toMatchObject({ slot: "projectInfo" });
    goToInput(ref("project", { path: "assumptions[ua-1].statement" }));
    expect(ui().dialog).toMatchObject({ slot: "basisRecord" });
    goToInput(ref("project", { path: "basisNotes[choice:capability-sum]" }));
    expect(ui().dialog).toMatchObject({ slot: "basisRecord" });
  });

  it("goes to the page a later stage registers for its paths, the nearest registration first", () => {
    registerProjectDialog("capability", () => null, { label: "Capability data" });
    registerProjectPaths("capability", ["study.capabilitySum"]);
    goToInput(ref("project", { path: "study.capabilitySum" }));
    expect(ui().dialog).toMatchObject({ slot: "capability" });
    // The rest of the study settings stays where it was.
    goToInput(ref("project", { path: "study.restraintEvaluation" }));
    expect(ui().dialog).toMatchObject({ slot: "studySettings" });
    expect(describeInput(ref("project", { path: "study.capabilitySum" }), editor().project)).toBe("Capability data");
    registerProjectPaths("studySettings", ["study.capabilitySum"]);
  });

  it("shows the diagram for a finding about the diagram as a whole", () => {
    expect(goToInput(ref("project", { path: "nodes" }))).toEqual({ found: true, place: "diagram" });
    expect(ui().dialog).toBeNull();
  });

  it("says so when the place no longer exists or has no page, and opens nothing", () => {
    for (const gone of [
      ref("node", { nodeId: "deleted", path: "component.nominalKv" }),
      ref("element", { nodeId: "r", elementId: "deleted" }),
      ref("edge", { edgeId: "deleted" }),
      ref("project", { path: "somethingNew.value" }),
    ]) {
      ui().clearNotice();
      const result = goToInput(gone);
      expect(result.found).toBe(false);
      expect(ui().notice?.tone).toBe("error");
      expect(ui().notice?.text).toMatch(/\S/);
      expect(ui().dialog).toBeNull();
    }
  });
});

describe("the name of a place", () => {
  it("is the component, the component with the element, the wire or the page", () => {
    const p = plant();
    expect(describeInput(ref("node", { nodeId: "g", path: "component.ratedKv" }), p)).toBe("G1");
    expect(describeInput(ref("element", { nodeId: "r", elementId: "el_1" }), p)).toBe("R1 51-1");
    expect(describeInput(ref("element", { nodeId: "r", elementId: "el_2" }), p)).toBe("R1");
    expect(describeInput(ref("edge", { edgeId: "w" }), p)).toBe("Wire");
    expect(describeInput(ref("project", { path: "operatingConfigurations.dependences[0]" }), p)).toBe("Operating configurations");
    expect(describeInput(ref("project", { path: "info.ncrId" }), p)).toBe("Project information");
    expect(describeInput(ref("project", { path: "nodes" }), p)).toBe("Diagram");
  });

  it("is nothing for a place that no longer exists", () => {
    const p = plant();
    expect(describeInput(ref("node", { nodeId: "deleted" }), p)).toBeNull();
    expect(describeInput(ref("element", { elementId: "deleted" }), p)).toBeNull();
    expect(describeInput(ref("edge", { edgeId: "deleted" }), p)).toBeNull();
    expect(describeInput(ref("project", { path: "somethingNew" }), p)).toBeNull();
  });
});
