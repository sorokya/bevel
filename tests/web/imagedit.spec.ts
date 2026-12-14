import { expect, test, type Page } from "@playwright/test";

/** Presented frames so far, from the counter bevel keeps on its canvas. */
async function frames(page: Page): Promise<number> {
  return Number((await page.locator("canvas").getAttribute("data-bevel-frames")) ?? 0);
}

/** Does `action` and waits until bevel has presented a frame after it. */
async function andFrame(page: Page, action: () => Promise<void>) {
  const seen = await frames(page);
  await action();
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(seen);
}

test.use({ viewport: { width: 980, height: 610 } });

// The window opens at (8, 8), as in the harness: positions match its snapshots
// (examples/imagedit/tests/snapshots).
const RED_SWATCH = { x: 220, y: 531 };
/** Image pixel (10, 10) at the opening 6× zoom. */
const CANVAS = { x: 131, y: 144 };
const LINE_END = { x: 220, y: 144 };
const ZOOM_IN = { x: 231, y: 68 };
const GRID = { x: 277, y: 68 };

test("imagedit: paint, zoom and grid", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/imagedit/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("imagedit.png");

  // The ninth palette swatch is red; a pencil click paints one pixel, a drag a line.
  await andFrame(page, () => page.mouse.click(RED_SWATCH.x, RED_SWATCH.y));
  await andFrame(page, () => page.mouse.click(CANVAS.x, CANVAS.y));
  await andFrame(page, async () => {
    await page.mouse.move(CANVAS.x, CANVAS.y);
    await page.mouse.down();
    await page.mouse.move(LINE_END.x, LINE_END.y, { steps: 8 });
    await page.mouse.up();
  });
  await expect(page).toHaveScreenshot("imagedit-painted.png");

  // Zoom in one step (6× → 8×) and hide the pixel grid.
  await andFrame(page, () => page.mouse.click(ZOOM_IN.x, ZOOM_IN.y));
  await expect(page).toHaveScreenshot("imagedit-zoomed.png");
  await andFrame(page, () => page.mouse.click(GRID.x, GRID.y));
  await expect(page).toHaveScreenshot("imagedit-nogrid.png");

  expect(problems).toEqual([]);
});
