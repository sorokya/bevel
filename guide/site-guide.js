// The guide's light/dark switch, sharing the site's "site-theme" preference. mdBook's own
// theme classes are light and navy; the theme button in the header calls this.
(() => {
  "use strict";
  const root = document.documentElement;
  const stored = () => {
    try { return localStorage.getItem("site-theme"); } catch { return null; }
  };
  const initial = () => {
    const value = stored();
    if (value === "light" || value === "dark") return value;
    return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  };
  const apply = (theme, save) => {
    for (const name of ["light", "rust", "coal", "navy", "ayu"]) root.classList.remove(name);
    root.classList.add(theme === "dark" ? "navy" : "light");
    try {
      localStorage.setItem("mdbook-theme", theme === "dark" ? "navy" : "light");
      if (save) localStorage.setItem("site-theme", theme);
    } catch {}
    update();
  };
  const update = () => {
    const button = document.getElementById("site-guide-theme");
    if (!button) return;
    const dark = root.classList.contains("navy");
    button.textContent = dark ? "Light" : "Dark";
    button.setAttribute("aria-pressed", String(dark));
  };
  apply(initial(), false);
  document.addEventListener("DOMContentLoaded", () => {
    update();
    const button = document.getElementById("site-guide-theme");
    if (button) {
      button.addEventListener("click", () => {
        const dark = root.classList.contains("navy");
        apply(dark ? "light" : "dark", true);
      });
    }
  });
})();
