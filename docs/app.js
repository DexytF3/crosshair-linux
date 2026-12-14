(function () {
  "use strict";

  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const root = document.getElementById("ribbon");

  if (root && window.RibbonGlow) {
    try {
      new window.RibbonGlow(root, {
        background: "#0B0A10",
        color1: "#FF8A3D",
        color2: "#FF3D7F",
        speed: reduceMotion ? 0 : 50,
        size: 100,
        angle: -180,
        hover: 100,
        reach: 240,
      });
    } catch (error) {
      root.classList.add("ribbon-off");
      console.error(error);
    }
  }

  const marker = document.getElementById("range-marker");
  const readout = document.getElementById("preview-readout");
  const size = document.getElementById("size");

  if (marker && size) {
    const updateSize = () => {
      const value = Number(size.value);
      marker.style.setProperty("--crosshair-size", value + "px");
      if (readout) readout.textContent = "size " + value + " px";
    };
    size.addEventListener("input", updateSize);
    updateSize();
  }

  const swatches = Array.from(document.querySelectorAll(".swatch"));
  for (const swatch of swatches) {
    swatch.addEventListener("click", () => {
      for (const other of swatches) other.setAttribute("aria-pressed", String(other === swatch));
      if (marker) marker.style.setProperty("--crosshair-hue", swatch.dataset.hue);
    });
  }

  const pickers = Array.from(document.querySelectorAll(".picker-btn"));
  for (const picker of pickers) {
    picker.addEventListener("click", () => {
      for (const other of pickers) other.setAttribute("aria-pressed", String(other === picker));
      if (!marker) return;
      marker.style.setProperty("--crosshair-mask", 'url("' + picker.dataset.mask + '")');
      marker.setAttribute("aria-label", (picker.dataset.name || "Crosshair") + " preview");
    });
  }

  const copyButton = document.getElementById("copy-command");
  const copyStatus = document.getElementById("copy-status");

  if (copyButton) {
    copyButton.addEventListener("click", async () => {
      const text = copyButton.dataset.copy || "";
      let copied = false;
      try {
        await navigator.clipboard.writeText(text);
        copied = true;
      } catch (error) {
        const field = document.createElement("textarea");
        field.value = text;
        field.setAttribute("readonly", "");
        field.style.position = "fixed";
        field.style.opacity = "0";
        document.body.appendChild(field);
        field.select();
        copied = document.execCommand("copy");
        field.remove();
      }
      copyButton.textContent = copied ? "Copied" : "Select the command";
      if (copyStatus) copyStatus.textContent = copied ? "Commands copied to the clipboard." : "Copy failed. Select the command above.";
      window.setTimeout(() => {
        copyButton.textContent = "Copy";
      }, 1800);
    });
  }

  const reveals = Array.from(document.querySelectorAll(".reveal"));
  if (reduceMotion || !("IntersectionObserver" in window)) {
    for (const el of reveals) el.classList.add("is-in");
  } else {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          entry.target.classList.add("is-in");
          observer.unobserve(entry.target);
        }
      },
      { threshold: 0.08, rootMargin: "0px 0px -8% 0px" }
    );
    for (const el of reveals) observer.observe(el);
  }
})();
