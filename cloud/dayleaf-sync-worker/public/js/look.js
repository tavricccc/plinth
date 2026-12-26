// Light or dark and the accent color, before anything is drawn. The colors match crates/dayleaf-theme.
(() => {
  const HUES = {
    leaf: ["葉綠", "#4F8A63"], blue: ["藍色", "#2B7FFE"], cyan: ["湖藍色", "#0091B8"], teal: ["青綠色", "#009589"],
    yellow: ["黃色", "#F0B001"], orange: ["橘色", "#FF6801"], pink: ["桃紅色", "#F63299"], magenta: ["紫紅色", "#8A0094"],
    purple: ["紫色", "#7007E7"], gray: ["灰色", "#52525C"],
  };
  const root = document.documentElement;
  const system = matchMedia("(prefers-color-scheme: dark)");
  function apply() {
    const mode = localStorage.getItem("dayleaf.mode") ?? "auto";
    const dark = mode === "dark" || (mode === "auto" && system.matches);
    const hue = HUES[localStorage.getItem("dayleaf.hue")] ?? HUES.leaf;
    root.dataset.theme = dark ? "dark" : "light";
    root.style.setProperty("--hue", hue[1]);
    document.querySelector('meta[name="theme-color"]')?.remove();
    const color = document.createElement("meta");
    Object.assign(color, { name: "theme-color", content: dark ? "#171B18" : "#E9EEE8" });
    document.head.append(color);
  }
  system.addEventListener("change", apply);
  window.look = { HUES, apply };
  apply();
})();
