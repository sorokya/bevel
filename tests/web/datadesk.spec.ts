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

// The form opens at (8, 8), as in the harness: positions match its snapshots
// (examples/datadesk/tests/snapshots).
const NEXT = { x: 60, y: 63 };
const DATA_TAB = { x: 226, y: 88 };
const SQL_TAB = { x: 255, y: 88 };
/** The Name column's header, in the first row of the grid. */
const NAME_HEADER = { x: 330, y: 108 };

test("datadesk: navigator, sort and SQL page", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/datadesk/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("datadesk.png");

  // The navigator's Next button moves the current record.
  await andFrame(page, () => page.mouse.click(NEXT.x, NEXT.y));
  await expect(page).toHaveScreenshot("datadesk-next.png");

  // Sorting by the Name column's header.
  await andFrame(page, () => page.mouse.click(NAME_HEADER.x, NAME_HEADER.y));
  await expect(page).toHaveScreenshot("datadesk-sorted.png");

  // The SQL page, then back to the data.
  await andFrame(page, () => page.mouse.click(SQL_TAB.x, SQL_TAB.y));
  await expect(page).toHaveScreenshot("datadesk-sql.png");
  await andFrame(page, () => page.mouse.click(DATA_TAB.x, DATA_TAB.y));

  expect(problems).toEqual([]);
});
