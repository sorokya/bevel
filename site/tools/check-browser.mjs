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
        const status = [...document.querySelectorAll("[data-status]")].find((node) => !node.hidden);
        return (
          canvas &&
          Number(canvas.getAttribute("data-bevel-frames") ?? 0) > 0 &&
          status?.textContent?.startsWith("Running")
        );
      },
      null,
      { timeout: 30_000 },
    );
  } catch {
    const status = await page
      .locator("[data-status]:visible")
      .textContent()
      .catch(() => "?");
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

async function checkImagesOneToOne(page, label) {
  const bad = await page.evaluate(() =>
    [...document.querySelectorAll("main img")]
      .filter((image) => !image.hidden && image.getClientRects().length > 0)
      .map((image) => {
        const rect = image.getBoundingClientRect();
        const width = Number(image.getAttribute("width"));
        const height = Number(image.getAttribute("height"));
        return { src: image.getAttribute("src"), rect: [rect.width, rect.height], expected: [width, height] };
      })
      .filter(
        (item) =>
          Math.abs(item.rect[0] - item.expected[0]) > 0.01 ||
          Math.abs(item.rect[1] - item.expected[1]) > 0.01,
      ),
  );
  check(
    bad.length === 0,
    label,
    `pixel pictures are not at 1:1: ${bad.map((item) => `${item.src} ${item.rect.join("x")} vs ${item.expected.join("x")}`).join(", ")}`,
  );
}

const activeInfo = (page) =>
  page.evaluate(() => {
    const active = document.activeElement;
    return {
      tag: active?.tagName ?? null,
      cls: active?.className ?? "",
      hiddenInput: active?.tagName === "TEXTAREA" && active.getAttribute("aria-hidden") === "true",
    };
  });
const isProgram = (info) => info.tag === "CANVAS" || info.hiddenInput;
const programFocused = async (page) => isProgram(await activeInfo(page));

async function visiblePoint(page) {
  await page.evaluate(() => {
    const stage = document.querySelector("[data-live].ready");
    if (stage) stage.scrollIntoView({ block: "center", inline: "nearest" });
  });
  await page.waitForTimeout(120);
  return page.evaluate(() => {
    const stage = document.querySelector("[data-live].ready");
    const scroller = stage?.closest(".pixel-scroll") || stage;
    const s = stage.getBoundingClientRect();
    const c = scroller.getBoundingClientRect();
    const left = Math.max(s.left, c.left, 0);
    const right = Math.min(s.right, c.right, innerWidth);
    const top = Math.max(s.top, c.top, 0);
    const bottom = Math.min(s.bottom, c.bottom, innerHeight);
    return { x: (left + right) / 2, y: (top + bottom) / 2, width: right - left, height: bottom - top };
  });
}

async function focusRoundTrip(page, label) {
  // Without a click, the page tabs past the program normally.
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.locator(".site-nav a").last().focus();
  await page.keyboard.press("Tab");
  let info = await activeInfo(page);
  check(!isProgram(info), label, `Tab reached the program without a click (${JSON.stringify(info)})`);

  // A click focuses the program; Tab and other keys stay inside it.
  const point = await visiblePoint(page);
  await page.mouse.click(point.x, point.y);
  await page.waitForTimeout(120);
  check(await programFocused(page), label, "clicking the program did not focus it");
  await page.keyboard.press("Tab");
  await page.waitForTimeout(120);
  check(await programFocused(page), label, "Tab left the focused program instead of going to it");

  // Browser-reserved shortcuts are not cancelled by the page or winit.
  const reserved = await page.evaluate(() => {
    const canvas = document.querySelector("[data-live].ready canvas");
    canvas.focus();
    const keys = {
      "Ctrl+W": { key: "w", ctrlKey: true },
      "Ctrl+T": { key: "t", ctrlKey: true },
      F5: { key: "F5" },
    };
    const out = {};
    for (const [name, init] of Object.entries(keys)) {
      const event = new KeyboardEvent("keydown", { ...init, bubbles: true, cancelable: true });
      out[name] = { dispatched: canvas.dispatchEvent(event), prevented: event.defaultPrevented };
    }
    return out;
  });
  check(
    Object.values(reserved).every((item) => item.dispatched && !item.prevented),
    label,
    `a browser shortcut was cancelled: ${JSON.stringify(reserved)}`,
  );

  // Clicking outside returns focus to the page.
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.mouse.click(5, 5);
  await page.waitForTimeout(120);
  check(!(await programFocused(page)), label, "clicking outside did not return focus to the page");
  await page.keyboard.press("Tab");
  info = await activeInfo(page);
  check(!isProgram(info), label, `Tab after clicking outside reached the program (${JSON.stringify(info)})`);

  // Ctrl+M returns focus to the page's keys line.
  const again = await visiblePoint(page);
  await page.mouse.click(again.x, again.y);
  await page.waitForTimeout(120);
  check(await programFocused(page), label, "second click did not focus the program");
  await page.keyboard.press("Control+m");
  await page.waitForTimeout(120);
  check(!(await programFocused(page)), label, "Ctrl+M did not return focus to the page");
  info = await activeInfo(page);
  check(info.cls.includes("program-keys"), label, `Ctrl+M did not focus the keys line (${JSON.stringify(info)})`);
  await page.keyboard.press("Tab");
  info = await activeInfo(page);
  check(!isProgram(info), label, `Tab after Ctrl+M reached the program (${JSON.stringify(info)})`);
}

async function scrollOverProgram(page, label) {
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
  const point = await visiblePoint(page);
  const before = await page.evaluate(() => window.scrollY);
  await page.mouse.move(point.x, point.y);
  await page.mouse.wheel(0, 600);
  await page.waitForTimeout(350);
  const after = await page.evaluate(() => window.scrollY);
  check(after > before + 100, label, `wheel over an unfocused program did not scroll the page (${before} -> ${after})`);

  const focusPoint = await visiblePoint(page);
  await page.mouse.click(focusPoint.x, focusPoint.y);
  await page.waitForTimeout(100);
  check(await programFocused(page), label, "click did not focus the program");
  const beforeFocused = await page.evaluate(() => window.scrollY);
  await page.mouse.move(focusPoint.x, focusPoint.y);
  await page.mouse.wheel(0, 600);
  await page.waitForTimeout(350);
  const afterFocused = await page.evaluate(() => window.scrollY);
  check(
    Math.abs(afterFocused - beforeFocused) < 5,
    label,
    `wheel over a focused program scrolled the page (${beforeFocused} -> ${afterFocused})`,
  );
  await page.evaluate(() => document.getElementById("scroll-test-room")?.remove());
  await page.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
}

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
let page = await context.newPage();
let errors = watch(page, "front");
let requests = [];
page.on("request", (request) => requests.push(request.url()));

// ---- Front page: the real program first, still first, run only on click ----
await goto(page, "/");
await page.waitForTimeout(250);
const beforeRun = requests.filter((url) => url.includes("/program/"));
check(beforeRun.length === 0, "front", `program files loaded before the click: ${beforeRun.join(", ")}`);
check((await page.locator("canvas").count()) === 0, "front", "canvas exists before clicking Run");
const heroStill = await page.locator("[data-live] img").first().getAttribute("srcset");
check(/examples\/ide@2x\.png 2x/.test(heroStill ?? ""), "front", "Bevel Studio still has no 2x srcset");
const heroRun = (await page.locator("[data-run]").first().textContent())?.trim() ?? "";
check(/^Run it here, [0-9.]+ (MB|KB)$/.test(heroRun), "front", `unexpected Bevel Studio run label: ${heroRun}`);
const helloRun = (await page.locator("[data-run]").nth(1).textContent())?.trim() ?? "";
check(/^Run it here, [0-9.]+ (MB|KB)$/.test(helloRun), "front", `unexpected hello run label: ${helloRun}`);
const keysText = (await page.locator("[data-keys]").first().textContent()) ?? "";
check(keysText.includes("Ctrl+M") && keysText.includes("Tab"), "front", `keys line is missing its instructions: ${keysText}`);
check(await page.locator("[data-keys]").first().isVisible(), "front", "keys line is hidden before the program runs");
const heroHeading = (await page.locator("h1").count());
check(heroHeading === 0, "front", "the page has a second top-level bevel heading");
await settleImages(page);
await checkImagesOneToOne(page, "front");
await screenshot(page, "site-front-light-1440.png");

await page.locator("[data-run]").first().click();
await waitForProgram(page, "front studio");
let stageData = await page.evaluate(() => {
  const stage = document.querySelector("[data-live].ready");
  const canvas = stage.querySelector("canvas");
  const image = stage.querySelector("img");
  return {
    dataWidth: Number(stage.dataset.width),
    dataHeight: Number(stage.dataset.height),
    canvasWidth: canvas.getBoundingClientRect().width,
    canvasHeight: canvas.getBoundingClientRect().height,
    stageWidth: stage.getBoundingClientRect().width,
    stageHeight: stage.getBoundingClientRect().height,
    imageWidth: Number(image.getAttribute("width")),
    imageHeight: Number(image.getAttribute("height")),
  };
});
check(
  stageData.stageWidth === stageData.imageWidth && stageData.stageHeight === stageData.imageHeight,
  "front studio",
  `visible frame ${stageData.stageWidth}x${stageData.stageHeight} does not match the window ${stageData.imageWidth}x${stageData.imageHeight}`,
);
check(
  stageData.canvasWidth === stageData.dataWidth && stageData.canvasHeight === stageData.dataHeight,
  "front studio",
  `canvas ${stageData.canvasWidth}x${stageData.canvasHeight} does not match data ${stageData.dataWidth}x${stageData.dataHeight}`,
);
check(
  (await page.locator("[data-keys]").first().isVisible()),
  "front studio",
  "keys line is hidden while the program runs",
);
await screenshot(page, "site-front-studio-running-1440.png");

// Now the hello program beside its source.
await page.locator("[data-run]").nth(1).click();
await waitForProgram(page, "front hello");
await page.locator(".hello-window").scrollIntoViewIfNeeded();
const framesBefore = Number(await page.locator("canvas").getAttribute("data-bevel-frames"));
const box = await page.locator("canvas").boundingBox();
check(Math.round(box.width) === 316 && Math.round(box.height) === 216, "front hello", `hello canvas is ${box.width}x${box.height}`);
await page.mouse.click(box.x + 59, box.y + 82);
await page.waitForFunction(
  (seen) => Number(document.querySelector("canvas")?.getAttribute("data-bevel-frames") ?? 0) > seen,
  framesBefore,
  { timeout: 5000 },
);
const wake = Number(await page.locator("canvas").getAttribute("data-bevel-frames"));
check(wake > framesBefore, "front hello", "clicking Increment did not repaint");
await focusRoundTrip(page, "front hello");
await scrollOverProgram(page, "front hello");
await screenshot(page, "site-front-running-1440.png");

// Dark front, from the theme toggle, with the program running.
await page.evaluate(() => window.scrollTo(0, 0));
await page.locator("[data-theme-toggle]").click();
const siteDark = await page.evaluate(() => ({
  theme: document.documentElement.getAttribute("data-theme"),
  label: document.querySelector("[data-theme-toggle]").textContent,
  stageBg: getComputedStyle(document.querySelector(".stage, .live-window")).backgroundColor,
}));
check(siteDark.theme === "dark", "front dark", `data-theme is ${siteDark.theme}`);
check(siteDark.label === "Light", "front dark", `toggle label is ${siteDark.label}`);
check(siteDark.stageBg !== "rgb(0, 128, 128)", "front dark", `stage background is still teal: ${siteDark.stageBg}`);
await settleImages(page);
await screenshot(page, "site-front-dark-1440.png");
await page.locator("[data-theme-toggle]").click();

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

// ---- Examples index ----
errors = [];
const indexPage = await context.newPage();
const indexErrors = watch(indexPage, "examples");
await goto(indexPage, "/examples/");
await settleImages(indexPage);
const cards = await indexPage.locator(".example").count();
check(cards === exampleNames.length, "examples", `cards ${cards} vs ${exampleNames.length} pages`);
const indexLayout = await indexPage.evaluate(() => {
  const list = document.querySelector(".example-list");
  const columns = getComputedStyle(list).gridTemplateColumns.split(" ").filter(Boolean).length;
  const pictures = [...document.querySelectorAll(".example-picture img")].map((image) => {
    const rect = image.getBoundingClientRect();
    return { width: rect.width, height: rect.height, naturalWidth: image.naturalWidth, naturalHeight: image.naturalHeight };
  });
  return { columns, pictures };
});
check(indexLayout.columns === 2, "examples", `expected two columns, got ${indexLayout.columns}`);
check(
  indexLayout.pictures.every((p) => p.width === 280 && p.height === 180 && p.naturalWidth === 280 && p.naturalHeight === 180),
  "examples",
  `index cut-outs are not equal 280x180 pictures: ${JSON.stringify(indexLayout.pictures.slice(0, 3))}`,
);
await checkImagesOneToOne(indexPage, "examples");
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
  const heading = document.querySelector("#mdbook-content h1");
  const headingLink = heading?.querySelector("a");
  const bodyLink = document.querySelector("#mdbook-content p a");
  return {
    fontSize: getComputedStyle(paragraph).fontSize,
    fontFamily: getComputedStyle(paragraph).fontFamily,
    back: back?.getAttribute("href"),
    bg: getComputedStyle(document.body).backgroundColor,
    headingColor: heading ? getComputedStyle(heading).color : "",
    headingLinkColor: headingLink ? getComputedStyle(headingLink).color : "",
    linkColor: bodyLink ? getComputedStyle(bodyLink).color : "",
  };
});
check(guideLight.fontSize === "16px", "guide", `body text is ${guideLight.fontSize}, expected 16px`);
check(!/Bevel Pixel/i.test(guideLight.fontFamily), "guide", `guide body uses a pixel font: ${guideLight.fontFamily}`);
check(guideLight.back === "../", "guide", `guide back link is ${guideLight.back}`);
check(
  guideLight.headingLinkColor === guideLight.headingColor &&
    guideLight.headingColor !== guideLight.linkColor,
  "guide",
  `guide heading links are not the dark heading blue: ${JSON.stringify(guideLight)}`,
);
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
await guidePage.locator("#site-guide-theme").click();
await guidePage.waitForTimeout(100);
check(
  (await guidePage.evaluate(() => localStorage.getItem("site-theme"))) === "light",
  "guide",
  "the guide did not return to the light theme",
);
check(guideErrors.length === 0, "guide", guideErrors.join("; "));
await guidePage.close();

// ---- Every example page: automatic start, focus, keys, scroll, no errors ----
for (const name of exampleNames) {
  const examplePage = await context.newPage();
  const exampleErrors = watch(examplePage, `example ${name}`);
  try {
    await goto(examplePage, `/examples/${name}/`);
    await waitForProgram(examplePage, `example ${name}`);
    const canvas = examplePage.locator("canvas");
    const data = await examplePage.evaluate(() => {
      const stage = document.querySelector("[data-live]");
      const canvas = stage.querySelector("canvas");
      const image = stage.querySelector("img");
      const rect = stage.getBoundingClientRect();
      return {
        width: Number(stage.dataset.width),
        height: Number(stage.dataset.height),
        canvasWidth: canvas.getBoundingClientRect().width,
        canvasHeight: canvas.getBoundingClientRect().height,
        stageWidth: rect.width,
        stageHeight: rect.height,
        imageWidth: Number(image.getAttribute("width")),
        imageHeight: Number(image.getAttribute("height")),
      };
    });
    check(
      data.stageWidth === data.imageWidth && data.stageHeight === data.imageHeight,
      `example ${name}`,
      `visible frame ${data.stageWidth}x${data.stageHeight} does not match the window ${data.imageWidth}x${data.imageHeight}`,
    );
    check(
      data.canvasWidth === data.width && data.canvasHeight === data.height,
      `example ${name}`,
      `canvas ${data.canvasWidth}x${data.canvasHeight} is not ${data.width}x${data.height}`,
    );
    check(
      data.width === data.imageWidth + 16 && data.height === data.imageHeight + 16,
      `example ${name}`,
      `live desktop ${data.width}x${data.height} is not the window plus 16 px`,
    );
    check(await examplePage.locator("[data-keys]").isVisible(), `example ${name}`, "keys line is hidden");
    const seen = Number(await canvas.getAttribute("data-bevel-frames"));
    const point = await visiblePoint(examplePage);
    await examplePage.mouse.click(point.x, point.y);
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

// ---- A dark example page keeps a neutral desktop around the program ----
const darkExampleContext = await browser.newContext({
  viewport: { width: 1440, height: 900 },
  colorScheme: "dark",
  deviceScaleFactor: 1,
});
const darkExamplePage = await darkExampleContext.newPage();
const darkExampleErrors = watch(darkExamplePage, "dark example");
await goto(darkExamplePage, "/examples/hello/");
await waitForProgram(darkExamplePage, "dark example hello");
const darkStage = await darkExamplePage.evaluate(() => {
  const stage = document.querySelector(".stage");
  const image = stage.querySelector("img");
  const rect = stage.getBoundingClientRect();
  return {
    background: getComputedStyle(stage).backgroundColor,
    imageWidth: Number(image.getAttribute("width")),
    stageWidth: rect.width,
  };
});
check(darkStage.background !== "rgb(0, 128, 128)", "dark example", `stage background is teal: ${darkStage.background}`);
check(darkStage.stageWidth === darkStage.imageWidth, "dark example", "window frame is not 1:1");
await screenshot(darkExamplePage, "site-example-hello-dark-1440.png");
check(darkExampleErrors.length === 0, "dark example", darkExampleErrors.join("; "));
await darkExampleContext.close();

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
await checkImagesOneToOne(noGpuPage, "no GPU");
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
await checkImagesOneToOne(phonePage, "phone");
await checkNoOverflow(phonePage, "phone", 390);
await phonePage.screenshot({ path: path.join(review, "site-example-hello-phone-390.png"), fullPage: true });
await goto(phonePage, "/");
await phonePage.waitForTimeout(200);
check(await phonePage.locator("[data-phone]").first().isVisible(), "phone", "front phone note is hidden");
check(await phonePage.locator("[data-run]").first().isHidden(), "phone", "front Run button is shown on a phone");
check(await phonePage.locator("[data-keys]").first().isHidden(), "phone", "front keys line is shown on a phone");
await settleImages(phonePage);
await checkImagesOneToOne(phonePage, "phone");
await checkNoOverflow(phonePage, "phone", 390);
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
await checkImagesOneToOne(noJsPage, "no JS");
await noJsPage.screenshot({ path: path.join(review, "site-example-hello-nojs-1440.png"), fullPage: true });
await noJsPage.goto(`${base}/`, { waitUntil: "load" });
check((await noJsPage.locator("canvas").count()) === 0, "no JS", "front canvas exists without JavaScript");
const firstImg = await noJsPage.locator("[data-live] img").first().getAttribute("src");
check(firstImg?.includes("examples/ide.png"), "no JS", `front still is ${firstImg}`);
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
    await checkImagesOneToOne(matrixPage, `${name} ${width}`);
    if (name === "examples") {
      const columns = await matrixPage.evaluate(
        () => getComputedStyle(document.querySelector(".example-list")).gridTemplateColumns.split(" ").filter(Boolean).length,
      );
      check(columns === (width <= 760 ? 1 : 2), `${name} ${width}`, `expected ${width <= 760 ? 1 : 2} columns, got ${columns}`);
    }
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
    await image.evaluate((element) => (element.loading = "eager"));
    await examplePage.waitForTimeout(100);
    const dims = await image.evaluate((element) => [element.naturalWidth, element.naturalHeight]);
    check(dims[0] > 0 && dims[1] > 0, `still ${name} ${width}`, "still picture did not load without JavaScript");
    await checkImagesOneToOne(examplePage, `still ${name} ${width}`);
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
  await checkImagesOneToOne(matrixPage, `front dark ${width}`);
  await screenshot(matrixPage, `site-front-dark-${width}.png`);
  await goto(matrixPage, "/guide/");
  await matrixPage.evaluate(() => {
    localStorage.removeItem("site-theme");
    localStorage.removeItem("mdbook-theme");
  });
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
await hidpiPage.locator("[data-run]").first().click();
await waitForProgram(hidpiPage, "2x studio");
const dpr = await hidpiPage.evaluate(() => {
  const stage = document.querySelector("[data-live].ready");
  const canvas = stage.querySelector("canvas");
  const rect = canvas.getBoundingClientRect();
  return {
    backing: [canvas.width, canvas.height],
    css: [rect.width, rect.height],
    data: [Number(stage.dataset.width), Number(stage.dataset.height)],
    dpr: devicePixelRatio,
  };
});
check(
  dpr.dpr === 2 &&
    dpr.backing[0] === dpr.css[0] * 2 &&
    dpr.backing[1] === dpr.css[1] * 2 &&
    dpr.css[0] === dpr.data[0] &&
    dpr.css[1] === dpr.data[1],
  "2x",
  `canvas backing ${JSON.stringify(dpr)}`,
);
await goto(hidpiPage, "/examples/hello/");
await waitForProgram(hidpiPage, "2x hello");
const helloDpr = await hidpiPage.evaluate(() => {
  const stage = document.querySelector("[data-live]");
  const canvas = stage.querySelector("canvas");
  const rect = canvas.getBoundingClientRect();
  return [canvas.width, canvas.height, rect.width, rect.height, Number(stage.dataset.width), Number(stage.dataset.height)];
});
check(
  helloDpr[0] === helloDpr[2] * 2 &&
    helloDpr[1] === helloDpr[3] * 2 &&
    helloDpr[2] === helloDpr[4] &&
    helloDpr[3] === helloDpr[5],
  "2x hello",
  `hello canvas ${JSON.stringify(helloDpr)}`,
);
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
