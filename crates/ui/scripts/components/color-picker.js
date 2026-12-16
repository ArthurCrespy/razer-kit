import { hexToRgb, rgbToHex } from "../utils/lighting.js";

export function hsvToRgb(h, s, v) {
  const c = v * s;
  const hh = (h / 60) % 6;
  const x = c * (1 - Math.abs((hh % 2) - 1));
  let r = 0, g = 0, b = 0;
  if (hh < 1) [r, g, b] = [c, x, 0];
  else if (hh < 2) [r, g, b] = [x, c, 0];
  else if (hh < 3) [r, g, b] = [0, c, x];
  else if (hh < 4) [r, g, b] = [0, x, c];
  else if (hh < 5) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  const m = v - c;
  return [
    Math.round((r + m) * 255),
    Math.round((g + m) * 255),
    Math.round((b + m) * 255),
  ];
}

export function rgbToHsv(r, g, b) {
  const rn = r / 255, gn = g / 255, bn = b / 255;
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === rn) h = 60 * (((gn - bn) / d) % 6);
    else if (max === gn) h = 60 * ((bn - rn) / d + 2);
    else h = 60 * ((rn - gn) / d + 4);
  }
  if (h < 0) h += 360;
  const s = max === 0 ? 0 : d / max;
  return [h, s, max];
}

/** Saturation/value area, hue bar and hex field. `onChange` receives `[r, g, b]`. */
export function createColorPicker({ initial, onChange }) {
  const container = document.createElement("div");
  container.className = "cp";
  let [h, s, v] = rgbToHsv(...initial);

  container.innerHTML = `
    <div class="cp-sv"><div class="cp-cursor"></div></div>
    <input class="cp-hue" type="range" min="0" max="359" aria-label="Hue">
    <label class="rk-field">Hex<input class="rk-input rk-input-mono cp-hex" type="text" maxlength="7" spellcheck="false"></label>
  `;

  const area = container.querySelector(".cp-sv");
  const cursor = container.querySelector(".cp-cursor");
  const hue = container.querySelector(".cp-hue");
  const hex = container.querySelector(".cp-hex");

  const show = () => {
    const color = hsvToRgb(h, s, v);
    hex.value = rgbToHex(color);
    hue.value = Math.round(h);
    cursor.style.left = `${s * 100}%`;
    cursor.style.top = `${(1 - v) * 100}%`;
    cursor.style.background = `rgb(${color.join(" ")})`;
    area.style.setProperty("--cp-hue", `rgb(${hsvToRgb(h, 1, 1).join(" ")})`);
    return color;
  };
  const emit = () => onChange(show());

  const clamp = (n) => Math.max(0, Math.min(1, n));
  const drag = (event) => {
    const rect = area.getBoundingClientRect();
    s = clamp((event.clientX - rect.left) / rect.width);
    v = 1 - clamp((event.clientY - rect.top) / rect.height);
    emit();
  };
  area.addEventListener("pointerdown", (event) => {
    area.setPointerCapture(event.pointerId);
    drag(event);
  });
  area.addEventListener("pointermove", (event) => {
    if (area.hasPointerCapture(event.pointerId)) drag(event);
  });

  hue.addEventListener("input", () => {
    h = Number(hue.value);
    emit();
  });

  hex.addEventListener("change", () => {
    const rgb = hexToRgb(hex.value);
    if (!rgb) {
      show();
      return;
    }
    [h, s, v] = rgbToHsv(...rgb);
    emit();
  });

  show();
  return container;
}
