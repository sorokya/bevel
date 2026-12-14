import { expect, test, type Page } from "@playwright/test";

/** Presented frames so far, from the counter bevel keeps on its canvas. */
async function frames(page: Page): Promise<number> {
  return Number((await page.locator("canvas").getAttribute("data-bevel-frames")) ?? 0);
}

test.use({ viewport: { width: 611, height: 430 } });

// The 591×400 window opens at (8, 8), as in the harness; the snapshots are the same frame.
test("writepad: Classic and XP", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/writepad/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("writepad.png");

  // The demo's hidden theme cycle: Classic → XP.
  const seen = await frames(page);
  await page.keyboard.press("Control+Shift+T");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(seen);
  await expect(page).toHaveScreenshot("writepad-xp.png");

  expect(problems).toEqual([]);
});
