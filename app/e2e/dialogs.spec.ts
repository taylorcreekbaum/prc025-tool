// Property dialogs: where they open, how the focus is kept inside, and how
// an entry that blocks OK is pointed out.
import { expect, test, type Page } from "@playwright/test";
import type { Component } from "../src/engine/bindings";
import type { DialogFocus } from "../src/store/ui";
import { nodePoint, openApp, placeByClick, selectedNames, waitForEvaluation } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

const dialog = (page: Page) => page.getByTestId("component-dialog");

/** Open the property dialog of a component as the results panel does, optionally at a place. */
function openAt(page: Page, nodeId: string, focus?: DialogFocus): Promise<void> {
  return page.evaluate(
    ([id, at]) => window.__prc025!.openDialog({ kind: "component", nodeId: id, focus: at ?? undefined }),
    [nodeId, focus ?? null] as const,
  );
}

/** True when the focus is on something inside the dialog. */
const focusInside = (page: Page) =>
  page.evaluate(() => document.activeElement?.closest('[data-testid="component-dialog"]') != null);

test("a dialog opens on the tab and at the field it is asked for", async ({ page }) => {
  const generator = await placeByClick(page, "syncGenerator", 300, 200);
  const close = async () => {
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
  };

  // Nothing asked: the first field.
  await openAt(page, generator.id);
  await expect(page.getByTestId("field-name")).toBeFocused();
  await close();

  // A field, by its field path on the node.
  await openAt(page, generator.id, { field: "notes" });
  await expect(page.getByTestId("field-notes")).toBeFocused();
  await close();

  // A tab. The focus goes to what that tab shows, not to a field of a hidden one.
  await openAt(page, generator.id, { tab: "fieldForcing" });
  await expect(page.getByTestId("component-dialog-tab-fieldForcing")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByTestId("field-forcing-entered")).toBeVisible();
  await expect(page.getByTestId("field-forcing-entered")).toBeFocused();
  await close();

  // A field on another tab than the one asked for: the field wins, its tab is shown.
  await openAt(page, generator.id, { tab: "fieldForcing", field: "rotation" });
  await expect(page.getByTestId("component-dialog-tab-general")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByTestId("field-rotation")).toBeFocused();
  await close();

  // A field the dialog does not have: opened as usual.
  await openAt(page, generator.id, { field: "noSuchField", elementId: "none" });
  await expect(page.getByTestId("field-name")).toBeFocused();
  await close();

  // A value of the component, by its path in the project file: its field.
  await openAt(page, generator.id, { field: "component.ratedKv" });
  await expect(page.getByTestId("component-dialog-tab-general")).toHaveAttribute("aria-selected", "true");
  await expect(dialog(page).locator('[data-field="component.ratedKv"]')).toBeFocused();
  await close();

  // The project dialogs take the same hint: the field path on the project.
  await page.evaluate(() => window.__prc025!.openDialog({ kind: "projectInfo", focus: { field: "info.entityName" } }));
  await expect(page.getByTestId("field-entity-name")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("project-info-dialog")).toHaveCount(0);
});

test("a finding in the results opens the properties at the field it names", async ({ page }) => {
  const generator = await placeByClick(page, "syncGenerator", 300, 200);
  await placeByClick(page, "load", 500, 200);
  await page.keyboard.press("Escape");
  await waitForEvaluation(page);

  // A finding as the engine reports it: the component and the field path on it.
  await page.evaluate((nodeId) => {
    const hook = window.__prc025!;
    const evaluation = hook.getEvaluation()!;
    hook.setEvaluation({
      ...evaluation,
      diagnostics: [
        ...evaluation.diagnostics,
        {
          severity: "warning",
          code: "value-out-of-range",
          message: "The notes say nothing.",
          at: { target: "node", nodeId, elementId: null, edgeId: null, path: "notes" },
          related: [],
        },
      ],
    });
  }, generator.id);

  const row = page.getByTestId("results-diagnostics").locator("li", { hasText: "The notes say nothing." });
  await expect(row).toBeVisible();
  await row.getByTestId("diagnostic-open").click();
  await expect(dialog(page)).toBeVisible();
  await expect(page.getByTestId("field-notes")).toBeFocused();
  expect(await selectedNames(page)).toEqual(["G1"]);

  // What is typed there is stored with OK.
  await page.keyboard.type("Checked on site.");
  await page.getByTestId("component-dialog-ok").click();
  await expect(dialog(page)).toHaveCount(0);
  expect((await page.evaluate(() => window.__prc025!.getProject())).nodes[0]?.notes).toBe("Checked on site.");
});

test("the focus cannot leave a dialog with tabs, and the page behind it is out of reach", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  const point = await nodePoint(page, "G1");
  await page.mouse.dblclick(point.x, point.y);
  await expect(dialog(page)).toBeVisible();
  await expect(page.locator("#root")).toHaveAttribute("inert", "");

  // From the second tab backwards: this used to land on a button behind the dialog.
  await page.getByTestId("component-dialog-tab-fieldForcing").click();
  await page.getByTestId("component-dialog-tab-fieldForcing").focus();
  await page.keyboard.press("Shift+Tab");
  expect(await focusInside(page)).toBe(true);
  for (let step = 0; step < 8; step++) {
    await page.keyboard.press("Shift+Tab");
    expect(await focusInside(page)).toBe(true);
  }
  for (let step = 0; step < 8; step++) {
    await page.keyboard.press("Tab");
    expect(await focusInside(page)).toBe(true);
  }
  // Enter on whatever has the focus never operates the page behind.
  await expect(page.getByTestId("results-body")).toBeVisible();

  // After a click on the title the dialog itself holds the focus. Backwards
  // from there is the last stop, forwards the first; it used to be the page.
  await dialog(page).locator(".dialog-title").click();
  await page.keyboard.press("Shift+Tab");
  await expect(page.getByTestId("component-dialog-apply")).toBeFocused();
  await dialog(page).locator(".dialog-title").click();
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("component-dialog-tab-fieldForcing")).toBeFocused();
  // With the focus nowhere (what held it is gone), the keys still lead back in.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press("Shift+Tab");
  await expect(page.getByTestId("component-dialog-apply")).toBeFocused();

  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator("#root")).not.toHaveAttribute("inert", "");
  await expect(page.getByTestId("results-body")).toBeVisible();
});

test("an entry that blocks OK is pointed out on its tab; Enter while composing text is left to the text", async ({ page }) => {
  await placeByClick(page, "syncGenerator", 300, 200);
  const point = await nodePoint(page, "G1");
  await page.mouse.dblclick(point.x, point.y);
  const name = page.getByTestId("field-name");
  await expect(name).toBeFocused();

  // Enter that confirms a composed character (Japanese, Chinese, Korean input) is not "OK".
  await name.evaluate((element) =>
    element.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true, isComposing: true })),
  );
  await expect(dialog(page)).toBeVisible();

  // An empty name blocks OK. Seen from the other tab, the tab that holds it is marked and named.
  const general = page.getByTestId("component-dialog-tab-general");
  await name.fill("");
  await page.getByTestId("component-dialog-tab-fieldForcing").click();
  await expect(general).toHaveAttribute("data-invalid", "true");
  await expect(general).toContainText("has an entry to correct");
  await expect(page.getByTestId("component-dialog-invalid")).toContainText("General");
  await expect(page.getByTestId("component-dialog-ok")).toBeDisabled();
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();

  // Corrected: the mark goes and OK works.
  await general.click();
  await name.fill("GEN-A");
  await expect(general).not.toHaveAttribute("data-invalid", "true");
  await expect(page.getByTestId("component-dialog-invalid")).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  expect((await page.evaluate(() => window.__prc025!.getProject())).nodes[0]?.name).toBe("GEN-A");
});

test("the engine fills in what a dialog leaves out of a part it adds", async ({ page }) => {
  const complete = (partial: { type: Component["type"] } & Record<string, unknown>) =>
    page.evaluate((component) => window.__prc025!.completeComponent(component), partial);

  // A trip unit added to a breaker.
  const breaker = await complete({ type: "breaker", normallyOpen: true, tripUnit: { model: "Trip unit 6.0" } });
  expect(breaker).toEqual({
    type: "breaker",
    normallyOpen: true,
    tripUnit: {
      manufacturer: "",
      model: "Trip unit 6.0",
      settingsReference: "",
      settingsDate: "",
      sensorA: null,
      plugA: null,
      longTimePickupA: null,
      nonAdjustable: false,
      elements: [],
    },
  });

  // A protection element of each kind added to a relay: an id and the kind are all a dialog has to give.
  const kinds = ["distance", "overcurrent", "voltageRestrained", "voltageControlled"] as const;
  const relay = await complete({
    type: "relay",
    model: "ERM-300G",
    elements: kinds.map((type, index) => ({ id: `el_${index}`, function: { type } })),
  });
  if (relay.type !== "relay") throw new Error("not a relay");
  expect(relay.model).toBe("ERM-300G");
  // The inputs of a relay that were left out are those of a new relay: one for current, one for voltage.
  expect(relay.inputs.map((input) => [input.id, input.config.type])).toEqual([
    ["i", "current"],
    ["v", "voltage"],
  ]);
  expect(relay.elements.map((element) => [element.id, element.function.type])).toEqual(
    kinds.map((type, index) => [`el_${index}`, type]),
  );
  for (const element of relay.elements) {
    expect(element).toMatchObject({
      label: "",
      enabled: true,
      currentInputs: [],
      voltageInput: null,
      exclusion: null,
      elementOverride: null,
      simulations: [],
    });
    // Settings that were not entered are "not entered", not zero.
    expect(Object.keys(element.function).length).toBeGreaterThan(3);
  }
  const distance = relay.elements[0]!.function;
  expect(distance).toMatchObject({ type: "distance", shape: "mho", reach: null, unit: "secondaryOhms" });

  // Parts within parts, and what was given is kept.
  const nested = await complete({
    type: "relay",
    elements: [
      {
        id: "el_x",
        label: "21P Zone 2",
        function: { type: "distance", reach: 12.5, loadEncroachment: { type: "impedanceArc" } },
      },
    ],
  });
  if (nested.type !== "relay") throw new Error("not a relay");
  expect(nested.elements[0]).toMatchObject({ label: "21P Zone 2" });
  expect(nested.elements[0]!.function).toMatchObject({
    reach: 12.5,
    loadEncroachment: { type: "impedanceArc", reach: null, positiveAngleDeg: null, negativeAngleDeg: null },
  });

  // What the engine cannot read is refused with its message, for the dialog to show.
  const refused = await page.evaluate(() =>
    window.__prc025!
      .completeComponent({ type: "relay", elements: [{ function: { type: "distance" } }] })
      .then(
        () => null,
        (cause: unknown) => (cause instanceof Error ? cause.message : String(cause)),
      ),
  );
  expect(refused).toContain("missing field `id`");
});
