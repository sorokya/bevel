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

// The editor form is 720×600 at (8, 8), as its harness snapshots are.
test.use({ viewport: { width: 740, height: 620 } });

/** The Theme radio buttons, in desktop pixels. Their y moves with the theme's frame and
 * caption heights (Classic 19+4, XP 30+5, Vista 28+8), so each step gets its own point. */
const XP_IN_CLASSIC = { x: 505, y: 93 };
const VISTA_IN_XP = { x: 565, y: 105 };
const CLASSIC_IN_VISTA = { x: 415, y: 106 };

test("appearance: switches themes and shows the RON", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    // The atlas is decoded and recolored on the first theme switch: no error and no
    // bevel warning (a missing role, font or atlas asset would log one) may come out of it.
    // Chromium's WebGL driver emits unrelated performance warnings for screenshot
    // ReadPixels, so only bevel's own warnings count.
    if (
      message.type() === "error" ||
      (message.type() === "warning" && message.text().startsWith("bevel"))
    ) {
      problems.push(`console ${message.type()}: ${message.text()}`);
    }
  });

  await page.goto("/appearance/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("appearance.png");

  // XP recolors its atlas and swaps in the bevel XP Sans / Caption Sans strikes.
  await andFrame(page, () => page.mouse.click(XP_IN_CLASSIC.x, XP_IN_CLASSIC.y));
  await expect(page).toHaveScreenshot("appearance-xp.png");

  // Vista uses the bevel UI Sans face and its own scheme.
  await andFrame(page, () => page.mouse.click(VISTA_IN_XP.x, VISTA_IN_XP.y));
  await expect(page).toHaveScreenshot("appearance-vista.png");

  // Back to Classic: the status line reports it and the frame returns to the default look.
  await andFrame(page, () => page.mouse.click(CLASSIC_IN_VISTA.x, CLASSIC_IN_VISTA.y));
  await expect(page).toHaveScreenshot("appearance-classic.png");
  expect(problems).toEqual([]);
});
