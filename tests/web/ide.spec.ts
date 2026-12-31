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

// The window is 1040×760 at (8, 8), as in the harness snapshots.
test.use({ viewport: { width: 1060, height: 780 } });

/** Button1's center in the designer, in window coordinates. */
const BUTTON1 = { x: 382, y: 232 };

test("ide: designer selection and theme switching", async ({ page }) => {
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

  await page.goto("/ide/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("ide.png");

  // Clicking Button1 in the form selects it: handles appear and the Object Inspector's
  // component box and Properties list follow.
  await andFrame(page, () => page.mouse.click(BUTTON1.x, BUTTON1.y));
  await expect(page).toHaveScreenshot("ide-selected.png");

  // The status bar gives the form the focus, then the View menu's Theme submenu picks XP.
  await andFrame(page, () => page.mouse.click(600, 749));
  await page.keyboard.press("Alt+v");
  for (let i = 0; i < 6; i++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("Enter"));
  await expect(page).toHaveScreenshot("ide-xp.png");

  // View → Float Active Pane: the active tool pane becomes a virtual tool window over the
  // main one.
  await andFrame(page, () => page.mouse.click(600, 749));
  await page.keyboard.press("Alt+v");
  for (let i = 0; i < 8; i++) await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("Enter"));
  await expect(page).toHaveScreenshot("ide-floating.png");

  // Pin the Project Manager to the left auto-hide strip and hover its tab: the flyout
  // opens over the docked panes.
  await andFrame(page, () => page.mouse.click(256, 156));
  await expect(page).toHaveScreenshot("ide-autohide.png");
  await andFrame(page, () => page.mouse.move(20, 170));
  await page.waitForTimeout(700);
  await expect(page).toHaveScreenshot("ide-flyout.png");
  expect(problems).toEqual([]);
});

test("ide: debugger keys, breakpoints and step", async ({ page }) => {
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

  await page.goto("/ide/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);

  // The Unit1.cpp document tab, then the caret down to the caption assignment.
  await andFrame(page, () => page.mouse.click(335, 152));
  await andFrame(page, () => page.mouse.click(420, 220));
  await page.keyboard.press("Control+Home");
  for (let i = 0; i < 21; i++) await page.keyboard.press("ArrowDown");
  await andFrame(page, () => page.keyboard.press("F5"));
  await andFrame(page, () => page.keyboard.press("F9"));

  // Local Variables is one of the bottom debug tabs beside Messages.
  await andFrame(page, () => page.mouse.click(440, 730));
  await expect(page).toHaveScreenshot("ide-debug.png");

  await andFrame(page, () => page.keyboard.press("F8"));
  await expect(page).toHaveScreenshot("ide-debug-step.png");

  await andFrame(page, () => page.keyboard.press("Control+F2"));
  await expect(page).toHaveScreenshot("ide-debug-reset.png");
  expect(problems).toEqual([]);
});
