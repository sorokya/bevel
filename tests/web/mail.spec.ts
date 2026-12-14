import { expect, test, type Page } from "@playwright/test";

/** Presented frames so far, from the counter bevel keeps on its canvas. */
async function frames(page: Page): Promise<number> {
  return Number((await page.locator("canvas").getAttribute("data-bevel-frames")) ?? 0);
}

test.use({ viewport: { width: 920, height: 620 } });

// The 900×600 window opens at (8, 8), as in the harness; the snapshots are the same frame.
test("mail: Classic and XP", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/mail/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("mail.png");

  // The demo's hidden theme cycle: Classic → XP.
  const seen = await frames(page);
  await page.keyboard.press("Control+Shift+T");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(seen);
  await expect(page).toHaveScreenshot("mail-xp.png");

  expect(problems).toEqual([]);
});
