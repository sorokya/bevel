// Browser measurements for docs/measurements.md. Run with `cargo xtask measure --web`, which
// sets BEVEL_MEASURE (playwright.config.ts): the release build, real GPU, one run at a time.
//
// For each run, in a fresh browser context:
// - startup: from navigation start to the first frame bevel presents (`data-bevel-frames`);
// - 2 s later, memory: the WASM linear memory and the JS heap;
// - over the next 5 s, frames presented (0 when idle) and the CPU time of all Chromium
//   processes (browser, renderer, GPU), as a percentage of one core.
import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";

const runs = Number(process.env.BEVEL_MEASURE_RUNS ?? 5);
const SETTLE_MS = 2_000;
const IDLE_MS = 5_000;

interface Sample {
  startup: number;
  wasm: number;
  heap: number;
  frames: number;
  cpu: number;
}

const median = (values: number[]) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
const mib = (bytes: number) => `${(bytes / 1024 / 1024).toFixed(1)} MiB`;

test("hello: startup, memory and idle cost", async ({ browser }, info) => {
  const cdp = await browser.newBrowserCDPSession();
  const cpuTime = async () => {
    const { processInfo } = (await cdp.send("SystemInfo.getProcessInfo")) as {
      processInfo: { type: string; cpuTime: number }[];
    };
    return processInfo.reduce((sum, p) => sum + p.cpuTime, 0);
  };

  const samples: Sample[] = [];
  let backend = "";
  let adapter = "";
  for (let run = 0; run < runs; run++) {
    const context = await browser.newContext();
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
    // Note when the first frame is presented, relative to navigation start.
    await page.addInitScript(() => {
      new MutationObserver((_, observer) => {
        if (document.querySelector("canvas[data-bevel-frames]")) {
          (window as any).bevelFirstFrame = performance.now();
          observer.disconnect();
        }
      }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-bevel-frames"] });
    });
    await page.goto("/");
    await expect.poll(() => page.evaluate(() => (window as any).bevelFirstFrame), { timeout: 30_000 }).toBeGreaterThan(0);
    const startup = await page.evaluate(() => (window as any).bevelFirstFrame as number);

    await page.waitForTimeout(SETTLE_MS);
    const pageCdp = await context.newCDPSession(page);
    await pageCdp.send("Performance.enable");
    const { metrics } = (await pageCdp.send("Performance.getMetrics")) as { metrics: { name: string; value: number }[] };
    const heap = metrics.find((m) => m.name === "JSHeapUsedSize")?.value ?? 0;
    const wasm = await page.evaluate(() => (window as any).bevelWasm.memory.buffer.byteLength as number);
    const frames = () => page.evaluate(() => Number(document.querySelector("canvas")!.getAttribute("data-bevel-frames")));

    const framesBefore = await frames();
    const cpuBefore = await cpuTime();
    await page.waitForTimeout(IDLE_MS);
    const cpu = ((await cpuTime()) - cpuBefore) / (IDLE_MS / 1000) * 100;
    const idleFrames = (await frames()) - framesBefore;

    samples.push({ startup, wasm, heap, frames: idleFrames, cpu });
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

  const row = [
    `| ${backend === "BrowserWebGpu" ? "WebGPU" : backend === "Gl" ? "WebGL2" : backend} | ${adapter} | ${median(samples.map((s) => s.startup)).toFixed(0)} ms`,
    mib(median(samples.map((s) => s.wasm))),
    mib(median(samples.map((s) => s.heap))),
    `${Math.max(...samples.map((s) => s.frames))}`,
    `${Math.max(...samples.map((s) => s.cpu)).toFixed(2)} % |`,
  ].join(" | ");
  const out = path.join(__dirname, "..", "..", "target", "web-measure");
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, `${info.project.name}.md`), row + "\n");
  fs.writeFileSync(path.join(out, `${info.project.name}.json`), JSON.stringify({ adapter, samples }, null, 2));
  console.log(row);
});
