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

test.use({ viewport: { width: 1140, height: 740 } });

// The 1120×720 window opens at (8, 8), as in the harness. The standard toolbar's Preview
// button is at desktop (116, 54), 24×22; examples/reports/src/tests.rs asserts this point.
const PREVIEW = { x: 128, y: 65 };

test("reports: designer and preview", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/reports/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("reports.png");

  // Preview opens the modal print-preview window at a fit zoom.
  await andFrame(page, () => page.mouse.click(PREVIEW.x, PREVIEW.y));
  await expect(page).toHaveScreenshot("reports-preview.png");

  expect(problems).toEqual([]);
});
