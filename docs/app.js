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

  const navMenu = document.querySelector(".nav-menu");
  if (navMenu) {
    const summary = navMenu.querySelector("summary");
    navMenu.addEventListener("click", (event) => {
      if (event.target.closest("a")) navMenu.open = false;
    });
    document.addEventListener("pointerdown", (event) => {
      if (navMenu.open && !navMenu.contains(event.target)) navMenu.open = false;
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && navMenu.open) {
        navMenu.open = false;
        if (summary) summary.focus();
      }
    });
  }

  const copyButton = document.getElementById("copy-command");
  const copyStatus = document.getElementById("copy-status");

  if (copyButton) {
    let copyTimer = 0;
    let statusTimer = 0;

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

      window.clearTimeout(copyTimer);
      window.clearTimeout(statusTimer);
      copyButton.textContent = copied ? "Copied" : "Select the command";

      if (copyStatus) {
        // Clear first so an unchanged message is announced again.
        copyStatus.textContent = "";
        const message = copied
          ? "Commands copied to the clipboard."
          : "Copy failed. Select the command above.";
        statusTimer = window.setTimeout(() => {
          copyStatus.textContent = message;
        }, 60);
      }

      copyTimer = window.setTimeout(() => {
        copyButton.textContent = "Copy";
        if (copyStatus) copyStatus.textContent = "";
      }, copied ? 1800 : 6000);
    });
  }

})();
