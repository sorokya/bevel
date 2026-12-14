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

test.use({ viewport: { width: 740, height: 420 } });

test("gallery: keyboard, clipboard and schemes", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/gallery/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(page).toHaveScreenshot("gallery.png");

  // The form is at (8, 8); below its menu bar, the Name box's center is at (396, 115).
  // Clicking it gives the canvas the keyboard focus too.
  await andFrame(page, () => page.mouse.click(396, 115));
  await andFrame(page, () => page.keyboard.type("Ada"));

  // Shift+Tab out and Tab back in selects everything; Ctrl+C copies it to the browser's
  // clipboard.
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await andFrame(page, () => page.keyboard.press("Control+c"));
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe("Ada");

  // Ctrl+V reads it back (asynchronously, through the Clipboard API).
  await page.evaluate(() => navigator.clipboard.writeText(" Lovelace"));
  await page.keyboard.press("End");
  await page.keyboard.press("Control+v");
  // The paste arrives later (the Clipboard API is asynchronous): wait for it to show before
  // the next key, or it would overwrite the status line that key sets.
  await expect(page.locator("canvas")).toHaveScreenshot("gallery-pasted.png", {
    clip: { x: 290, y: 105, width: 210, height: 20 },
  });

  // Alt+B checks Bold and moves the focus off the edit box, so no caret blinks in the
  // screenshot; the Alt press also reveals the underlines.
  await page.keyboard.press("Alt+b");
  await expect(page).toHaveScreenshot("gallery-keyboard.png");

  // Alt+L switches to the Windows Classic scheme; Enter clicks the default button.
  await page.keyboard.press("Alt+l");
  await page.keyboard.press("Enter");
  await expect(page).toHaveScreenshot("gallery-classic.png");
  expect(problems).toEqual([]);
});

/** Presses one key and gives the app time to run the menu loop before the next one. */
async function key(page: Page, name: string) {
  await page.keyboard.press(name);
  await page.waitForTimeout(200);
}

test("gallery: themes", async ({ page }) => {
  const problems: string[] = [];
  const logs: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    const text = message.text();
    if (text.startsWith("gallery:")) logs.push(text);
    // Decoding and recoloring the atlas must be silent, not just non-fatal. Chromium's
    // WebGL driver emits its own performance warnings for screenshot ReadPixels, so only
    // errors and warnings from bevel/the app count.
    if (
      message.type() === "error" ||
      (message.type() === "warning" && text.startsWith("bevel"))
    ) {
      problems.push(`console ${message.type()}: ${text}`);
    }
  });

  await page.goto("/gallery/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);

  // Clicking the status bar focuses the form without reaching any widget; an edit box would
  // otherwise eat Alt+letter after a theme switch (as the Linux/desktop tests also work
  // around). Then Alt alone enters the menu bar, Right reaches View and Down opens it. We do
  // not use Alt+V here: once the theme row is visible its "&Vista" radio shares that
  // accelerator.
  const focus_form = async () => {
    await page.mouse.click(300, 398);
    await page.waitForTimeout(100);
  };
  const open_view = async () => {
    await focus_form();
    await key(page, "Alt");
    await key(page, "ArrowRight");
    await key(page, "ArrowDown");
  };
  const open_theme = async () => {
    await open_view();
    await key(page, "End");
    await key(page, "ArrowRight");
  };

  await open_theme();
  await key(page, "ArrowDown"); // XP
  await key(page, "Enter");
  await expect(page).toHaveScreenshot("gallery-xp.png");

  // With XP active, View's first item is Luna Blue; one Down opens Luna Olive Green.
  await open_view();
  await key(page, "ArrowDown");
  await key(page, "Enter");
  await expect(page).toHaveScreenshot("gallery-xp-olive.png");

  // Vista uses the bevel UI Sans strike and Aero Basic.
  await open_theme();
  await key(page, "ArrowDown");
  await key(page, "ArrowDown");
  await key(page, "Enter");
  await expect(page).toHaveScreenshot("gallery-vista.png");

  // Back to Classic: its item is first in the Theme submenu.
  await open_theme();
  await key(page, "Enter");
  await expect(page).toHaveScreenshot("gallery-theme-classic.png");

  expect(logs).toContain("gallery: Theme: XP, scheme: Luna Blue");
  expect(logs).toContain("gallery: Theme: XP, scheme: Luna Olive Green");
  expect(logs).toContain("gallery: Theme: Vista, scheme: Aero Basic");
  expect(logs).toContain("gallery: Theme: Classic, scheme: Windows Standard");
  expect(problems).toEqual([]);
});

test("gallery: menus", async ({ page }) => {
  await page.goto("/gallery/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);

  // The menu bar's View item, then its drop-down's second item, Windows Classic (frame 4
  // + caption 19 below the form's top at 8).
  await andFrame(page, () => page.mouse.click(8 + 49, 8 + 32));
  await expect(page).toHaveScreenshot("gallery-menu.png");
  await andFrame(page, () => page.mouse.click(8 + 69, 8 + 69));

  // A right click shows the context menu instead of the browser's.
  await andFrame(page, () => page.mouse.click(300, 300, { button: "right" }));
  await expect(page).toHaveScreenshot("gallery-context.png");
  await andFrame(page, () => page.keyboard.press("Escape"));
  await expect(page).toHaveScreenshot("gallery-classic-after-menus.png");
});
