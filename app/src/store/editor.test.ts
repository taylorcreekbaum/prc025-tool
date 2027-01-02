import { describe, expect, it } from "vitest";
import type { Project } from "../engine/bindings";
import { fieldUnit, setEngineCatalog } from "../model/reference";
import { CATALOG, DEFAULTS, edge, emptyProject, node, project } from "../test/fixtures";
import {
  HISTORY_LIMIT,
  createEditorStore,
  selectCanRedo,
  selectCanUndo,
  selectDirty,
  serializeProject,
  type EditorStore,
} from "./editor";

function store(initial: Project = emptyProject()): EditorStore {
  const s = createEditorStore();
  s.getState().setEngineInfo(DEFAULTS, "test");
  s.getState().loadProject(initial, { name: "test.prc025.json" });
  return s;
}

const wired = () =>
  project(
    [node("bus", "bus", 0, 0), node("g", "syncGenerator", 0, 100), node("cb", "breaker", 100, 100)],
    [edge("e1", ["cb", "a"], ["bus", "p0"]), edge("e2", ["cb", "b"], ["g", "t"])],
  );

const steps = (s: EditorStore) => s.getState().past.length;

describe("history: one undo step per gesture", () => {
  it("records a placement as one step and undoes it exactly", () => {
    const s = store();
    const before = s.getState().project;
    const id = s.getState().place("syncGenerator", { x: 100, y: 100 })?.nodeId;
    expect(id).toBeDefined();
    expect(steps(s)).toBe(1);
    expect(s.getState().project.nodes).toHaveLength(1);
    expect([...s.getState().selection.nodes]).toEqual([id]);
    const after = s.getState().project;

    s.getState().undo();
    expect(s.getState().project).toBe(before);
    expect(s.getState().selection.nodes.size).toBe(0);
    expect(selectCanUndo(s.getState())).toBe(false);
    expect(selectCanRedo(s.getState())).toBe(true);

    s.getState().redo();
    expect(s.getState().project).toBe(after);
    expect(steps(s)).toBe(1);
  });

  it("records a whole drag as one step, at the end of the drag", () => {
    const s = store(wired());
    const before = s.getState().project;
    s.getState().beginGesture();
    for (let i = 1; i <= 25; i++) {
      s.getState().moveTo(new Map([["g", { x: i * 10, y: 100 }]]));
      expect(steps(s)).toBe(0); // nothing recorded while dragging
    }
    s.getState().endMove(new Set(["g"]));
    expect(steps(s)).toBe(1);
    expect(s.getState().project.nodes[1]).toMatchObject({ x: 250, y: 100 });
    s.getState().undo();
    expect(s.getState().project).toBe(before);
  });

  it("records a multi-node drag as one step", () => {
    const s = store(wired());
    s.getState().beginGesture();
    s.getState().moveTo(
      new Map([
        ["g", { x: 10, y: 110 }],
        ["cb", { x: 110, y: 110 }],
      ]),
    );
    s.getState().moveTo(
      new Map([
        ["g", { x: 20, y: 120 }],
        ["cb", { x: 120, y: 120 }],
      ]),
    );
    s.getState().endMove(new Set(["g", "cb"]));
    expect(steps(s)).toBe(1);
    s.getState().undo();
    expect(s.getState().project.nodes.map((n) => [n.x, n.y])).toEqual([
      [0, 0],
      [0, 100],
      [100, 100],
    ]);
  });

  it("records nothing for a click or a drag back to the start", () => {
    const s = store(wired());
    const before = s.getState().project;
    s.getState().beginGesture();
    s.getState().endMove(new Set(["g"]));
    expect(steps(s)).toBe(0);

    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 50, y: 100 }]]));
    s.getState().moveTo(new Map([["g", { x: 0, y: 100 }]]));
    s.getState().endMove(new Set(["g"]));
    expect(steps(s)).toBe(0);
    expect(s.getState().project).toBe(before);
    expect(selectDirty(s.getState())).toBe(false);
  });

  it("connects what a moved node lands on in the same step as the move", () => {
    const s = store(project([node("bus", "bus", 0, 0), node("g", "syncGenerator", 300, 300)]));
    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 80, y: 10 }]])); // terminal at (100, 10): on the bar
    s.getState().endMove(new Set(["g"]));
    expect(s.getState().project.edges).toHaveLength(1);
    expect(steps(s)).toBe(1);
    s.getState().undo();
    expect(s.getState().project.edges).toHaveLength(0);
    expect(s.getState().project.nodes[1]).toMatchObject({ x: 300, y: 300 });
  });

  it("restores the document when a gesture is cancelled", () => {
    const s = store(wired());
    const before = s.getState().project;
    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 500, y: 500 }]]));
    s.getState().cancelGesture();
    expect(s.getState().project).toBe(before);
    expect(steps(s)).toBe(0);
  });

  it("records a bus resize drag as one step", () => {
    const s = store(wired());
    s.getState().beginGesture();
    for (const size of [210, 240, 300]) s.getState().resizeBus("bus", { x: 0, y: 0, size });
    s.getState().endGesture();
    expect(steps(s)).toBe(1);
    expect(s.getState().project.nodes[0]?.size).toBe(300);
    s.getState().undo();
    expect(s.getState().project.nodes[0]?.size).toBe(200);
  });

  it("records delete, rotate, connect, reconnect, paste, duplicate and dialog commits as one step each", () => {
    const s = store(wired());
    const snapshots: Project[] = [s.getState().project];
    const expectStep = (label: string) => {
      expect(steps(s), label).toBe(snapshots.length);
      snapshots.push(s.getState().project);
    };

    s.getState().setSelection(["cb"], []);
    s.getState().rotateSelection();
    expectStep("rotate");

    expect(s.getState().connect({ node: "g", port: "t" }, { node: "bus", port: "bus" })).toBeNull();
    expectStep("connect");

    // Refused by the rules (a component cannot be wired to itself): no step.
    expect(s.getState().reconnect("e2", "to", { node: "cb", port: "a" })).not.toBeNull();
    expect(steps(s)).toBe(snapshots.length - 1);
    expect(s.getState().project).toBe(snapshots[snapshots.length - 1]);

    expect(s.getState().reconnect("e2", "to", { node: "bus", port: "bus" })).toBeNull();
    expectStep("reconnect");
    expect(s.getState().project.edges[1]).toMatchObject({ id: "e2", to: { node: "bus", port: "p2" } });

    s.getState().updateNode({ ...s.getState().project.nodes[1]!, name: "GEN" });
    expectStep("dialog commit");

    s.getState().setSelection(["g", "cb"], []);
    expect(s.getState().copy()).toBe(2);
    expect(steps(s)).toBe(snapshots.length - 1); // copying is not a step
    expect(s.getState().paste()).toBe(2);
    expectStep("paste");
    expect(s.getState().project.nodes).toHaveLength(5);

    s.getState().setSelection(["bus"], []);
    expect(s.getState().duplicate()).toBe(1);
    expectStep("duplicate");

    s.getState().setSelection(["cb"], ["e1"]);
    s.getState().deleteSelection();
    expectStep("delete");
    expect(s.getState().project.nodes.some((n) => n.id === "cb")).toBe(false);
    expect(s.getState().project.edges.some((e) => e.from.node === "cb" || e.to.node === "cb")).toBe(false);
    expect(s.getState().selection.nodes.size).toBe(0);

    // Undo walks back through every snapshot exactly; redo walks forward again.
    for (let i = snapshots.length - 2; i >= 0; i--) {
      s.getState().undo();
      expect(s.getState().project).toBe(snapshots[i]);
    }
    expect(selectCanUndo(s.getState())).toBe(false);
    for (let i = 1; i < snapshots.length; i++) {
      s.getState().redo();
      expect(s.getState().project).toBe(snapshots[i]);
    }
    expect(selectCanRedo(s.getState())).toBe(false);
  });

  it("does not record steps for selection changes or no-ops", () => {
    const s = store(wired());
    s.getState().setSelection(["g"], ["e1"]);
    s.getState().changeSelection("nodes", [{ id: "cb", selected: true }, { id: "g", selected: false }]);
    s.getState().selectAll();
    s.getState().clearSelection();
    s.getState().rotateSelection(); // nothing selected
    s.getState().deleteSelection();
    s.getState().nudgeSelection(10, 0);
    s.getState().updateNode({ ...s.getState().project.nodes[1]! }); // value-equal
    s.getState().updateProject({ ...s.getState().project });
    expect(s.getState().paste()).toBe(0); // empty clipboard
    expect(steps(s)).toBe(0);
    expect(selectDirty(s.getState())).toBe(false);
  });

  it("clears the redo stack when a new step is made", () => {
    const s = store();
    s.getState().place("bus", { x: 0, y: 0 });
    s.getState().place("grid", { x: 0, y: 200 });
    s.getState().undo();
    expect(selectCanRedo(s.getState())).toBe(true);
    s.getState().place("load", { x: 300, y: 300 });
    expect(selectCanRedo(s.getState())).toBe(false);
    expect(s.getState().project.nodes.map((n) => n.component.type)).toEqual(["bus", "load"]);
  });

  it("keeps at most 200 steps", () => {
    const s = store(project([node("g", "syncGenerator", 0, 0)]));
    s.getState().setSelection(["g"], []);
    for (let i = 0; i < HISTORY_LIMIT + 25; i++) s.getState().nudgeSelection(10, 0);
    expect(steps(s)).toBe(HISTORY_LIMIT);
    for (let i = 0; i < HISTORY_LIMIT + 25; i++) s.getState().undo();
    expect(steps(s)).toBe(0);
    // The oldest 25 steps were dropped.
    expect(s.getState().project.nodes[0]?.x).toBe(250);
  });

  it("merges the repeats of a held arrow key into one step", () => {
    const s = store(project([node("g", "syncGenerator", 0, 0)]));
    s.getState().setSelection(["g"], []);
    s.getState().nudgeSelection(10, 0, false);
    for (let i = 0; i < 9; i++) s.getState().nudgeSelection(10, 0, true);
    expect(steps(s)).toBe(1);
    expect(s.getState().project.nodes[0]?.x).toBe(100);
    s.getState().nudgeSelection(10, 0, false); // a new press is a new step
    s.getState().nudgeSelection(0, 10, true); // another direction is a new step
    expect(steps(s)).toBe(3);
    s.getState().undo();
    s.getState().undo();
    s.getState().undo();
    expect(s.getState().project.nodes[0]).toMatchObject({ x: 0, y: 0 });
  });

  it("ignores undo and redo in the middle of a drag", () => {
    const s = store(wired());
    s.getState().setSelection(["g"], []);
    s.getState().nudgeSelection(10, 0);
    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 500, y: 500 }]]));
    s.getState().undo();
    expect(s.getState().project.nodes[1]).toMatchObject({ x: 500, y: 500 });
    s.getState().endMove(new Set(["g"]));
    expect(steps(s)).toBe(2);
  });
});

describe("selection", () => {
  it("drops ids that no longer exist after undo", () => {
    const s = store();
    const id = s.getState().place("grid", { x: 0, y: 0 })!.nodeId;
    expect(s.getState().selection.nodes.has(id)).toBe(true);
    s.getState().undo();
    expect(s.getState().selection.nodes.size).toBe(0);
  });

  it("keeps the same object when nothing changes", () => {
    const s = store(wired());
    s.getState().setSelection(["g"], []);
    const selection = s.getState().selection;
    s.getState().setSelection(["g"], []);
    s.getState().changeSelection("nodes", [{ id: "g", selected: true }]);
    expect(s.getState().selection).toBe(selection);
  });

  it("selects everything", () => {
    const s = store(wired());
    s.getState().selectAll();
    expect(s.getState().selection.nodes.size).toBe(3);
    expect(s.getState().selection.edges.size).toBe(2);
  });
});

describe("modified flag and files", () => {
  it("is clean after loading, modified after a change, clean again after undo or save", () => {
    const s = store(wired());
    expect(selectDirty(s.getState())).toBe(false);
    s.getState().setSelection(["g"], []);
    s.getState().nudgeSelection(10, 0);
    expect(selectDirty(s.getState())).toBe(true);
    s.getState().undo();
    expect(selectDirty(s.getState())).toBe(false);
    s.getState().redo();
    s.getState().markSaved({ name: "plant.prc025.json" });
    expect(selectDirty(s.getState())).toBe(false);
    expect(s.getState().file.name).toBe("plant.prc025.json");
    s.getState().undo();
    expect(selectDirty(s.getState())).toBe(true); // differs from what is on disk
  });

  it("counts a restored draft as modified", () => {
    const s = createEditorStore();
    s.getState().loadProject(wired(), { name: "draft.prc025.json" }, true);
    expect(selectDirty(s.getState())).toBe(true);
    s.getState().markSaved({ name: "draft.prc025.json" });
    expect(selectDirty(s.getState())).toBe(false);
  });

  it("clears history and selection when a project is loaded", () => {
    const s = store();
    s.getState().place("grid", { x: 0, y: 0 });
    s.getState().loadProject(wired(), { name: "other.prc025.json" });
    expect(steps(s)).toBe(0);
    expect(s.getState().selection.nodes.size).toBe(0);
    expect(s.getState().file.name).toBe("other.prc025.json");
  });

  it("writes pretty-printed JSON with two spaces and a trailing newline", () => {
    const text = serializeProject(wired());
    expect(text.endsWith("}\n")).toBe(true);
    expect(text.split("\n")[1]).toBe(`  "schemaVersion": ${wired().schemaVersion},`);
    expect(JSON.parse(text)).toEqual(wired());
  });
});

describe("cut and paste", () => {
  it("cuts as one step and pastes back where the originals were", () => {
    const s = store(wired());
    s.getState().setSelection(["g", "cb"], []);
    expect(s.getState().cut()).toBe(2);
    expect(steps(s)).toBe(1);
    expect(s.getState().project.nodes.map((n) => n.id)).toEqual(["bus"]);
    expect(s.getState().project.edges).toEqual([]);
    s.getState().paste();
    expect(steps(s)).toBe(2);
    const pasted = s.getState().project.nodes.slice(1);
    expect(pasted.map((n) => [n.x, n.y])).toEqual([
      [0, 100],
      [100, 100],
    ]);
    expect(s.getState().project.edges).toHaveLength(1); // the wire between the two copies
    // What was cut comes back under its own ids: a cut and paste is a move.
    expect(pasted.map((n) => n.id)).toEqual(["g", "cb"]);
    expect(s.getState().project.edges[0]?.id).toBe("e2");
    // A second paste is offset so it does not hide the first.
    s.getState().paste();
    expect(s.getState().project.nodes.slice(3).map((n) => [n.x, n.y])).toEqual([
      [20, 120],
      [120, 120],
    ]);
  });

  it("pastes at a point when one is given", () => {
    const s = store(wired());
    s.getState().setSelection(["g", "cb"], []);
    s.getState().copy();
    s.getState().paste({ x: 503, y: 398 });
    const pasted = s.getState().project.nodes.slice(3);
    expect(pasted.map((n) => [n.x, n.y])).toEqual([
      [500, 400],
      [600, 400],
    ]);
    expect([...s.getState().selection.nodes]).toEqual(pasted.map((n) => n.id));
  });
});

describe("a drag that never reports its end", () => {
  // The canvas ends a drag without a "drag stop" when the dragged component
  // disappears under the pointer (Delete pressed mid-drag) or a second touch
  // arrives. The gesture must not stay open: everything after it would be
  // folded into it, undo would stop working and no draft would be written.
  it("is closed as its own step by the next step, which stays a step of its own", () => {
    const s = store(wired());
    s.getState().setSelection(["g"], []);
    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 500, y: 500 }]]));
    s.getState().deleteSelection(); // no endMove follows
    expect(s.getState().gestureBase).toBeNull();
    expect(steps(s)).toBe(2);
    expect(s.getState().project.nodes.map((n) => n.id)).toEqual(["bus", "cb"]);

    s.getState().undo(); // the deletion
    expect(s.getState().project.nodes[1]).toMatchObject({ id: "g", x: 500, y: 500 });
    s.getState().undo(); // the move
    expect(s.getState().project).toEqual(wired());
    expect(selectCanUndo(s.getState())).toBe(false);
  });

  it("does not turn the rest of the drag into one step per frame", () => {
    const s = store(wired());
    s.getState().beginGesture();
    s.getState().moveTo(new Map([["g", { x: 200, y: 200 }]]));
    s.getState().rotateSelection(); // nothing selected: no step, but the gesture is closed
    s.getState().setSelection(["cb"], []);
    s.getState().rotateSelection();
    const before = steps(s);
    for (const x of [210, 220, 230, 240]) s.getState().moveTo(new Map([["g", { x, y: 200 }]]));
    expect(steps(s)).toBe(before + 1);
    s.getState().endMove(new Set(["g"])); // a late end is harmless
    expect(steps(s)).toBe(before + 1);
    expect(s.getState().gestureBase).toBeNull();
  });

  it("ends without a step when nothing moved", () => {
    const s = store(wired());
    s.getState().beginGesture();
    s.getState().endGesture();
    s.getState().endGesture(); // ending twice is harmless
    expect(steps(s)).toBe(0);
    expect(s.getState().gestureBase).toBeNull();
  });
});

describe("the data of the study", () => {
  it("is edited through the undo history like the diagram: every part of the project counts", () => {
    const s = store(wired());
    const before = s.getState().project;
    // A page of the study commits the project with its part changed.
    s.getState().updateProject({
      ...before,
      operatingConfigurations: { ...before.operatingConfigurations, dependences: [{ unit: "g", runsOnlyWith: [] }] },
    });
    expect(steps(s)).toBe(1);
    expect(selectDirty(s.getState())).toBe(true);
    s.getState().updateProject({
      ...s.getState().project,
      assumptions: [{ id: "ua-1", title: "", statement: "", appliesTo: [], reference: "", by: "", date: "" }],
    });
    s.getState().updateProject({ ...s.getState().project, study: { ...before.study, capabilitySum: null } }); // value-equal
    expect(steps(s)).toBe(2);
    s.getState().undo();
    expect(s.getState().project.assumptions).toEqual([]);
    expect(s.getState().project.operatingConfigurations.dependences).toHaveLength(1);
    s.getState().undo();
    expect(s.getState().project).toBe(before);
    expect(selectDirty(s.getState())).toBe(false);
  });
});

describe("the reference data of the engine", () => {
  it("is kept for the dialogs and handed to the drawing code", () => {
    const s = createEditorStore();
    expect(s.getState().catalog).toBeNull();
    try {
      setEngineCatalog(null);
      expect(fieldUnit("node", "bus", "component.nominalKv")).toBe("");
      s.getState().setEngineInfo(DEFAULTS, "test", CATALOG);
      expect(s.getState().catalog).toBe(CATALOG);
      expect(s.getState().engineVersion).toBe("test");
      // The unit the engine prints beside the field, read by the name tags.
      expect(fieldUnit("node", "bus", "component.nominalKv")).toBe(
        CATALOG.fields.find((field) => field.scope === "node" && field.kind === "bus" && field.path === "component.nominalKv")?.unit,
      );
      expect(fieldUnit("node", "bus", "component.nominalKv")).not.toBe("");
    } finally {
      setEngineCatalog(CATALOG);
    }
  });
});

describe("results belong to a document", () => {
  it("are dropped when another document is loaded", () => {
    const s = store(wired());
    s.getState().setEvaluation({ elements: [], diagnostics: [] } as unknown as Parameters<
      ReturnType<EditorStore["getState"]>["setEvaluation"]
    >[0]);
    s.getState().setEngineError("the engine stopped");
    expect(s.getState().engineError).not.toBeNull();
    s.getState().setEvaluation({ elements: [], diagnostics: [] } as unknown as Parameters<
      ReturnType<EditorStore["getState"]>["setEvaluation"]
    >[0]);
    expect(s.getState().evaluation).not.toBeNull();

    s.getState().loadProject(emptyProject());
    expect(s.getState().evaluation).toBeNull();
    expect(s.getState().engineError).toBeNull();
  });
});

describe("placing reports how it went", () => {
  it("returns the new component, and a notice only when there is something to tell", () => {
    const s = store();
    const placed = s.getState().place("bus", { x: 100, y: 100 });
    expect(placed?.nodeId).toBe(s.getState().project.nodes[0]?.id);
    expect(placed?.notice).toBeUndefined();
  });
});
