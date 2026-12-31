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

test.use({ viewport: { width: 523, height: 405 } });

// The 503×385 dialog opens at (8, 8), as in the harness. The Classic client starts at
// (11, 30); the navigation row's Next button is at client (331, 329), 75×23.
const NEXT = { x: 379, y: 370 };
/** The "I accept" radio on the license page: client (16, 278). */
const ACCEPT = { x: 40, y: 316 };

test("setup: welcome, license and customer pages", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/setup/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("setup.png");

  // Welcome -> License Agreement; Next is disabled until the terms are accepted.
  await andFrame(page, () => page.mouse.click(NEXT.x, NEXT.y));
  await expect(page).toHaveScreenshot("setup-license.png");

  await andFrame(page, () => page.mouse.click(ACCEPT.x, ACCEPT.y));
  await andFrame(page, () => page.mouse.click(NEXT.x, NEXT.y));
  await expect(page).toHaveScreenshot("setup-customer.png");

  expect(problems).toEqual([]);
});
