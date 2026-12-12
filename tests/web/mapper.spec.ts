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

test.use({ viewport: { width: 660, height: 500 } });

// The form opens at (8, 8), as in the harness (examples/mapper/tests/snapshots).
/** The palette's rows are 26 px tall from y 74; Rock is the fifth. */
const ROCK = { x: 60, y: 74 + 26 * 4 + 10 };
/** The map view's top-left corner; tiles are 32 px at 200 %. */
const VIEW = { x: 148, y: 51 };
const tile = (x: number, y: number) => ({ x: VIEW.x + 32 * x + 16, y: VIEW.y + 32 * y + 16 });
/** Everything but the status bar, whose hints come and go on a timer. */
const ABOVE_STATUS = { x: 0, y: 0, width: 660, height: 466 };

test("mapper: viewport, canvas, tasks, timers and animation", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
  });

  await page.goto("/mapper/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  // The map is the app's own wgpu pipeline, rendered into the viewport's texture.
  await expect(page).toHaveScreenshot("mapper.png");

  // Pick Rock on the palette canvas and paint a stroke on the map.
  await andFrame(page, () => page.mouse.click(ROCK.x, ROCK.y));
  const from = tile(10, 10);
  const to = tile(13, 10);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
  await expect(page).toHaveScreenshot("mapper-painted.png", { clip: ABOVE_STATUS });

  // Ctrl+N clears the map; Ctrl+O loads the sample again through `ui.spawn`.
  await andFrame(page, () => page.keyboard.press("Control+n"));
  await page.keyboard.press("Control+o");
  await expect(page).toHaveScreenshot("mapper-reloaded.png", { clip: ABOVE_STATUS });

  // Ctrl+G generates a map behind a progress dialog; in the browser a timer drives it.
  await page.keyboard.press("Control+g");
  await expect(page).toHaveScreenshot("mapper-generated.png", {
    clip: ABOVE_STATUS,
    timeout: 15_000,
  });

  // A sideways scroll (a touchpad's, or Shift and the wheel) moves the map to the right.
  // Take this before starting the water animation: the shader's time uniform changes the
  // water dashes every frame, and the test must not depend on when the animation happened to
  // be stopped (a pre-existing timing flake).
  await page.mouse.move(400, 250);
  await andFrame(page, () => page.mouse.wheel(100, 0));
  await expect(page).toHaveScreenshot("mapper-scrolled-right.png", { clip: ABOVE_STATUS });

  // View > Animate Water: frames keep coming while it runs, and stop with it. A frame already
  // in flight may arrive late under load, so wait for a quiet half-second window rather than a
  // fixed delay.
  await page.keyboard.press("Alt+v");
  await page.keyboard.press("a");
  const start = await frames(page);
  await expect.poll(() => frames(page), { timeout: 5_000 }).toBeGreaterThan(start + 10);
  await page.keyboard.press("Alt+v");
  await page.keyboard.press("a");
  await expect
    .poll(
      async () => {
        const before = await frames(page);
        await page.waitForTimeout(500);
        return (await frames(page)) - before;
      },
      { timeout: 10_000 },
    )
    .toBe(0);

  expect(problems).toEqual([]);
});
