import { expect, test, type Page } from "@playwright/test";
import * as fs from "node:fs";
import * as zlib from "node:zlib";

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

/** The canvas sizing facts the web platform layer is responsible for. */
async function canvasSizing(page: Page) {
  return page.evaluate(() => {
    const canvas = document.querySelector("canvas")!;
    const rect = canvas.getBoundingClientRect();
    return {
      backing: [canvas.width, canvas.height],
      css: [rect.width, rect.height],
      dpr: window.devicePixelRatio,
      imageRendering: canvas.style.imageRendering,
    };
  });
}

interface DecodedPng {
  width: number;
  height: number;
  channels: number;
  pixels: Buffer;
}

/**
 * A tiny PNG reader for Playwright's 8-bit RGB/RGBA screenshots. Keeping it here avoids a
 * test dependency; the browser screenshots have no interlace and only filter types 0–4.
 */
function decodePng(buffer: Buffer): DecodedPng {
  const signature = buffer.readUInt32BE(0);
  if (signature !== 0x89504e47) throw new Error("not a PNG");
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idat: Buffer[] = [];
  while (offset < buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString("ascii", offset + 4, offset + 8);
    const data = buffer.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      if (data[12] !== 0) throw new Error("interlaced PNG");
    } else if (type === "IDAT") {
      idat.push(data);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  const channels = colorType === 6 ? 4 : colorType === 2 ? 3 : 0;
  if (bitDepth !== 8 || channels === 0) {
    throw new Error(`unsupported PNG (depth ${bitDepth}, colour type ${colorType})`);
  }

  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const pixels = Buffer.alloc(height * stride);
  const paeth = (a: number, b: number, c: number) => {
    const p = a + b - c;
    const pa = Math.abs(p - a);
    const pb = Math.abs(p - b);
    const pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  let read = 0;
  for (let y = 0; y < height; y++) {
    const filter = raw[read++];
    const row = y * stride;
    for (let x = 0; x < stride; x++) {
      const value = raw[read++];
      const left = x >= channels ? pixels[row + x - channels] : 0;
      const up = y > 0 ? pixels[row - stride + x] : 0;
      const upLeft = y > 0 && x >= channels ? pixels[row - stride + x - channels] : 0;
      let decoded: number;
      switch (filter) {
        case 0:
          decoded = value;
          break;
        case 1:
          decoded = (value + left) & 0xff;
          break;
        case 2:
          decoded = (value + up) & 0xff;
          break;
        case 3:
          decoded = (value + Math.floor((left + up) / 2)) & 0xff;
          break;
        case 4:
          decoded = (value + paeth(left, up, upLeft)) & 0xff;
          break;
        default:
          throw new Error(`unknown PNG filter ${filter}`);
      }
      pixels[row + x] = decoded;
    }
  }
  return { width, height, channels, pixels };
}

/**
 * Every device pixel must be one of a 2×2 block of identical colours: the browser may not
 * resample bevel's 2× backing store (that is what bilinear CSS upscaling of a 1× canvas looks
 * like). A ±2 channel allowance covers the GPU interpolating the few gradient quads, the same
 * tolerance the in-process snapshot harness uses.
 */
function assertTwoTimesBlocks(png: DecodedPng) {
  const { width, height, channels, pixels } = png;
  const at = (x: number, y: number) => {
    const i = (y * width + x) * channels;
    return [pixels[i], pixels[i + 1], pixels[i + 2]];
  };
  let differing = 0;
  let first = "";
  for (let y = 0; y + 1 < height; y += 2) {
    for (let x = 0; x + 1 < width; x += 2) {
      const p = at(x, y);
      for (const [dx, dy] of [
        [1, 0],
        [0, 1],
        [1, 1],
      ]) {
        const q = at(x + dx, y + dy);
        if (p.some((channel, i) => Math.abs(channel - q[i]) > 2)) {
          if (differing === 0) first = `(${x},${y}) ${p} vs (${x + dx},${y + dy}) ${q}`;
          differing++;
        }
      }
    }
  }
  expect(differing, `blurred; first at ${first}`).toBe(0);
}

/** How many distinct colours a screenshot has (a bilinear scale invents many new ones). */
function uniqueColours(png: DecodedPng): number {
  const { channels, pixels } = png;
  const seen = new Set<number>();
  for (let i = 0; i < pixels.length; i += channels) {
    seen.add((pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2]);
  }
  return seen.size;
}

// M4 item 13: the gallery at a 2× device scale factor, in Chromium only. Its project
// (`chromium-2x` in playwright.config.ts) sets deviceScaleFactor: 2 and the other projects
// ignore this spec. The screenshot is taken at device resolution, so the committed image is
// 1480×840 rather than the 740×420 CSS pixels: it proves bevel drew 2× pixels instead of a
// downsampled 1× frame.
test("gallery: theme at device scale factor 2", async ({ page }, info) => {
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

  await page.goto("/gallery/");
  await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
  expect(await page.evaluate(() => window.devicePixelRatio)).toBe(2);

  // The canvas backing store is CSS size × devicePixelRatio, not the CSS size: otherwise the
  // browser would upscale a 1× canvas and blur every edge.
  const sizing = await canvasSizing(page);
  expect(sizing.imageRendering).toBe("pixelated");
  expect(sizing.backing).toEqual([
    Math.round(sizing.css[0] * sizing.dpr),
    Math.round(sizing.css[1] * sizing.dpr),
  ]);

  // Alt+L switches to the Windows Classic scheme, so this also covers repainting a theme at
  // 2× after a change rather than only the first frame.
  await andFrame(page, () => page.keyboard.press("Alt+l"));
  await expect(page).toHaveScreenshot("gallery-2x.png", { scale: "device" });

  // The baseline is what CI compares against; check it is crisp so a blurred 1×-canvas
  // regression cannot be accepted again.
  const png = decodePng(fs.readFileSync(info.snapshotPath("gallery-2x.png")));
  expect([png.width, png.height]).toEqual([1480, 840]);
  assertTwoTimesBlocks(png);
  expect(problems).toEqual([]);
});

// Fractional DPR (Windows' 125% and 150%). 125% rounds to ui_scale 1, so the canvas stays
// CSS-sized and `image-rendering: pixelated` lets the browser nearest-upscale it. 150% rounds
// to 2×, so the backing store is CSS×2; the browser's 1.5× display then samples that down to
// the 810×630 device area (documented in the M4 notes). A DPR change on a live page goes
// through the same `ScaleFactorChanged` path (winit's media-query listener); Playwright's CDP
// device-metrics override updates `matchMedia` but does not dispatch its change event, so the
// runtime switch cannot be automated here and the two starting DPRs are used instead.
test("gallery: fractional device scale factor sizes the backing store", async ({
  browser,
  baseURL,
}) => {
  const capture = async (dpr: number) => {
    const context = await browser.newContext({
      viewport: { width: 740, height: 420 },
      deviceScaleFactor: dpr,
    });
    const page = await context.newPage();
    await page.goto(`${baseURL}/gallery/`);
    await expect.poll(() => frames(page), { timeout: 15_000 }).toBeGreaterThan(0);
    const sizing = await canvasSizing(page);
    const png = decodePng(await page.screenshot({ scale: "device" }));
    await context.close();
    return { sizing, png };
  };

  // 125%: 1× backing, nearest-upscaled by the browser. A bilinear scale would invent hundreds
  // of intermediate colours; nearest only reuses the 1× palette.
  const one = await capture(1);
  const quarter = await capture(1.25);
  expect(quarter.sizing.imageRendering).toBe("pixelated");
  expect(quarter.sizing.backing).toEqual([
    Math.round(quarter.sizing.css[0]),
    Math.round(quarter.sizing.css[1]),
  ]);
  expect(uniqueColours(quarter.png)).toBeLessThanOrEqual(uniqueColours(one.png) + 8);

  // 150%: 2× backing, sampled down to the 1.5× device area. It still uses only 2× colours.
  const two = await capture(2);
  const half = await capture(1.5);
  expect(half.sizing.imageRendering).toBe("pixelated");
  expect(half.sizing.backing).toEqual([
    Math.round(half.sizing.css[0] * 2),
    Math.round(half.sizing.css[1] * 2),
  ]);
  expect(uniqueColours(half.png)).toBeLessThanOrEqual(uniqueColours(two.png) + 8);
});
