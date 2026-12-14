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

test.use({ viewport: { width: 960, height: 630 } });

// The window opens at (8, 8), as in the harness: positions match its snapshots
// (examples/notebook/tests/snapshots). Untitled1 is the bottom child of the cascade.
const UNTITLED1_CAPTION = { x: 120, y: 92 };

test("notebook: cascaded MDI children and activation", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/notebook/?noblink");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("notebook.png");

  // Clicking a caption activates and raises that child: it comes to the front with the
  // active caption.
  await andFrame(page, () => page.mouse.click(UNTITLED1_CAPTION.x, UNTITLED1_CAPTION.y));
  await expect(page).toHaveScreenshot("notebook-active.png");

  expect(problems).toEqual([]);
});
