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

test.use({ viewport: { width: 660, height: 480 } });

// The form opens at (8, 8), as in the harness: positions match its snapshots
// (examples/explorer/tests/snapshots).
const VIEW_MENU = { x: 88, y: 40 };
const ADDRESS_ARROW = { x: 626, y: 90 };
/** The list's rows are 17 px tall; the first one's middle is at y 131. */
const row = (n: number) => ({ x: 250, y: 131 + 17 * n });

test("explorer: menus, dropdown, list and message box", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/explorer/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("explorer.png");

  // The View menu, and its Arrange Icons submenu through the keyboard.
  await andFrame(page, () => page.mouse.click(VIEW_MENU.x, VIEW_MENU.y));
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("ArrowRight"));
  await expect(page).toHaveScreenshot("explorer-menu.png");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await andFrame(page, () => page.keyboard.press("Escape"));

  // The address box's list opens over the window and closes on an outside click.
  await andFrame(page, () => page.mouse.click(ADDRESS_ARROW.x, ADDRESS_ARROW.y));
  await expect(page).toHaveScreenshot("explorer-address.png");
  await andFrame(page, () => page.mouse.click(400, 300));

  // A double click opens My Documents; Backspace goes back up.
  await andFrame(page, () => page.mouse.dblclick(row(0).x, row(0).y));
  await expect(page).toHaveScreenshot("explorer-documents.png");
  await andFrame(page, () => page.keyboard.press("Backspace"));

  // Delete asks first; N answers No.
  await andFrame(page, () => page.mouse.click(row(3).x, row(3).y));
  await andFrame(page, () => page.keyboard.press("Delete"));
  await expect(page).toHaveScreenshot("explorer-delete.png");
  await andFrame(page, () => page.keyboard.press("n"));
  await expect(page).toHaveScreenshot("explorer-after.png");
  expect(problems).toEqual([]);
});
