// How the component dialogs behave: undo and Cancel, the focus on a field
// named by its path, numbers as a user types them, the question on a change
// of unit, a table pasted from a spreadsheet, the ratio of a relay input
// beside the installed one, and what the user states about an element.
import { expect, test, type Page } from "@playwright/test";
import type { Catalog, Node } from "../src/engine/bindings";
import type { DialogFocus } from "../src/store/ui";
import { addElement, confirm, dialog, openProperties, storedElement, storedNode, storedProject } from "./dialog-helpers";
import { connectPorts, getProject, nodeEngine, openApp, placeByClick } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

const field = (page: Page, path: string) => dialog(page).locator(`:is(input, select, textarea)[data-field="${path}"]`);

async function catalogue(): Promise<Catalog> {
  return ((await nodeEngine()).engineData() as { catalog: Catalog }).catalog;
}

/** Open the dialog of a component at a field, as a finding of the engine does. */
function openAt(page: Page, nodeId: string, focus: DialogFocus): Promise<void> {
  return page.evaluate(([id, at]) => window.__prc025!.openDialog({ kind: "component", nodeId: id, focus: at }), [nodeId, focus] as const);
}

async function place(page: Page, type: Parameters<typeof placeByClick>[1], x: number, y: number): Promise<Node> {
  const node = await placeByClick(page, type, x, y);
  await page.keyboard.press("Escape");
  return node;
}

test("the changes of a dialog are one undo step; Cancel leaves the project untouched", async ({ page }) => {
  const generator = await place(page, "syncGenerator", 300, 200);
  const before = await getProject(page);
  const enter = async () => {
    await openProperties(page, generator, "doubleClick");
    await field(page, "component.nameplateMva").fill("120");
    await field(page, "component.ratedKv").fill("13.8");
    await page.getByTestId("component-dialog-tab-fieldForcing").click();
    await page.getByTestId("field-forcing-entered").check();
    await field(page, "component.fieldForcing.maxMvar").fill("80");
  };

  await enter();
  await page.getByTestId("component-dialog-cancel").click();
  await expect(dialog(page)).toHaveCount(0);
  expect(await getProject(page)).toEqual(before);

  await enter();
  await confirm(page);
  const after = await getProject(page);
  expect(after.nodes[0]?.component).toMatchObject({ nameplateMva: 120, ratedKv: 13.8, fieldForcing: { maxMvar: 80 } });

  // One step back undoes the three entries together; one step forward brings them back.
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
  await page.keyboard.press("Control+y");
  expect(await getProject(page)).toEqual(after);

  // OK without a change is no step: the step before it is still the entries of the dialog.
  await openProperties(page, generator, "keyboard");
  await confirm(page);
  await page.keyboard.press("Control+z");
  expect(await getProject(page)).toEqual(before);
});

test("a field named by its path receives the focus, with its tab, its element and its part opened", async ({ page }) => {
  const transformer = await place(page, "transformer2W", 300, 160);
  const relay = await place(page, "relay", 520, 160);
  await openProperties(page, relay, "doubleClick");
  const distance = await addElement(page, "distance");
  const overcurrent = await addElement(page, "timeOvercurrent");
  await confirm(page);
  const close = async () => {
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
  };

  // A value on another tab of the component.
  await openAt(page, transformer.id, { field: "component.impedance.baseMva" });
  await expect(page.getByTestId("component-dialog-tab-impedance")).toHaveAttribute("aria-selected", "true");
  await expect(field(page, "component.impedance.baseMva")).toBeFocused();
  await close();

  // A value of an element: the tab of the elements, the element, and the part of the editor that holds it.
  await openAt(page, relay.id, { field: "elementOverride.kind", elementId: distance.id });
  await expect(page.getByTestId("component-dialog-tab-elements")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByTestId("element-editor")).toHaveAttribute("data-element", distance.id);
  await expect(page.getByTestId("element-part-override")).toHaveAttribute("aria-selected", "true");
  await expect(field(page, "elementOverride.kind")).toBeFocused();
  await close();

  await openAt(page, relay.id, { field: "pickupTolerance.type", elementId: overcurrent.id });
  await expect(page.getByTestId("element-editor")).toHaveAttribute("data-element", overcurrent.id);
  await expect(page.getByTestId("element-part-curve")).toHaveAttribute("aria-selected", "true");
  await expect(field(page, "pickupTolerance.type")).toBeFocused();
  await close();

  // A setting of the function itself.
  await openAt(page, relay.id, { field: "function.reach", elementId: distance.id });
  await expect(page.getByTestId("element-part-settings")).toHaveAttribute("aria-selected", "true");
  await expect(field(page, "function.reach")).toBeFocused();
  await close();
});

test("a number is read as the user types it, and the dialog shows what was understood", async ({ page }) => {
  const generator = await place(page, "syncGenerator", 300, 200);
  await openProperties(page, generator, "doubleClick");
  const row = (path: string) => field(page, path).locator("xpath=ancestor::*[contains(@class, 'field-row')][1]");

  // Nothing entered is shown as such; it is not 0.
  await expect(field(page, "component.ratedKv")).toHaveAttribute("placeholder", "not entered");
  await expect(field(page, "component.ratedKv")).toHaveAttribute("data-empty", "");

  // A decimal comma.
  await field(page, "component.ratedKv").fill("13,8");
  await expect(row("component.ratedKv").locator(".field-read")).toHaveText("Read as 13.8 kV");
  // An exponent.
  await field(page, "component.nameplateMva").fill("1.2e2");
  await expect(row("component.nameplateMva").locator(".field-read")).toHaveText("Read as 120 MVA");
  // Digits in groups of three with a decimal comma.
  await field(page, "component.grossMwReported").fill("1 050,5");
  await expect(row("component.grossMwReported").locator(".field-read")).toHaveText("Read as 1050.5 MW");
  // A plain number needs no remark.
  await field(page, "component.ratedPf").fill("0.85");
  await expect(row("component.ratedPf").locator(".field-read")).toHaveCount(0);

  // What is no number is refused and blocks OK until it is corrected.
  await field(page, "component.electedMw").fill("12..5");
  await expect(field(page, "component.electedMw")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByTestId("component-dialog-ok")).toBeDisabled();
  await field(page, "component.electedMw").fill("");
  await confirm(page);

  const stored = storedNode(await storedProject(page), generator.id).component;
  expect(stored).toMatchObject({ ratedKv: 13.8, nameplateMva: 120, grossMwReported: 1050.5, ratedPf: 0.85, electedMw: null });
});

test("the unit of a setting is not changed without asking what happens to the number", async ({ page }) => {
  const relay = await place(page, "relay", 400, 160);
  await openProperties(page, relay, "doubleClick");
  const { id } = await addElement(page, "timeOvercurrent");
  const unit = field(page, "function.unit");
  const before = await unit.inputValue();

  // No number entered: nothing to ask.
  await unit.selectOption("primaryAmps");
  await expect(page.getByTestId("unit-change")).toHaveCount(0);
  await expect(unit).toHaveValue("primaryAmps");
  await unit.selectOption(before);

  // With a number: the dialog asks, and says that the number is not converted.
  await field(page, "function.pickup").fill("5");
  await unit.selectOption("primaryAmps");
  await expect(page.getByTestId("unit-change")).toBeVisible();
  await expect(page.getByTestId("unit-change-message")).toContainText("not converted");
  await page.getByTestId("unit-change-cancel").click();
  await expect(unit).toHaveValue(before);
  await expect(field(page, "function.pickup")).toHaveValue("5");

  await unit.selectOption("primaryAmps");
  await page.getByTestId("unit-change-keep").click();
  await expect(page.getByTestId("unit-change")).toHaveCount(0);
  await expect(unit).toHaveValue("primaryAmps");
  await expect(field(page, "function.pickup")).toHaveValue("5");
  await confirm(page);

  const element = storedElement(await storedProject(page), relay.id, id);
  expect(element.function).toMatchObject({ unit: "primaryAmps", pickup: 5 });
});

test("rows copied from a spreadsheet are pasted into a table of points", async ({ page }) => {
  const relay = await place(page, "relay", 400, 160);
  await openProperties(page, relay, "doubleClick");
  const { id } = await addElement(page, "timeOvercurrent");
  await page.getByTestId("element-part-curve").click();
  await field(page, "function.curve.family").selectOption("custom");
  await page.getByTestId("points-function.curve.points-add").click();
  const first = field(page, "function.curve.points[0].multiple");
  await first.focus();
  // Three rows under a heading row, tabs between the columns, one decimal comma.
  await first.evaluate((element, text) => {
    const data = new DataTransfer();
    data.setData("text/plain", text);
    element.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  }, "Multiple\tTime\n2\t10\n5\t2,5\n10\t0.8\n");
  await expect(page.getByTestId("points-function.curve.points-pasted")).toContainText("3");
  await expect(field(page, "function.curve.points[2].timeS")).toHaveValue("0.8");
  await confirm(page);

  const element = storedElement(await storedProject(page), relay.id, id);
  expect(element.function).toMatchObject({
    curve: {
      family: "custom",
      points: [
        { multiple: 2, timeS: 10 },
        { multiple: 5, timeS: 2.5 },
        { multiple: 10, timeS: 0.8 },
      ],
    },
  });
});

test("the ratio programmed in the relay stands beside the installed one, and a difference is marked", async ({ page }) => {
  const texts = (await catalogue()).diagnostics;
  const ct = await place(page, "ct", 300, 200);
  const relay = await place(page, "relay", 520, 200);
  await connectPorts(page, [ct.name, "s"], [relay.name, "i"]);
  await openProperties(page, ct, "doubleClick");
  await field(page, "component.primaryA").fill("400");
  await field(page, "component.secondaryA").selectOption("5");
  await confirm(page);

  await openProperties(page, relay, "doubleClick");
  await page.getByTestId("component-dialog-tab-inputs").click();
  const installed = page.getByTestId(`installed-${ct.id}`);
  await expect(installed).toContainText("400 / 5 A");
  await expect(installed.getByTestId("ratio-mark")).toHaveAttribute("data-state", "unknown");

  await field(page, "component.inputs[0].config.ctPrimaryA").fill("400");
  await field(page, "component.inputs[0].config.ctSecondaryA").fill("5");
  await expect(installed.getByTestId("ratio-mark")).toHaveAttribute("data-state", "equal");

  // The same ratio written another way is the same ratio; another ratio is marked with the engine's text.
  await field(page, "component.inputs[0].config.ctPrimaryA").fill("80");
  await field(page, "component.inputs[0].config.ctSecondaryA").fill("1");
  await expect(installed.getByTestId("ratio-mark")).toHaveAttribute("data-state", "equal");
  await field(page, "component.inputs[0].config.ctPrimaryA").fill("60");
  await expect(installed.getByTestId("ratio-mark")).toHaveAttribute("data-state", "differs");
  await expect(installed.getByTestId("ratio-mark")).toContainText(texts.find((entry) => entry.code === "ct-ratio-mismatch")!.when);

  // An input a wire ends on cannot be removed here.
  await expect(page.getByTestId("input-remove-i")).toBeDisabled();
  await expect(page.getByTestId("input-remove-v")).toBeEnabled();
  await page.getByTestId("component-dialog-cancel").click();
});

test("an exclusion and a determination of the user carry the engine's texts; the determination is copied to other elements", async ({ page }) => {
  const catalog = await catalogue();
  const relay = await place(page, "relay", 400, 160);
  await openProperties(page, relay, "doubleClick");
  const first = await addElement(page, "instantaneous");
  const second = await addElement(page, "timeOvercurrent");
  await page.getByTestId(`element-item-${first.id}`).click();

  // The text of the exclusion is the engine's.
  await page.getByTestId("element-part-exclusion").click();
  await field(page, "exclusion.exclusion").selectOption("e2");
  await expect(page.getByTestId("exclusion-text")).toHaveText(catalog.exclusions.find((entry) => entry.id === "e2")!.text);
  // One that is not claimed on an element is not offered.
  const notClaimable = catalog.exclusions.filter((entry) => !entry.claimable).map((entry) => entry.id);
  expect(notClaimable.length).toBeGreaterThan(0);
  for (const id of notClaimable) await expect(field(page, "exclusion.exclusion").locator(`option[value="${id}"]`)).toHaveCount(0);
  await field(page, "exclusion.justification").fill("The element is supervised as the exclusion describes.");

  // No determination, no notice; with one, the notice of the engine.
  await page.getByTestId("element-part-override").click();
  await expect(page.getByTestId("override-notice")).toHaveCount(0);
  await field(page, "elementOverride.kind").selectOption("notSubject");
  await expect(page.getByTestId("override-notice")).toHaveText(catalog.overrideNotice);
  // A statement of the list is put into the reason, where it can be completed.
  await field(page, "elementOverride.statementType").selectOption("notLoadResponsive");
  const reason = await field(page, "elementOverride.reason").inputValue();
  expect(reason.length).toBeGreaterThan(10);
  await field(page, "elementOverride.reference").fill("Logic diagram 7, sheet 2");

  // Copied to the other element of the relay.
  await page.getByTestId(`override-copy-${second.id}`).check();
  await page.getByTestId("override-copy-apply").click();
  await page.getByTestId(`element-item-${second.id}`).click();
  await page.getByTestId("element-part-override").click();
  await expect(field(page, "elementOverride.kind")).toHaveValue("notSubject");
  await expect(page.getByTestId("override-notice")).toHaveText(catalog.overrideNotice);
  await confirm(page);

  const project = await storedProject(page);
  const wanted = { kind: "notSubject", statementType: "notLoadResponsive", reason, reference: "Logic diagram 7, sheet 2" };
  expect(storedElement(project, relay.id, first.id).elementOverride).toMatchObject(wanted);
  expect(storedElement(project, relay.id, second.id).elementOverride).toMatchObject(wanted);
  expect(storedElement(project, relay.id, first.id).exclusion).toMatchObject({ exclusion: "e2" });
  expect(storedElement(project, relay.id, second.id).exclusion).toBeNull();
});

test("the characteristic of a distance element is drawn by the engine as it is entered", async ({ page }) => {
  const relay = await place(page, "relay", 400, 160);
  await openProperties(page, relay, "doubleClick");
  await addElement(page, "distance");
  const sketch = page.getByTestId("rx-sketch");

  // Nothing entered: the sketch names what is missing, and 0 is not taken for the offset.
  await expect(sketch).toHaveAttribute("data-state", "incomplete");
  await expect(field(page, "function.offset")).toHaveAttribute("data-empty", "");
  await field(page, "function.reach").fill("10");
  await field(page, "function.mtaDeg").fill("85");
  await expect(sketch).toHaveAttribute("data-state", "incomplete");
  await field(page, "function.offset").fill("0");
  await expect(sketch).toHaveAttribute("data-state", "drawn");
  const region = sketch.locator("path.rx-operatingRegion").first();
  const drawn = await region.getAttribute("d");
  expect(drawn).toBeTruthy();

  // Another offset, another outline. (Another reach alone only changes the scale of the axes.)
  await field(page, "function.offset").fill("4");
  await expect.poll(() => region.getAttribute("d")).not.toBe(drawn);

  // Blinders are added to the drawing.
  await expect(sketch.locator("path.rx-blinder")).toHaveCount(0);
  await page.getByTestId("blinders-entered").check();
  await field(page, "function.blinders.resistiveReach").fill("2");
  await field(page, "function.blinders.angleDeg").fill("85");
  await expect(sketch.locator("path.rx-blinder")).toHaveCount(2);
  await page.getByTestId("component-dialog-cancel").click();
});

test("the Tab key goes through a dialog in the order of the screen", async ({ page }) => {
  const transformer = await place(page, "transformer2W", 300, 160);
  await openProperties(page, transformer, "doubleClick");
  await expect(page.getByTestId("field-name")).toBeFocused();
  const position = () =>
    page.evaluate(() => {
      const element = document.activeElement as HTMLElement;
      const box = element.getBoundingClientRect();
      return { top: Math.round(box.top), left: Math.round(box.left), inside: element.closest('[data-testid="component-dialog"]') !== null, id: element.dataset.testid ?? "" };
    });
  const stops = [await position()];
  for (let step = 0; step < 40 && stops[stops.length - 1]!.id !== "component-dialog-ok"; step++) {
    await page.keyboard.press("Tab");
    stops.push(await position());
  }
  expect(stops[stops.length - 1]!.id).toBe("component-dialog-ok");
  expect(stops.length).toBeGreaterThan(6);
  // Every stop is inside the dialog and lies below the one before it, or to its right on the same line.
  for (let index = 1; index < stops.length; index++) {
    const previous = stops[index - 1]!;
    const stop = stops[index]!;
    expect(stop.inside).toBe(true);
    expect(stop.top > previous.top || (Math.abs(stop.top - previous.top) < 12 && stop.left > previous.left), JSON.stringify([previous, stop])).toBe(true);
  }
});

test("a setting of an element outside its hard range is refused with the engine's text; outside the usual range it is cautioned and stored", async ({ page }) => {
  const catalog = await catalogue();
  const when = (code: string) => catalog.diagnostics.find((entry) => entry.code === code)!.when;
  const spec = catalog.fields.find((entry) => entry.scope === "element" && entry.kind === "distance" && entry.path === "function.mtaDeg")!;
  expect(spec.min).not.toBeNull();
  expect(spec.usualMin).toBeGreaterThan(spec.min!);
  const relay = await place(page, "relay", 400, 160);
  await openProperties(page, relay, "doubleClick");
  const { id } = await addElement(page, "distance");
  const angle = field(page, "function.mtaDeg");
  const row = angle.locator("xpath=ancestor::*[contains(@class, 'field-row')][1]");
  const ok = page.getByTestId("component-dialog-ok");

  // Above the hard limit: refused, OK is blocked, and the part and the tab that hold the entry are marked.
  await angle.fill(String(spec.max! + 10));
  await expect(row.locator(".field-error")).toContainText(when("value-out-of-range"));
  await expect(row.locator(".field-error")).toContainText(`${spec.min} to ${spec.max}`);
  await expect(ok).toBeDisabled();
  await page.getByTestId("element-part-notes").click();
  await expect(page.getByTestId("element-part-settings").locator(".dialog-tab-mark")).toHaveCount(1);
  await page.getByTestId("element-part-settings").click();

  // Inside the hard range and below the usual one: a caution, and OK works.
  const unusual = (spec.min! + spec.usualMin!) / 2;
  await angle.fill(String(unusual));
  await expect(row.locator(".field-error")).toHaveCount(0);
  await expect(row.locator(".field-warning")).toContainText(when("value-unusual"));
  await expect(row.locator(".field-warning")).toContainText(`${spec.usualMin} to ${spec.usualMax}`);
  await expect(page.getByTestId("element-part-settings").locator(".dialog-tab-mark")).toHaveCount(0);
  await confirm(page);
  expect(storedElement(await storedProject(page), relay.id, id).function).toMatchObject({ mtaDeg: unusual });
});
