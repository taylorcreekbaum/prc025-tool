// Small windows and exact zoom: what must stay visible, and what must stay sharp.
import { expect, test, type Page } from "@playwright/test";
import { nodeByName, nodePoint, openApp, placeByClick, getProject, names } from "./helpers";

test.beforeEach(async ({ page }) => {
  await openApp(page);
});

const viewport = (page: Page) =>
  page.locator(".react-flow__viewport").evaluate((element) => {
    const matrix = new DOMMatrixReadOnly(getComputedStyle(element).transform);
    return { x: matrix.e, y: matrix.f, zoom: matrix.a };
  });

for (const size of [
  { width: 1280, height: 720 },
  { width: 1024, height: 640 },
]) {
  test(`at ${size.width}x${size.height} the whole palette is on screen and the results leave room for the diagram`, async ({ page }) => {
    await page.setViewportSize(size);
    await expect(page.getByTestId("results-body")).toBeVisible();

    // Every palette item, down to the relay, without scrolling.
    const items = page.locator('[data-testid^="palette-"]');
    await expect(items).toHaveCount(13);
    for (const item of await items.all()) await expect(item).toBeInViewport({ ratio: 1 });
    const scrolls = await page
      .getByTestId("palette")
      .evaluate((palette) =>
        [palette, ...palette.querySelectorAll("*")].some((element) => element.scrollHeight > element.clientHeight + 1 && getComputedStyle(element).overflowY !== "visible"),
      );
    expect(scrolls).toBe(false);

    // The results panel dragged as far up as it goes takes at most half of the window.
    const grip = (await page.getByTestId("results-resizer").boundingBox())!;
    await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
    await page.mouse.down();
    await page.mouse.move(grip.x + grip.width / 2, 0, { steps: 6 });
    await page.mouse.up();
    const panel = (await page.getByTestId("results-panel").boundingBox())!;
    expect(panel.height).toBeLessThanOrEqual(size.height / 2 + 1);
    expect(panel.height).toBeGreaterThan(size.height / 2 - 60);
    const canvas = (await page.getByTestId("canvas").boundingBox())!;
    expect(canvas.height).toBeGreaterThan(size.height * 0.3);
    // The keyboard does not take it further either.
    await page.getByTestId("results-resizer").focus();
    for (let step = 0; step < 30; step++) await page.keyboard.press("ArrowUp");
    expect((await page.getByTestId("results-panel").boundingBox())!.height).toBeLessThanOrEqual(size.height / 2 + 1);
    // The palette is still complete next to the tall panel.
    for (const item of await items.all()) await expect(item).toBeInViewport({ ratio: 1 });
  });
}

test("at 100 % the diagram sits on whole pixels", async ({ page }) => {
  await placeByClick(page, "grid", 300, 60);
  await placeByClick(page, "bus", 310, 200);
  await placeByClick(page, "transformer2W", 530, 330);

  // Fit leaves an arbitrary zoom and offset; back to 100 % from there.
  await page.getByTestId("tool-fit").click();
  await expect.poll(async () => (await viewport(page)).zoom).not.toBe(1);
  await page.getByTestId("tool-zoom-reset").click();
  await expect.poll(async () => (await viewport(page)).zoom).toBe(1);
  let view = await viewport(page);
  expect([view.x, view.y]).toEqual([Math.round(view.x), Math.round(view.y)]);

  // After zooming with the wheel about an arbitrary point, too.
  const point = await nodePoint(page, "BUS1");
  await page.mouse.move(point.x + 37.5, point.y + 21.5);
  await page.mouse.wheel(0, -240);
  await expect.poll(async () => (await viewport(page)).zoom).not.toBe(1);
  await page.getByTestId("tool-zoom-reset").click();
  await expect.poll(async () => (await viewport(page)).zoom).toBe(1);
  view = await viewport(page);
  expect([view.x, view.y]).toEqual([Math.round(view.x), Math.round(view.y)]);
  // Nothing in the document changed.
  expect((await nodeByName(page, "BUS1")).x).toBe((await getProject(page)).nodes[1]!.x);
  expect(await names(page)).toEqual(["BUS1", "GRID1", "T1"]);
});
