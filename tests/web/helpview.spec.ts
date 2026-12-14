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

test.use({ viewport: { width: 760, height: 540 } });

// The window opens at (8, 8), as in the harness: positions match its snapshots
// (examples/helpview/tests/snapshots). The Contents rows are 18 px apart.
const CONTENTS_WIDGETS = { x: 80, y: 159 };
const CONTENTS_GETTING_STARTED = { x: 80, y: 141 };
/** "Your first window", the first link in the opening topic. */
const FIRST_LINK = { x: 380, y: 234 };
/** The toolbar's Back button (second cell, 56 px each). */
const BACK = { x: 96, y: 78 };

test("helpview: contents, links and history", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/helpview/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("helpview.png");

  // A book in Contents expands on one click and shows its topic.
  await andFrame(page, () => page.mouse.click(CONTENTS_WIDGETS.x, CONTENTS_WIDGETS.y));
  await expect(page).toHaveScreenshot("helpview-contents.png");

  // The first page, then the local link to Your first window.
  await andFrame(page, () =>
    page.mouse.click(CONTENTS_GETTING_STARTED.x, CONTENTS_GETTING_STARTED.y),
  );
  await andFrame(page, () => page.mouse.click(FIRST_LINK.x, FIRST_LINK.y));
  await expect(page).toHaveScreenshot("helpview-link.png");

  // Back returns to Getting started.
  await andFrame(page, () => page.mouse.click(BACK.x, BACK.y));
  await expect(page).toHaveScreenshot("helpview-back.png");

  expect(problems).toEqual([]);
});
