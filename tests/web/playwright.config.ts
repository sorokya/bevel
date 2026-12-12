import { defineConfig, devices } from "@playwright/test";

// `cargo xtask measure --web` sets BEVEL_MEASURE: then only measure.spec.ts runs, against the
// release build on its own port, in Chromium on the real GPU.
const measuring = !!process.env.BEVEL_MEASURE;
const port = measuring ? 8092 : 8091;
const gpu = ["--enable-features=Vulkan", "--use-angle=vulkan", "--ignore-gpu-blocklist"];

export default defineConfig({
  testDir: ".",
  // Snapshots differ slightly between browsers and platforms; Playwright keeps one per
  // project and OS (`*-chromium-linux.png`, ...).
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
  testIgnore: measuring ? [] : ["measure.spec.ts"],
  testMatch: measuring ? ["measure.spec.ts"] : undefined,
  // Measurements run one at a time so they don't compete for the CPU.
  workers: measuring ? 1 : undefined,
  timeout: measuring ? 300_000 : undefined,
  projects: measuring ? [
    {
      name: "webgl2",
      use: { ...devices["Desktop Chrome"], viewport: { width: 480, height: 320 }, deviceScaleFactor: 1, launchOptions: { args: gpu } },
    },
    {
      name: "webgpu",
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 480, height: 320 },
        deviceScaleFactor: 1,
        launchOptions: { args: ["--enable-unsafe-webgpu", ...gpu] },
      },
    },
  ] : [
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
    // Builds the examples for the browser and serves them: hello at /, the others at /<name>/.
    command: `cargo xtask web --serve --port ${port}${measuring ? " --release" : " --example hello,gallery,explorer,mapper"}`,
    cwd: "../..",
    url: `http://127.0.0.1:${port}/`,
    timeout: 600_000,
    reuseExistingServer: !process.env.CI,
    stdout: "ignore",
    stderr: "pipe",
  },
});
