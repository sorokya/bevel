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

// The window is 1120×760 at (8, 8), as in the harness snapshots.
test.use({ viewport: { width: 1140, height: 780 } });

// Page coordinates, measured from the harness layout: the document canvas starts at (34,
// 124); the Start Page's first recent-project row is at canvas (212, 196), and button1's
// center in the designer is at (146, 238) (the Layout toolbar that appears with the designer
// adds 31 px above the canvas).
const START_PROJECT = { x: 300, y: 331 };
const BUTTON1 = { x: 146, y: 238 };

test("workbench: start page, designer selection, theme and build", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (
      message.type() === "error" ||
      (message.type() === "warning" && message.text().startsWith("bevel"))
    ) {
      problems.push(`console ${message.type()}: ${message.text()}`);
    }
  });

  await page.goto("/workbench/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("workbench.png");

  // The Start Page's first recent-project row opens the designer.
  await andFrame(page, () => page.mouse.click(START_PROJECT.x, START_PROJECT.y));
  await expect(page).toHaveScreenshot("workbench-designer.png");

  // Clicking button1 selects it: handles appear, and the Properties window follows.
  await andFrame(page, () => page.mouse.click(BUTTON1.x, BUTTON1.y));
  await expect(page).toHaveScreenshot("workbench-selected.png");

  // View → Theme → XP. View's Theme item is the eleventh (separators are skipped).
  await page.keyboard.press("Alt+v");
  for (let i = 0; i < 10; i++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("Enter"));
  await expect(page).toHaveScreenshot("workbench-xp.png");

  // Back to Classic (Theme's first item), then Build → Build Solution. The app appends the
  // log on a 120 ms timer, so wait for the last tick before taking the frame.
  await page.keyboard.press("Alt+v");
  for (let i = 0; i < 10; i++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await andFrame(page, () => page.keyboard.press("Enter"));
  await page.mouse.click(600, 749);
  await page.keyboard.press("Alt+b");
  await andFrame(page, () => page.keyboard.press("Enter"));
  await page.waitForTimeout(1_200);
  await expect(page).toHaveScreenshot("workbench-build.png");

  expect(problems).toEqual([]);
});

test("workbench: breakpoint, debug toolbar and step", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (
      message.type() === "error" ||
      (message.type() === "warning" && message.text().startsWith("bevel"))
    ) {
      problems.push(`console ${message.type()}: ${message.text()}`);
    }
  });

  await page.goto("/workbench/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);

  // The Form1.cs code tab, then the caret to the button's Location assignment.
  await andFrame(page, () => page.mouse.click(230, 113));
  await andFrame(page, () => page.mouse.click(400, 230));
  await page.keyboard.press("Control+Home");
  for (let i = 0; i < 28; i++) await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("F9"));
  await andFrame(page, () => page.keyboard.press("F5"));

  // Locals is one of the bottom tool tabs beside Output and the debug windows.
  await andFrame(page, () => page.mouse.click(293, 730));
  await expect(page).toHaveScreenshot("workbench-debug.png");

  await andFrame(page, () => page.keyboard.press("F10"));
  await expect(page).toHaveScreenshot("workbench-debug-step.png");

  await andFrame(page, () => page.keyboard.press("Shift+F5"));
  await expect(page).toHaveScreenshot("workbench-debug-stopped.png");
  expect(problems).toEqual([]);
});
