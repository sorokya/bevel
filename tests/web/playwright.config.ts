import { defineConfig, devices } from "@playwright/test";

// `cargo xtask measure --web` sets BEVEL_MEASURE: then only measure.spec.ts runs, against the
// release build on its own port, in Chromium on the real GPU.
const measuring = !!process.env.BEVEL_MEASURE;
// A port chosen by `cargo xtask web-test`/`measure` (which picks a free one so parallel
// worktrees do not serve each other's builds); direct Playwright runs keep the old fixed
// defaults.
const configuredPort = process.env.BEVEL_WEB_PORT;
const port = configuredPort ? Number(configuredPort) : measuring ? 8092 : 8091;
const gpu = ["--enable-features=Vulkan", "--use-angle=vulkan", "--ignore-gpu-blocklist"];
// `measure --web --example gallery,appearance` measures those pages; the server must build
// them. The first example is always served at `/` and the others at `/<name>/`.
const measuredExamples = process.env.BEVEL_MEASURE_EXAMPLES ?? "hello";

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
  testIgnore: measuring ? [] : ["measure.spec.ts", "gallery-2x.spec.ts"],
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
    {
      // HiDPI (M4 item 13): the gallery at a 2× device scale factor, Chromium only. The other
      // projects ignore this spec (see testIgnore above); its own testMatch keeps this project
      // to that one spec. The screenshot is captured at device resolution (`scale: "device"`),
      // so it proves the browser build renders 2× pixels, not a downsampled 1× frame.
      name: "chromium-2x",
      testMatch: /gallery-2x\.spec\.ts/,
      testIgnore: [],
      // The two HiDPI checks are heavy (a 1080×840 software canvas); run them one at a time
      // so they don't starve the animation tests running in the other projects.
      fullyParallel: false,
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 740, height: 420 },
        deviceScaleFactor: 2,
      },
    },
  ],
  webServer: {
    // Builds the examples for the browser and serves them: hello at /, the others at /<name>/.
    command: `cargo xtask web --serve --port ${port}${measuring ? ` --release --example ${measuredExamples}` : " --example hello,gallery,explorer,mapper,appearance,ide,workbench,datadesk,imagedit,helpview,writepad,resedit,spy,notebook,setup,mail,reports"}`,
    cwd: "../..",
    url: `http://127.0.0.1:${port}/`,
    timeout: 600_000,
    // Never attach to a server this run did not start: a stale server on the same port
    // would serve another checkout's build.
    reuseExistingServer: false,
    stdout: "ignore",
    stderr: "pipe",
  },
});
