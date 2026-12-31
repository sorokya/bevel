// Browser review for the built website: Chromium (WebGL2) from the main checkout's
// tests/web/node_modules. Start `cargo xtask site serve --port 8093` first, then:
//
//   node site/tools/check-browser.mjs
//
// SITE_URL changes the server address. Full-page screenshots are written to target/review/.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "../../tests/web/node_modules/playwright-core/index.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const base = (process.env.SITE_URL ?? "http://127.0.0.1:8093/").replace(/\/+$/, "");
const review = path.join(root, "target/review");
fs.mkdirSync(review, { recursive: true });

const exampleNames = fs
  .readdirSync(path.join(root, "target/site/examples"), { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort();

const failures = [];
const note = (label, message) => {
  failures.push(`${label}: ${message}`);
  console.log(`FAIL ${label}: ${message}`);
};
const check = (condition, label, message) => {
  if (!condition) note(label, message);
};

function watch(page, label) {
  const errors = [];
  const checkRequest = (url) => {
    if (!url.startsWith(base) && !url.startsWith("data:") && !url.startsWith("blob:")) {
      errors.push(`outside request ${url}`);
    }
  };
  page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console: ${message.text()}`);
  });
  page.on("request", (request) => checkRequest(request.url()));
  page.on("requestfailed", (request) => {
    if (!request.url().startsWith("data:")) errors.push(`request failed: ${request.url()}`);
  });
  page.on("response", (response) => {
    if (response.status() >= 400) errors.push(`HTTP ${response.status()}: ${response.url()}`);
  });
  return errors;
}

async function goto(page, url) {
  await page.goto(`${base}${url}`, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts?.ready ?? Promise.resolve());
}

async function settleImages(page) {
  await page.evaluate(async () => {
    const images = [...document.images];
    for (const image of images) image.loading = "eager";
    const step = Math.max(400, window.innerHeight * 0.8);
    for (let y = 0; y < document.body.scrollHeight; y += step) {
      window.scrollTo(0, y);
      await new Promise((resolve) => setTimeout(resolve, 40));
    }
    window.scrollTo(0, 0);
    await Promise.all(
      images.map(
        (image) =>
          image.complete ||
          new Promise((resolve) => {
            image.onload = image.onerror = resolve;
          }),
      ),
    );
  });
}

async function waitForProgram(page, label) {
  try {
    await page.waitForFunction(
      () => {
        const canvas = document.querySelector("canvas");
        return (
          canvas &&
          Number(canvas.getAttribute("data-bevel-frames") ?? 0) > 0 &&
          document.querySelector("[data-status]")?.textContent?.startsWith("Running")
        );
      },
      null,
      { timeout: 30_000 },
    );
  } catch {
    const status = await page.locator("[data-status]").textContent().catch(() => "?");
    throw new Error(`${label}: program did not start: ${status}`);
  }
}

async function screenshot(page, name, fullPage = true) {
  await page.screenshot({ path: path.join(review, name), fullPage });
}

async function checkNoOverflow(page, label, width) {
  const widthNow = await page.evaluate(() => document.documentElement.scrollWidth);
  check(widthNow <= width + 1, label, `page overflows horizontally: ${widthNow} > ${width}`);
}

async function focusRoundTrip(page, label) {
  // The last header link is the focusable element just before the program in DOM order.
  await page.locator(".site-nav a").last().focus();
  await page.keyboard.press("Tab");
  const entered = await page.evaluate(() => ({
    tag: document.activeElement?.tagName,
    cls: document.activeElement?.className,
  }));
  check(entered.tag === "CANVAS", label, `Tab did not reach the program canvas (got ${JSON.stringify(entered)})`);
  await page.keyboard.press("Tab");
  const left = await page.evaluate(() => ({
    tag: document.activeElement?.tagName,
    cls: document.activeElement?.className,
    id: document.activeElement?.id,
  }));
  check(left.tag !== "CANVAS", label, `Tab stayed trapped in the canvas (got ${JSON.stringify(left)})`);
  // Shift+Tab from the canvas is also the page's.
  await page.locator("canvas").focus();
  await page.keyboard.press("Shift+Tab");
  const back = await page.evaluate(() => document.activeElement?.tagName);
  check(back !== "CANVAS", label, "Shift+Tab stayed in the canvas");
}

async function scrollOverProgram(page, label) {
  const canvas = page.locator("canvas");
  await page.evaluate(() => {
    window.scrollTo(0, 0);
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (!document.getElementById("scroll-test-room")) {
      const room = document.createElement("div");
      room.id = "scroll-test-room";
      room.style.height = "2400px";
      document.body.append(room);
    }
  });
  await page.waitForTimeout(120);
  const box = await canvas.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 600);
  await page.waitForTimeout(350);
  const scrolled = await page.evaluate(() => window.scrollY);
  check(scrolled > 100, label, `wheel over an unfocused program did not scroll the page (scrollY ${scrolled})`);

  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForTimeout(120);
  const box2 = await canvas.boundingBox();
  await page.mouse.click(box2.x + box2.width / 2, box2.y + box2.height / 2);
  await page.waitForTimeout(100);
  const before = await page.evaluate(() => window.scrollY);
  await page.mouse.move(box2.x + box2.width / 2, box2.y + box2.height / 2);
  await page.mouse.wheel(0, 600);
  await page.waitForTimeout(350);
  const after = await page.evaluate(() => window.scrollY);
  check(Math.abs(after - before) < 5, label, `wheel over a focused program scrolled the page (${before} -> ${after})`);
  await page.evaluate(() => document.getElementById("scroll-test-room")?.remove());
  const active = await page.evaluate(() => document.activeElement?.tagName);
  check(active === "CANVAS", label, `click did not focus the canvas (active ${active})`);
}

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
let page = await context.newPage();
let errors = watch(page, "front");
let requests = [];
page.on("request", (request) => requests.push(request.url()));

// ---- Front page: still first, run only on click ----
await goto(page, "/");
await page.waitForTimeout(250);
const beforeRun = requests.filter((url) => url.includes("/program/"));
check(beforeRun.length === 0, "front", `program files loaded before the click: ${beforeRun.join(", ")}`);
check((await page.locator("canvas").count()) === 0, "front", "canvas exists before clicking Run");
const still = await page.locator("[data-live] img").first().getAttribute("srcset");
check(/examples\/hello@2x\.png 2x/.test(still ?? ""), "front", "hello still has no 2x srcset");
const runLabel = (await page.locator("[data-run]").textContent())?.trim() ?? "";
check(/^Run it here, 1\.\d MB$/.test(runLabel), "front", `unexpected run label: ${runLabel}`);
await settleImages(page);
await screenshot(page, "site-front-light-1440.png");

await page.locator("[data-run]").click();
await waitForProgram(page, "front");
const framesBefore = Number(await page.locator("canvas").getAttribute("data-bevel-frames"));
const box = await page.locator("canvas").boundingBox();
check(Math.round(box.width) === 320 && Math.round(box.height) === 220, "front", `hello natural size is ${box.width}x${box.height}`);
await page.mouse.click(box.x + 59, box.y + 82);
await page.waitForFunction(
  (seen) => Number(document.querySelector("canvas")?.getAttribute("data-bevel-frames") ?? 0) > seen,
  framesBefore,
  { timeout: 5000 },
);
const wake = Number(await page.locator("canvas").getAttribute("data-bevel-frames"));
check(wake > framesBefore, "front", "clicking Increment did not repaint");
await focusRoundTrip(page, "front");
await scrollOverProgram(page, "front");
await screenshot(page, "site-front-running-1440.png");


// Theme showcase buttons.
await page.locator('[data-theme-pick="xp"]').click();
await page.locator('[data-scheme-pick="dark"]').click();
await page.waitForTimeout(250);
const theme = await page.evaluate(() => {
  const image = document.querySelector("#theme-figure img");
  return {
    src: image.getAttribute("src"),
    srcset: image.getAttribute("srcset"),
    caption: document.querySelector("[data-theme-caption]").textContent,
  };
});
check(theme.src.endsWith("media/front/themes/xp-dark.png"), "front", `theme sample src is ${theme.src}`);
check((theme.srcset ?? "").includes("xp-dark@2x.png 2x"), "front", "theme sample has no 2x srcset");
check(theme.caption.includes("Luna Dark"), "front", `theme caption is ${theme.caption}`);
await page.locator("#theme-figure").screenshot({ path: path.join(review, "site-theme-xp-dark.png") });
check(errors.length === 0, "front", errors.join("; "));

// Dark site switch.
await page.emulateMedia({ colorScheme: "light" });
await page.evaluate(() => localStorage.removeItem("site-theme"));
await page.reload({ waitUntil: "networkidle" });
await page.locator("[data-theme-toggle]").click();
const siteDark = await page.evaluate(() => ({
  theme: document.documentElement.getAttribute("data-theme"),
  bg: getComputedStyle(document.body).backgroundColor,
  label: document.querySelector("[data-theme-toggle]").textContent,
}));
check(siteDark.theme === "dark", "front-dark", `data-theme is ${siteDark.theme}`);
check(siteDark.label === "Light", "front-dark", `toggle label is ${siteDark.label}`);
await settleImages(page);
await screenshot(page, "site-front-dark-1440.png");

// ---- Examples index ----
requests = [];
errors = [];
const indexPage = await context.newPage();
const indexErrors = watch(indexPage, "examples");
await goto(indexPage, "/examples/");
await settleImages(indexPage);
const cards = await indexPage.locator(".example").count();
check(cards === exampleNames.length, "examples", `cards ${cards} vs ${exampleNames.length} pages`);
await screenshot(indexPage, "site-examples-light-1440.png");
check(indexErrors.length === 0, "examples", indexErrors.join("; "));
await indexPage.close();

// ---- Guide ----
const guidePage = await context.newPage();
const guideErrors = watch(guidePage, "guide");
await goto(guidePage, "/guide/");
await guidePage.evaluate(() => localStorage.removeItem("site-theme"));
await guidePage.reload({ waitUntil: "networkidle" });
await guidePage.emulateMedia({ colorScheme: "light" });
await guidePage.evaluate(() => localStorage.setItem("site-theme", "light"));
await guidePage.reload({ waitUntil: "networkidle" });
const guideLight = await guidePage.evaluate(() => {
  const paragraph = document.querySelector("#mdbook-content p");
  const back = document.querySelector(".site-guide-back");
  return {
    fontSize: getComputedStyle(paragraph).fontSize,
    fontFamily: getComputedStyle(paragraph).fontFamily,
    back: back?.getAttribute("href"),
    bg: getComputedStyle(document.body).backgroundColor,
  };
});
check(guideLight.fontSize === "16px", "guide", `body text is ${guideLight.fontSize}, expected 16px`);
check(!/Bevel Pixel/i.test(guideLight.fontFamily), "guide", `guide body uses a pixel font: ${guideLight.fontFamily}`);
check(guideLight.back === "../", "guide", `guide back link is ${guideLight.back}`);
await screenshot(guidePage, "site-guide-light-1440.png");
await guidePage.locator("#site-guide-theme").click();
const guideDark = await guidePage.evaluate(() => ({
  navy: document.documentElement.classList.contains("navy"),
  stored: localStorage.getItem("site-theme"),
  bg: getComputedStyle(document.body).backgroundColor,
}));
check(guideDark.navy && guideDark.stored === "dark", "guide", `dark toggle failed: ${JSON.stringify(guideDark)}`);
check(guideDark.bg === "rgb(42, 42, 42)", "guide", `guide dark background is ${guideDark.bg}`);
await screenshot(guidePage, "site-guide-dark-1440.png");
check(guideErrors.length === 0, "guide", guideErrors.join("; "));
await guidePage.close();

// ---- Every example page: automatic start, click, focus, scroll, no errors ----
for (const name of exampleNames) {
  const examplePage = await context.newPage();
  const exampleErrors = watch(examplePage, `example ${name}`);
  try {
    await goto(examplePage, `/examples/${name}/`);
    await waitForProgram(examplePage, `example ${name}`);
    const canvas = examplePage.locator("canvas");
    const rect = await canvas.boundingBox();
    const data = await examplePage.evaluate(() => {
      const stage = document.querySelector("[data-live]");
      return {
        width: Number(stage.dataset.width),
        height: Number(stage.dataset.height),
      };
    });
    check(Math.round(rect.width) === data.width && Math.round(rect.height) === data.height, `example ${name}`, `program size ${rect.width}x${rect.height}, expected ${data.width}x${data.height}`);
    const seen = Number(await canvas.getAttribute("data-bevel-frames"));
    await examplePage.mouse.click(rect.x + rect.width / 2, rect.y + rect.height / 2);
    await examplePage.waitForTimeout(250);
    const after = Number(await canvas.getAttribute("data-bevel-frames"));
    check(after >= seen, `example ${name}`, "frame counter went backwards after a click");
    await focusRoundTrip(examplePage, `example ${name}`);
    await examplePage.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
    await settleImages(examplePage);
    await screenshot(examplePage, `site-example-${name}-live-1440.png`);
    if (name === "hello" || name === "explorer") await scrollOverProgram(examplePage, `example ${name}`);
  } catch (error) {
    note(`example ${name}`, String(error));
  }
  check(exampleErrors.length === 0, `example ${name}`, exampleErrors.join("; "));
  await examplePage.close();
}

// ---- No WebGL2 / WebGPU, and phones ----
const noGpuContext = await browser.newContext({ viewport: { width: 1024, height: 768 }, deviceScaleFactor: 1 });
await noGpuContext.addInitScript(() => {
  const original = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, ...args) {
    if (kind === "webgl2" || kind === "webgl" || kind === "experimental-webgl") return null;
    return original.call(this, kind, ...args);
  };
  Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined });
});
const noGpuPage = await noGpuContext.newPage();
const noGpuErrors = watch(noGpuPage, "no GPU");
await goto(noGpuPage, "/examples/hello/");
await noGpuPage.waitForTimeout(500);
const noGpuText = (await noGpuPage.locator("[data-status]").textContent()) ?? "";
check(noGpuText.includes("needs WebGL2 or WebGPU"), "no GPU", `message is ${noGpuText}`);
check((await noGpuPage.locator("canvas").count()) === 0, "no GPU", "program started without a GPU");
check(await noGpuPage.locator(".stage img").isVisible(), "no GPU", "still picture is not visible");
await noGpuPage.screenshot({ path: path.join(review, "site-example-hello-nogpu.png"), fullPage: true });
check(noGpuErrors.length === 0, "no GPU", noGpuErrors.join("; "));
await noGpuContext.close();

const phoneContext = await browser.newContext({
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 1,
  isMobile: true,
  hasTouch: true,
});
const phonePage = await phoneContext.newPage();
const phoneErrors = watch(phonePage, "phone");
await goto(phonePage, "/examples/hello/");
await phonePage.waitForTimeout(300);
const phoneNote = (await phonePage.locator("[data-phone]").textContent()) ?? "";
check(phoneNote.toLowerCase().includes("needs a mouse"), "phone", `phone note is ${phoneNote}`);
check(await phonePage.locator("[data-phone]").isVisible(), "phone", "phone note is hidden");
check((await phonePage.locator("canvas").count()) === 0, "phone", "program ran on a phone");
check(await phonePage.locator(".stage img").isVisible(), "phone", "still picture is hidden on a phone");
await phonePage.screenshot({ path: path.join(review, "site-example-hello-phone-390.png"), fullPage: true });
await goto(phonePage, "/");
await phonePage.waitForTimeout(200);
check(await phonePage.locator("[data-phone]").first().isVisible(), "phone", "front phone note is hidden");
check(await phonePage.locator("[data-run]").first().isHidden(), "phone", "front Run button is shown on a phone");
await screenshot(phonePage, "site-front-phone-390.png");
check(phoneErrors.length === 0, "phone", phoneErrors.join("; "));
await phoneContext.close();

// ---- JavaScript off: pictures instead of programs ----
const noJsContext = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
const noJsPage = await noJsContext.newPage();
const noJsErrors = watch(noJsPage, "no JS");
await noJsPage.goto(`${base}/examples/hello/`, { waitUntil: "load" });
check((await noJsPage.locator("canvas").count()) === 0, "no JS", "canvas exists without JavaScript");
check(await noJsPage.locator(".stage img").isVisible(), "no JS", "example still picture is hidden without JavaScript");
await noJsPage.screenshot({ path: path.join(review, "site-example-hello-nojs-1440.png"), fullPage: true });
await noJsPage.goto(`${base}/`, { waitUntil: "load" });
check((await noJsPage.locator("canvas").count()) === 0, "no JS", "front canvas exists without JavaScript");
const firstImg = await noJsPage.locator("[data-live] img").first().getAttribute("src");
check(firstImg?.includes("examples/hello.png"), "no JS", `front still is ${firstImg}`);
await noJsPage.screenshot({ path: path.join(review, "site-front-nojs-1440.png"), fullPage: true });
await noJsPage.goto(`${base}/guide/`, { waitUntil: "load" });
const noJsGuideText = (await noJsPage.locator("#mdbook-content main").textContent()) ?? "";
check(noJsGuideText.includes("Getting started"), "no JS", "guide text is missing without JavaScript");
await noJsPage.screenshot({ path: path.join(review, "site-guide-nojs-1440.png"), fullPage: true });
check(noJsErrors.length === 0, "no JS", noJsErrors.join("; "));
await noJsContext.close();

// ---- Widths 390, 1024, 1440, 1920 (still pages), plus dark and 2x ----
let matrixErrors = [];
for (const width of [390, 1024, 1440, 1920]) {
  const matrixContext = await browser.newContext({ viewport: { width, height: 900 }, deviceScaleFactor: 1 });
  const matrixPage = await matrixContext.newPage();
  matrixErrors = watch(matrixPage, `width ${width}`);
  for (const [url, name] of [
    ["/", "front"],
    ["/examples/", "examples"],
    ["/guide/", "guide"],
  ]) {
    await goto(matrixPage, url);
    await matrixPage.evaluate(() => localStorage.removeItem("site-theme"));
    await matrixPage.reload({ waitUntil: "networkidle" });
    await settleImages(matrixPage);
    await checkNoOverflow(matrixPage, `${name} ${width}`, width);
    await screenshot(matrixPage, `site-${name}-light-${width}.png`);
  }
  const stillContext = await browser.newContext({
    viewport: { width, height: 900 },
    deviceScaleFactor: 1,
    javaScriptEnabled: false,
  });
  for (const name of exampleNames) {
    const examplePage = await stillContext.newPage();
    const exampleErrors = watch(examplePage, `still ${name} ${width}`);
    await examplePage.goto(`${base}/examples/${name}/`, { waitUntil: "load" });
    const image = examplePage.locator(".stage img");
    await image.waitFor({ state: "visible" });
    await image.evaluate((element) => element.loading = "eager");
    await examplePage.waitForTimeout(100);
    const dims = await image.evaluate((element) => [element.naturalWidth, element.naturalHeight]);
    check(dims[0] > 0 && dims[1] > 0, `still ${name} ${width}`, "still picture did not load without JavaScript");
    const box = await image.boundingBox();
    check(box !== null && box.x >= 0 && box.x + box.width <= width + 1, `still ${name} ${width}`, `still image overflows: ${JSON.stringify(box)}`);
    await checkNoOverflow(examplePage, `still ${name} ${width}`, width);
    check((await examplePage.locator("canvas").count()) === 0, `still ${name} ${width}`, "canvas exists without JavaScript");
    if (width === 390) await examplePage.screenshot({ path: path.join(review, `site-example-${name}-still-390.png`), fullPage: true });
    check(exampleErrors.length === 0, `still ${name} ${width}`, exampleErrors.join("; "));
    await examplePage.close();
  }
  await stillContext.close();
  // Dark at every width.
  await matrixPage.emulateMedia({ colorScheme: "dark" });
  await goto(matrixPage, "/");
  await matrixPage.evaluate(() => localStorage.removeItem("site-theme"));
  await matrixPage.reload({ waitUntil: "networkidle" });
  await settleImages(matrixPage);
  await checkNoOverflow(matrixPage, `front dark ${width}`, width);
  await screenshot(matrixPage, `site-front-dark-${width}.png`);
  await goto(matrixPage, "/guide/");
  await matrixPage.evaluate(() => { localStorage.removeItem("site-theme"); localStorage.removeItem("mdbook-theme"); });
  await matrixPage.reload({ waitUntil: "networkidle" });
  await screenshot(matrixPage, `site-guide-dark-${width}.png`);
  check(matrixErrors.length === 0, `width ${width}`, matrixErrors.join("; "));
  await matrixContext.close();
}

// ---- Device scale 2 ----
const hidpiContext = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
const hidpiPage = await hidpiContext.newPage();
const hidpiErrors = watch(hidpiPage, "2x");
await goto(hidpiPage, "/");
await hidpiPage.waitForTimeout(250);
const currentSrc = await hidpiPage.locator("[data-live] img").first().getAttribute("srcset");
check(currentSrc?.includes("@2x.png 2x"), "2x", "front still has no 2x srcset");
await screenshot(hidpiPage, "site-front-light-1440-2x.png", false);
await hidpiPage.locator("[data-run]").click();
await waitForProgram(hidpiPage, "2x");
const dpr = await hidpiPage.evaluate(() => {
  const canvas = document.querySelector("canvas");
  const rect = canvas.getBoundingClientRect();
  return { backing: [canvas.width, canvas.height], css: [rect.width, rect.height], dpr: devicePixelRatio };
});
check(dpr.dpr === 2 && dpr.backing[0] === dpr.css[0] * 2 && dpr.backing[1] === dpr.css[1] * 2, "2x", `canvas backing ${JSON.stringify(dpr)}`);
await goto(hidpiPage, "/examples/hello/");
await waitForProgram(hidpiPage, "2x hello");
const helloDpr = await hidpiPage.evaluate(() => {
  const canvas = document.querySelector("canvas");
  return [canvas.width, canvas.height, canvas.getBoundingClientRect().width, canvas.getBoundingClientRect().height];
});
check(helloDpr[0] === 640 && helloDpr[1] === 440 && helloDpr[2] === 320 && helloDpr[3] === 220, "2x hello", `hello canvas ${JSON.stringify(helloDpr)}`);
await screenshot(hidpiPage, "site-example-hello-live-1440-2x.png", false);
await goto(hidpiPage, "/examples/");
await settleImages(hidpiPage);
await screenshot(hidpiPage, "site-examples-light-1440-2x.png", false);
await goto(hidpiPage, "/guide/");
await screenshot(hidpiPage, "site-guide-light-1440-2x.png", false);
check(hidpiErrors.length === 0, "2x", hidpiErrors.join("; "));
await hidpiContext.close();

await context.close();
await browser.close();

console.log(`Checked ${exampleNames.length} examples; ${failures.length} failure(s).`);
if (failures.length > 0) {
  console.log(failures.join("\n"));
  process.exit(1);
}
