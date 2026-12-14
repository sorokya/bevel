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

test.use({ viewport: { width: 980, height: 630 } });

// The window opens at (8, 8), as in the harness: positions match its snapshots
// (examples/spy/tests/snapshots). The toolbar is flat and icon-only.
const SHELL_PLUS = { x: 66, y: 254 };
const MESSAGES = { x: 149, y: 68 };
const FIND_WINDOW = { x: 99, y: 68 };
// Find Window: the finder box, and the Lumen Editor frame in the inline preview.
const FINDER_TOOL = { x: 297, y: 225 };
const PREVIEW_EDITOR = { x: 346, y: 340 };

test("spy: trees, messages and the finder", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/spy/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("spy.png");

  // The Shell Window frame expands to show its client, console and status children.
  await andFrame(page, () => page.mouse.click(SHELL_PLUS.x, SHELL_PLUS.y));
  await expect(page).toHaveScreenshot("spy-tree.png");

  // The Messages toolbar button opens the log child with its seeded lines.
  await andFrame(page, () => page.mouse.click(MESSAGES.x, MESSAGES.y));
  await expect(page).toHaveScreenshot("spy-messages.png");

  // The finder drags over the preview and fills the handle/caption/class fields live.
  await andFrame(page, () => page.mouse.click(FIND_WINDOW.x, FIND_WINDOW.y));
  await andFrame(page, async () => {
    await page.mouse.move(FINDER_TOOL.x, FINDER_TOOL.y);
    await page.mouse.down();
    await page.mouse.move(PREVIEW_EDITOR.x, PREVIEW_EDITOR.y, { steps: 6 });
  });
  await expect(page).toHaveScreenshot("spy-find.png");
  await page.mouse.up();

  expect(problems).toEqual([]);
});
