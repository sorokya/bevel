import { defineConfig, devices } from "@playwright/test";

const port = 8091;

export default defineConfig({
  testDir: ".",
  // Snapshots differ slightly between browsers and platforms; Playwright keeps one per
  // project and OS (`*-firefox-linux.png`, ...).
  snapshotPathTemplate: "{testDir}/snapshots/{arg}-{projectName}-{platform}{ext}",
  expect: { toHaveScreenshot: { maxDiffPixels: 0, threshold: 0.02 } },
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    viewport: { width: 480, height: 320 },
    deviceScaleFactor: 1,
  },
  projects: [
    { name: "firefox", use: { ...devices["Desktop Firefox"], viewport: { width: 480, height: 320 }, deviceScaleFactor: 1 } },
    { name: "chromium", use: { ...devices["Desktop Chrome"], viewport: { width: 480, height: 320 }, deviceScaleFactor: 1 } },
    {
      // WebGPU instead of WebGL2. Headless Chromium only exposes it with these flags. They pin
      // it to SwiftShader, Chromium's CPU implementation, so it renders the same on machines
      // with and without a GPU (CI runners have none; hardware WebGPU matched it pixel for
      // pixel when checked).
      name: "chromium-webgpu",
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 480, height: 320 },
        deviceScaleFactor: 1,
        launchOptions: {
          args: [
            "--enable-unsafe-webgpu",
            "--enable-features=Vulkan",
            "--use-vulkan=swiftshader",
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
          ],
        },
      },
    },
  ],
  webServer: {
    // Builds the hello example for the browser and serves it.
    command: `cargo xtask web --serve --port ${port}`,
    cwd: "../..",
    url: `http://127.0.0.1:${port}/`,
    timeout: 600_000,
    reuseExistingServer: !process.env.CI,
    stdout: "ignore",
    stderr: "pipe",
  },
});
