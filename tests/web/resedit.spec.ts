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

test.use({ viewport: { width: 920, height: 640 } });

// The String Table item's row in the Resource View tree (the 16 px Classic rows).
const STRING_TABLE = { x: 110, y: 280 };

test("resedit: the Resource View and Insert open the string table", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/resedit/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("resedit.png");

  // A tree double-click opens the item's document in the tabbed area.
  await andFrame(page, () => page.mouse.dblclick(STRING_TABLE.x, STRING_TABLE.y));
  // Insert > String Table reaches the same document, so the screenshot stays deterministic
  // if a future theme changes the tree's row metrics.
  await andFrame(page, () => page.keyboard.press("Alt+i"));
  await andFrame(page, () => page.keyboard.press("s"));
  await expect(page).toHaveScreenshot("resedit-strings.png");

  // Typing in a selected caption cell starts its in-place editor.
  await andFrame(page, () => page.mouse.click(420, 132));
  await andFrame(page, async () => {
    await page.keyboard.type("Hello from the browser");
    await page.keyboard.press("Enter");
  });
  await expect(page).toHaveScreenshot("resedit-strings-edited.png");

  expect(problems).toEqual([]);
});
