// Browser measurements for docs/measurements.md. Run with `cargo xtask measure --web`, which
// sets BEVEL_MEASURE (playwright.config.ts): the release build, real GPU, one run at a time.
// `--example gallery,appearance` measures those pages too (BEVEL_MEASURE_EXAMPLES).
//
// For each run, in a fresh browser context:
// - startup: from navigation start to the first frame bevel presents (`data-bevel-frames`);
// - 2 s later, memory: the WASM linear memory and the JS heap;
// - over the next 5 s, frames presented (0 when idle) and the CPU time of all Chromium
//   processes (browser, renderer, GPU), as a percentage of one core.
// For the gallery, it then times the first theme switch (Classic → XP: atlas decode, recolor
// and upload) and a scheme switch (Luna Blue → Luna Olive Green: recolor and upload), each
// from the key press that applies it to the next presented frame.
import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";

const runs = Number(process.env.BEVEL_MEASURE_RUNS ?? 5);
const examples = (process.env.BEVEL_MEASURE_EXAMPLES ?? "hello").split(",");
const SETTLE_MS = 2_000;
const IDLE_MS = 5_000;

/** The viewport that shows each example's whole window. The server serves the first
 * measured example at `/` and the rest at `/<name>/`. */
const viewports: Record<string, { width: number; height: number }> = {
  hello: { width: 480, height: 320 },
  gallery: { width: 540, height: 420 },
  explorer: { width: 660, height: 480 },
  mapper: { width: 660, height: 500 },
  appearance: { width: 740, height: 620 },
  ide: { width: 1060, height: 780 },
};

interface Sample {
  startup: number;
  wasm: number;
  heap: number;
  frames: number;
  cpu: number;
}

interface ThemeSample {
  first: number;
  scheme: number;
}

const median = (values: number[]) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
const mib = (bytes: number) => `${(bytes / 1024 / 1024).toFixed(1)} MiB`;

/** Presented frames so far, from the counter bevel keeps on its canvas. */
const frames = (page: import("@playwright/test").Page) =>
  page.evaluate(() => Number(document.querySelector("canvas")?.getAttribute("data-bevel-frames") ?? 0));

/** Presses one key and gives the app time to run the menu loop before the next one. */
async function key(page: import("@playwright/test").Page, name: string) {
  await page.keyboard.press(name);
  await page.waitForTimeout(150);
}

/** Opens View → Theme and leaves the submenu ready for a Down/Enter choice. */
async function openTheme(page: import("@playwright/test").Page) {
  // Clicking the status bar focuses the form without reaching a widget, as gallery.spec.ts
  // explains. Then Alt alone enters the menu bar, Right reaches View and Down opens it.
  await page.mouse.click(300, 398);
  await page.waitForTimeout(100);
  await key(page, "Alt");
  await key(page, "ArrowRight");
  await key(page, "ArrowDown");
  await key(page, "End");
  await key(page, "ArrowRight");
}

/** Times the next presented frame after pressing Enter (which picks the highlighted item). */
async function timeEnter(page: import("@playwright/test").Page): Promise<number> {
  const seen = await frames(page);
  const start = await page.evaluate(() => performance.now());
  await page.keyboard.press("Enter");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(seen);
  const times = await page.evaluate(() => (window as any).bevelFrameTimes as number[]);
  const after = times.filter((time) => time > start);
  return after.length ? after[0] - start : Number.NaN;
}

/** The first theme switch and a scheme switch, measured after the idle sample. */
async function themeSwitches(page: import("@playwright/test").Page): Promise<ThemeSample> {
  // View → Theme → XP (the submenu's second item after Classic).
  await openTheme(page);
  await key(page, "ArrowDown");
  const first = await timeEnter(page);
  await page.waitForTimeout(500);
  // With XP active, View's first item is Luna Blue; one Down opens Luna Olive Green.
  await page.mouse.click(300, 398);
  await page.waitForTimeout(100);
  await key(page, "Alt");
  await key(page, "ArrowRight");
  await key(page, "ArrowDown");
  await key(page, "ArrowDown");
  const scheme = await timeEnter(page);
  return { first, scheme };
}

test("startup, memory, idle cost and theme switches", async ({ browser }, info) => {
  const cdp = await browser.newBrowserCDPSession();
  const cpuTime = async () => {
    const { processInfo } = (await cdp.send("SystemInfo.getProcessInfo")) as {
      processInfo: { type: string; cpuTime: number }[];
    };
    return processInfo.reduce((sum, p) => sum + p.cpuTime, 0);
  };

  const rows: string[] = [];
  const themeRows: string[] = [];
  let backend = "";
  let adapter = "";

  for (const [index, example] of examples.entries()) {
    const viewport = viewports[example];
    if (!viewport) throw new Error(`no measured viewport for ${example}`);
    // `cargo xtask web --example a,b` serves a at `/` and b at `/b/`.
    const pagePath = index === 0 ? "/" : `/${example}/`;
    const samples: Sample[] = [];
    const switches: ThemeSample[] = [];

    for (let run = 0; run < runs; run++) {
      const context = await browser.newContext({ viewport });
      const page = await context.newPage();
      if (info.project.name === "webgl2") {
        // Chromium offers WebGPU by default now, and wgpu prefers it: hide it.
        await page.addInitScript(() => {
          delete (Navigator.prototype as any).gpu;
        });
      }
      page.on("console", (message) => {
        const found = /AdapterInfo \{.*backend: (\w+)/.exec(message.text());
        if (found) backend = found[1];
      });
      // Note when the first frame is presented, relative to navigation start, and keep every
      // frame's time so a theme switch can be timed in page time.
      await page.addInitScript(() => {
        (window as any).bevelFrameTimes = [];
        new MutationObserver(() => {
          const canvas = document.querySelector("canvas[data-bevel-frames]");
          if (!canvas) return;
          (window as any).bevelFrameTimes.push(performance.now());
          if (!(window as any).bevelFirstFrame) {
            (window as any).bevelFirstFrame = performance.now();
          }
        }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-bevel-frames"] });
      });
      await page.goto(pagePath);
      await expect.poll(() => page.evaluate(() => (window as any).bevelFirstFrame), { timeout: 30_000 }).toBeGreaterThan(0);
      const startup = await page.evaluate(() => (window as any).bevelFirstFrame as number);

      await page.waitForTimeout(SETTLE_MS);
      const pageCdp = await context.newCDPSession(page);
      await pageCdp.send("Performance.enable");
      const { metrics } = (await pageCdp.send("Performance.getMetrics")) as { metrics: { name: string; value: number }[] };
      const heap = metrics.find((m) => m.name === "JSHeapUsedSize")?.value ?? 0;
      const wasm = await page.evaluate(() => (window as any).bevelWasm.memory.buffer.byteLength as number);

      const framesBefore = await frames(page);
      const cpuBefore = await cpuTime();
      await page.waitForTimeout(IDLE_MS);
      const cpu = ((await cpuTime()) - cpuBefore) / (IDLE_MS / 1000) * 100;
      const idleFrames = (await frames(page)) - framesBefore;

      samples.push({ startup, wasm, heap, frames: idleFrames, cpu });
      if (example === "gallery") switches.push(await themeSwitches(page));
      if (!adapter) {
        // wgpu can't see the GPU's name in a browser; ask the browser.
        adapter = await page.evaluate(async () => {
          if (navigator.gpu) {
            const info = (await navigator.gpu.requestAdapter())?.info;
            return [info?.vendor, info?.architecture, info?.description].filter(Boolean).join(" ") || "unknown";
          }
          const gl = document.createElement("canvas").getContext("webgl2");
          const debug = gl?.getExtension("WEBGL_debug_renderer_info");
          return (debug && gl?.getParameter(debug.UNMASKED_RENDERER_WEBGL)) || "unknown";
        });
      }
      await context.close();
    }

    const name = backend === "BrowserWebGpu" ? "WebGPU" : backend === "Gl" ? "WebGL2" : backend;
    rows.push(
      [
        `| ${example} | ${name} | ${adapter} | ${median(samples.map((s) => s.startup)).toFixed(0)} ms`,
        mib(median(samples.map((s) => s.wasm))),
        mib(median(samples.map((s) => s.heap))),
        `${Math.max(...samples.map((s) => s.frames))}`,
        `${Math.max(...samples.map((s) => s.cpu)).toFixed(2)} % |`,
      ].join(" | "),
    );
    if (switches.length > 0) {
      themeRows.push(
        `| ${example} | ${name} | ${median(switches.map((s) => s.first)).toFixed(1)} ms | ${median(switches.map((s) => s.scheme)).toFixed(1)} ms |`,
      );
    }
  }

  const out = process.env.BEVEL_MEASURE_OUT
    ?? path.join(__dirname, "..", "..", "target", "web-measure");
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, `${info.project.name}.md`), rows.join("\n") + "\n");
  if (themeRows.length > 0) {
    fs.writeFileSync(path.join(out, `theme-${info.project.name}.md`), themeRows.join("\n") + "\n");
  }
  fs.writeFileSync(
    path.join(out, `${info.project.name}.json`),
    JSON.stringify({ adapter, examples, rows, themeRows }, null, 2),
  );
  console.log(rows.concat(themeRows).join("\n"));
});
