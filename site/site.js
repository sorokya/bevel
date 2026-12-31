// The page works without this file: pictures stay pictures and the theme sample shows
// its Classic light state. It adds the light/dark site switch, the theme samples and the
// lazy WebAssembly programs, one at a time.
(() => {
  "use strict";

  const root = document.documentElement;

  // ---- Site light/dark ----
  const storedTheme = () => {
    try { return localStorage.getItem("site-theme"); } catch { return null; }
  };
  const currentTheme = () => {
    const explicit = root.getAttribute("data-theme");
    if (explicit === "light" || explicit === "dark") return explicit;
    return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  };
  const updateThemeButtons = () => {
    const dark = currentTheme() === "dark";
    for (const button of document.querySelectorAll("[data-theme-toggle]")) {
      button.textContent = dark ? "Light" : "Dark";
      button.setAttribute("aria-pressed", String(dark));
    }
  };
  const applyTheme = (theme) => {
    if (theme === "light" || theme === "dark") root.setAttribute("data-theme", theme);
    else root.removeAttribute("data-theme");
    updateThemeButtons();
  };
  applyTheme(storedTheme());
  matchMedia("(prefers-color-scheme: dark)").addEventListener?.("change", updateThemeButtons);

  // ---- Theme samples on the front page ----
  const themeCaptions = {
    classic: { light: "Classic, Windows Standard", dark: "Classic, Classic Dark" },
    xp: { light: "XP, Luna Blue", dark: "XP, Luna Dark" },
    vista: { light: "Vista, Aero Basic", dark: "Vista, Aero Dark" },
  };
  let pickedTheme = "classic";
  let pickedScheme = "light";
  const updateThemeSample = () => {
    const figure = document.getElementById("theme-figure");
    if (!figure) return;
    const image = figure.querySelector("img");
    const caption = figure.querySelector("[data-theme-caption]");
    const base = figure.dataset.themeBase;
    const name = `${pickedTheme}${pickedScheme === "dark" ? "-dark" : ""}`;
    if (image) {
      image.src = `${base}${name}.png`;
      image.srcset = `${base}${name}.png 1x, ${base}${name}@2x.png 2x`;
      image.alt = `Bevel Gallery in ${themeCaptions[pickedTheme][pickedScheme]}`;
    }
    if (caption) caption.textContent = themeCaptions[pickedTheme][pickedScheme];
  };

  // ---- Programs ----
  const state = { current: null };
  const isPhone = () =>
    matchMedia("(pointer: coarse)").matches || matchMedia("(max-width: 600px)").matches;
  const hasGpu = () => {
    try {
      const canvas = document.createElement("canvas");
      if (canvas.getContext("webgl2")) return true;
    } catch {}
    return typeof navigator !== "undefined" && !!navigator.gpu;
  };
  const formatBytes = (bytes) => {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  };
  const waitFirstFrame = (slot, timeout) =>
    new Promise((resolve) => {
      const started = performance.now();
      const tick = () => {
        const canvas = slot.querySelector("canvas");
        if (canvas && Number(canvas.getAttribute("data-bevel-frames") || 0) > 0) {
          resolve(true);
          return;
        }
        if (performance.now() - started > timeout) {
          resolve(false);
          return;
        }
        requestAnimationFrame(tick);
      };
      tick();
    });
  const readWasm = async (url, expectedBytes, onProgress) => {
    const response = await fetch(url, { credentials: "same-origin" });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const header = Number(response.headers.get("Content-Length"));
    const total = expectedBytes > 0 ? expectedBytes : (Number.isFinite(header) && header > 0 ? header : 0);
    if (!response.body || !response.body.getReader) {
      const bytes = new Uint8Array(await response.arrayBuffer());
      onProgress(bytes.length, total || bytes.length);
      return bytes;
    }
    const reader = response.body.getReader();
    const chunks = [];
    let received = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      chunks.push(value);
      received += value.length;
      onProgress(received, total || received);
    }
    const bytes = new Uint8Array(received);
    let offset = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, offset);
      offset += chunk.length;
    }
    onProgress(received, total || received);
    return bytes;
  };

  const isProgramElement = (element) =>
    element?.tagName === "CANVAS" ||
    (element?.tagName === "TEXTAREA" && element.getAttribute("aria-hidden") === "true");
  const blurProgram = () => {
    const active = document.activeElement;
    if (isProgramElement(active) && typeof active.blur === "function") active.blur();
    const hidden = document.querySelector('textarea[aria-hidden="true"]');
    if (hidden && document.activeElement === hidden) hidden.blur();
  };
  const stageScope = (stage) => stage?.closest(".run-window, .stage-wrap") || document;

  const startProgram = async (stage) => {
    if (state.current) {
      if (state.current.stage === stage) return;
      state.current.stop();
    }
    const scope = stageScope(stage);
    const status = scope.querySelector("[data-status]");
    const phone = scope.querySelector("[data-phone]");
    const keys = scope.querySelector("[data-keys]");
    const runButton = scope.querySelector("[data-run]");
    const runLabel = runButton?.textContent;
    const image = stage.querySelector("img");
    const slot = stage.querySelector(".live-slot");
    const loader = stage.querySelector(".load-state");
    const label = loader?.querySelector(".load-label");
    const bar = loader?.querySelector(".load-bar > span");

    if (isPhone()) {
      if (phone) phone.hidden = false;
      if (keys) keys.hidden = true;
      if (runButton) runButton.hidden = true;
      if (status) status.hidden = true;
      return;
    }
    if (!hasGpu()) {
      if (status) {
        status.hidden = false;
        status.textContent =
          "This program needs WebGL2 or WebGPU. This browser offers neither, so here is the picture instead.";
      }
      if (runButton) runButton.disabled = true;
      return;
    }

    const width = Number(stage.dataset.width) || 0;
    const height = Number(stage.dataset.height) || 0;
    const title = stage.dataset.title || "bevel program";
    const live = { stage, stopped: false, stop: null };
    stage.classList.remove("ready");
    live.stop = () => {
      if (live.stopped) return;
      live.stopped = true;
      stage.classList.remove("ready");
      slot.hidden = true;
      slot.replaceChildren();
      if (loader) loader.hidden = true;
      if (image) image.hidden = false;
      if (status) {
        status.hidden = true;
        status.textContent = "";
      }
      if (runButton) {
        runButton.hidden = false;
        runButton.disabled = false;
        runButton.textContent = runLabel || "Run it here";
      }
    };
    state.current = live;

    if (status) {
      status.hidden = false;
      status.textContent = "Loading…";
    }
    if (loader) loader.hidden = false;
    if (label) label.textContent = "Loading…";
    if (bar) bar.style.width = "0%";
    if (runButton) {
      runButton.disabled = true;
      runButton.textContent = "Loading…";
    }

    const progress = (received, total) => {
      const pct = total > 0 ? Math.max(0, Math.min(99, Math.round((received / total) * 100))) : 0;
      if (label) label.textContent = `Loading… ${pct}%`;
      if (bar) bar.style.width = `${pct}%`;
      if (status) status.textContent = `Loading… ${pct}% (${formatBytes(received)} of ${formatBytes(total)})`;
      if (runButton) runButton.textContent = `Loading… ${pct}%`;
    };

    try {
      const module = await import(new URL(stage.dataset.jsUrl, document.baseURI).href);
      if (live.stopped) return;
      if (label) label.textContent = "Downloading… 0%";
      const wasmUrl = new URL(stage.dataset.wasmUrl, document.baseURI).href;
      const bytes = await readWasm(wasmUrl, Number(stage.dataset.wasmBytes) || 0, progress);
      if (live.stopped) return;
      if (label) label.textContent = "Starting…";
      if (status) status.textContent = "Starting…";
      const app = document.createElement("div");
      app.className = "bevel-app";
      app.id = "app";
      app.style.width = `${width}px`;
      app.style.height = `${height}px`;
      app.setAttribute("role", "application");
      app.setAttribute("aria-label", `${title} (interactive program)`);
      slot.replaceChildren(app);
      slot.hidden = false;
      await module.default({ module_or_path: bytes.buffer });
      if (live.stopped) return;
      const drew = await waitFirstFrame(slot, 20000);
      if (live.stopped) return;
      if (!drew) throw new Error("the program did not draw a frame");
      stage.classList.add("ready");
      if (image) image.hidden = true;
      if (loader) loader.hidden = true;
      if (status) {
        status.hidden = false;
        status.textContent = "Running. Click inside for the keyboard; click outside or press Ctrl+M to return to the page.";
      }
      if (runButton) {
        runButton.hidden = true;
        runButton.disabled = false;
        runButton.textContent = "Running";
      }
      const canvas = slot.querySelector("canvas");
      if (canvas) {
        canvas.setAttribute(
          "aria-label",
          `${title} program. Click inside to focus; click outside or press Ctrl+M to return to the page.`,
        );
        canvas.setAttribute("tabindex", "-1");
      }
    } catch (error) {
      if (live.stopped) return;
      stage.classList.remove("ready");
      if (loader) loader.hidden = true;
      if (slot) {
        slot.hidden = true;
        slot.replaceChildren();
      }
      if (image) image.hidden = false;
      const message = error && error.message ? error.message : String(error);
      if (status) {
        status.hidden = false;
        status.textContent = `Could not run this program: ${message}. Here is the picture instead.`;
      }
      if (runButton) {
        runButton.disabled = false;
        runButton.hidden = false;
        runButton.textContent = "Try again";
      }
      console.warn("bevel site: could not start the program:", error);
    }
  };

  document.addEventListener("DOMContentLoaded", () => {
    updateThemeButtons();
    for (const button of document.querySelectorAll("[data-theme-toggle]")) {
      button.addEventListener("click", () => {
        const next = currentTheme() === "dark" ? "light" : "dark";
        try { localStorage.setItem("site-theme", next); } catch {}
        applyTheme(next);
      });
    }
    for (const button of document.querySelectorAll("[data-theme-pick]")) {
      button.addEventListener("click", () => {
        pickedTheme = button.dataset.themePick;
        for (const other of document.querySelectorAll("[data-theme-pick]")) {
          other.setAttribute("aria-pressed", String(other === button));
        }
        updateThemeSample();
      });
    }
    for (const button of document.querySelectorAll("[data-scheme-pick]")) {
      button.addEventListener("click", () => {
        pickedScheme = button.dataset.schemePick;
        for (const other of document.querySelectorAll("[data-scheme-pick]")) {
          other.setAttribute("aria-pressed", String(other === button));
        }
        updateThemeSample();
      });
    }
    // While a program has the keyboard every key goes to it, including Tab. Clicking
    // outside or pressing Ctrl+M (which the browser lets a page cancel) returns focus to
    // the page. Browser shortcuts the page cannot own (Ctrl+W, Ctrl+T, F5, Ctrl+R, F11,
    // F12, ...) are stopped before winit's canvas listener without cancelling the browser.
    const browserShortcut = (event) => {
      if (event.key === "F5" || event.key === "F11" || event.key === "F12") return true;
      const modifier = event.ctrlKey || event.metaKey;
      if (!modifier || event.altKey) return false;
      const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
      return (
        ["w", "t", "n", "r", "l"].includes(key) ||
        key === "Tab" ||
        key === "PageUp" ||
        key === "PageDown"
      );
    };
    document.addEventListener(
      "keydown",
      (event) => {
        if (!isProgramElement(document.activeElement)) return;
        if (!browserShortcut(event)) return;
        event.stopPropagation();
      },
      true,
    );
    document.addEventListener(
      "keydown",
      (event) => {
        if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
        if (event.key !== "m" && event.key !== "M") return;
        const active = document.activeElement;
        if (!isProgramElement(active)) return;
        event.preventDefault();
        event.stopPropagation();
        const stage = document.querySelector("[data-live].ready");
        blurProgram();
        const keys = stageScope(stage).querySelector("[data-keys]");
        if (keys) keys.focus({ preventScroll: true });
      },
      true,
    );
    document.addEventListener(
      "pointerdown",
      (event) => {
        const target = event.target;
        const stage = document.querySelector("[data-live].ready");
        const canvas = stage?.querySelector("canvas");
        if (!canvas) return;
        if (target === canvas) {
          canvas.focus({ preventScroll: true });
        } else {
          blurProgram();
        }
      },
      true,
    );
    for (const button of document.querySelectorAll("[data-run]")) {
      button.addEventListener("click", () => {
        const stage = button.closest(".run-window, .stage-wrap")?.querySelector("[data-live]");
        if (stage) startProgram(stage);
      });
    }
    const auto = document.querySelector("[data-live][data-autostart]");
    if (auto) {
      startProgram(auto);
    } else {
      for (const stage of document.querySelectorAll("[data-live]")) {
        if (isPhone()) {
          const scope = stageScope(stage);
          const phone = scope.querySelector("[data-phone]");
          const keys = scope.querySelector("[data-keys]");
          const button = scope.querySelector("[data-run]");
          if (phone) phone.hidden = false;
          if (keys) keys.hidden = true;
          if (button) button.hidden = true;
        }
      }
    }
  });
})();
