import { expect, test, type Page } from "@playwright/test";

/** Presented frames so far, from the counter bevel keeps on its canvas. */
async function frames(page: Page): Promise<number> {
  return Number((await page.locator("canvas").getAttribute("data-bevel-frames")) ?? 0);
}

/** Waits until bevel has presented a frame after `seen` frames. */
async function nextFrame(page: Page, seen: number) {
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(seen);
}

test("counter renders and counts clicks", async ({ page, browserName }) => {
  // Firefox has no WebGL without a GPU, and CI runners have none.
  test.skip(!!process.env.CI && browserName === "firefox", "Firefox needs a GPU for WebGL2");

  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") problems.push(`console error: ${message.text()}`);
    if (message.text().includes("AdapterInfo")) {
      const backend = /driver_info: "([^"]*)", backend: (\w+)/.exec(message.text());
      test.info().annotations.push({ type: "adapter", description: backend ? `${backend[2]} (${backend[1]})` : message.text() });
    }
  });

  await page.goto("/");
  await nextFrame(page, 0);
  await expect(page).toHaveScreenshot("hello.png");

  // The form cascades to (8, 8); the Increment button's center is at (59, 82).
  for (let i = 0; i < 3; i++) {
    const seen = await frames(page);
    await page.mouse.click(59, 82);
    await nextFrame(page, seen);
  }
  await expect(page).toHaveScreenshot("counter-3.png");
  expect(problems).toEqual([]);
});
