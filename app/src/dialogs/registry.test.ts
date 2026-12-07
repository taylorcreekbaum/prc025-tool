import { describe, expect, it, vi } from "vitest";
import { GenericDialog } from "./GenericDialog";
import { ProjectInfoPlaceholder, StudySettingsPlaceholder } from "./placeholders";
import {
  extraProjectDialogs,
  getComponentDialog,
  getProjectDialog,
  hasComponentDialog,
  registerComponentDialog,
  registerProjectDialog,
  subscribeProjectDialogs,
  type ComponentDialog,
  type ProjectDialog,
} from "./registry";

const componentDialog = (): ComponentDialog => () => null;
const projectDialog = (): ProjectDialog => () => null;

describe("which dialog opens for a component", () => {
  it("is the generic one until a dialog is registered for the type, then that one", () => {
    expect(hasComponentDialog("relay")).toBe(false);
    expect(getComponentDialog("relay")).toBe(GenericDialog);

    const relayDialog = componentDialog();
    registerComponentDialog("relay", relayDialog);
    expect(hasComponentDialog("relay")).toBe(true);
    expect(getComponentDialog("relay")).toBe(relayDialog);
    // Other types are not affected.
    expect(getComponentDialog("ct")).toBe(GenericDialog);

    // A later registration replaces the earlier one.
    const better = componentDialog();
    registerComponentDialog("relay", better);
    expect(getComponentDialog("relay")).toBe(better);
  });
});

describe("project dialogs", () => {
  it("start as placeholders in the two toolbar slots; a registration replaces the placeholder", () => {
    expect(getProjectDialog("projectInfo")).toBe(ProjectInfoPlaceholder);
    expect(getProjectDialog("studySettings")).toBe(StudySettingsPlaceholder);
    expect(getProjectDialog("revisions")).toBeUndefined();
    expect(extraProjectDialogs()).toEqual([]);

    const info = projectDialog();
    registerProjectDialog("projectInfo", info);
    expect(getProjectDialog("projectInfo")).toBe(info);
    // The two fixed slots keep their own toolbar buttons: no second one appears.
    expect(extraProjectDialogs()).toEqual([]);
  });

  it("a slot under another name with a button gets a toolbar button, and the toolbar is told", () => {
    const listener = vi.fn();
    const unsubscribe = subscribeProjectDialogs(listener);
    const before = extraProjectDialogs();

    const revisions = projectDialog();
    registerProjectDialog("revisions", revisions, { label: "Revision history" });
    expect(listener).toHaveBeenCalledTimes(1);
    expect(getProjectDialog("revisions")).toBe(revisions);
    const listed = extraProjectDialogs();
    expect(listed).not.toBe(before);
    expect(listed.map((entry) => [entry.slot, entry.button?.label])).toEqual([["revisions", "Revision history"]]);
    // The same array until the list changes (a requirement of useSyncExternalStore).
    expect(extraProjectDialogs()).toBe(listed);

    // Without a button the dialog is opened from code only.
    const signatures = projectDialog();
    registerProjectDialog("signatures", signatures);
    expect(getProjectDialog("signatures")).toBe(signatures);
    expect(extraProjectDialogs().map((entry) => entry.slot)).toEqual(["revisions"]);

    // In registration order.
    registerProjectDialog("capability", projectDialog(), { label: "Capability data" });
    expect(extraProjectDialogs().map((entry) => entry.slot)).toEqual(["revisions", "capability"]);

    const calls = listener.mock.calls.length;
    unsubscribe();
    registerProjectDialog("more", projectDialog(), { label: "More" });
    expect(listener).toHaveBeenCalledTimes(calls);
  });
});
