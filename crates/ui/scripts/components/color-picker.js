const PRESETS = [
  [68, 214, 44],
  [255, 0, 0],
  [255, 128, 0],
  [255, 255, 0],
  [0, 180, 255],
  [0, 80, 255],
  [180, 0, 255],
  [255, 40, 180],
  [255, 255, 255],
  [255, 100, 100],
];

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

export function rgbToHex(r, g, b) {
  return "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("").toUpperCase();
}

export function hexToRgb(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function createColorPicker({ initial = [68, 214, 44], onChange } = {}) {
  const container = document.createElement("div");
  container.className = "color-picker";

  let [h, s, v] = rgbToHsv(...initial);
  if (s === 0 && v === 0) { h = 120; s = 1; v = 0.8; }

  container.innerHTML = `
    <div class="cp-sv">
      <div class="cp-sv-cursor"></div>
    </div>
    <div class="cp-hue">
      <div class="cp-hue-cursor"></div>
    </div>
    <div class="cp-row">
      <div class="cp-preview"></div>
      <input class="input cp-hex" type="text" maxlength="7" />
    </div>
    <div class="cp-presets"></div>
  `;

  const sv = container.querySelector(".cp-sv");
  const svCursor = container.querySelector(".cp-sv-cursor");
  const hue = container.querySelector(".cp-hue");
  const hueCursor = container.querySelector(".cp-hue-cursor");
  const preview = container.querySelector(".cp-preview");
  const hex = container.querySelector(".cp-hex");
  const presets = container.querySelector(".cp-presets");

  const emit = () => {
    const [r, g, b] = hsvToRgb(h, s, v);
    preview.style.background = `rgb(${r}, ${g}, ${b})`;
    hex.value = rgbToHex(r, g, b);
    svCursor.style.left = `${s * 100}%`;
    svCursor.style.top = `${(1 - v) * 100}%`;
    hueCursor.style.left = `${(h / 360) * 100}%`;
    const [hr, hg, hb] = hsvToRgb(h, 1, 1);
    sv.style.background = `
      linear-gradient(to top, #000, transparent),
      linear-gradient(to right, #fff, rgb(${hr}, ${hg}, ${hb}))
    `;
    if (onChange) onChange(r, g, b);
  };

  const dragSv = (ev) => {
    const rect = sv.getBoundingClientRect();
    const x = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    const y = Math.max(0, Math.min(1, (ev.clientY - rect.top) / rect.height));
    s = x;
    v = 1 - y;
    emit();
  };
  const dragHue = (ev) => {
    const rect = hue.getBoundingClientRect();
    const x = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    h = x * 360;
    emit();
  };

  const bindDrag = (el, handler) => {
    el.addEventListener("pointerdown", (ev) => {
      el.setPointerCapture(ev.pointerId);
      handler(ev);
      const move = (e) => handler(e);
      const up = (e) => {
        el.releasePointerCapture(ev.pointerId);
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", up);
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", up);
    });
  };
  bindDrag(sv, dragSv);
  bindDrag(hue, dragHue);

  hex.addEventListener("change", () => {
    const rgb = hexToRgb(hex.value);
    if (!rgb) { emit(); return; }
    const [nh, ns, nv] = rgbToHsv(...rgb);
    h = nh; s = ns; v = nv;
    emit();
  });

  PRESETS.forEach(([r, g, b]) => {
    const el = document.createElement("button");
    el.className = "cp-preset";
    el.type = "button";
    el.style.background = `rgb(${r}, ${g}, ${b})`;
    el.onclick = () => {
      const [nh, ns, nv] = rgbToHsv(r, g, b);
      h = nh; s = ns || (v === 0 ? 0 : s); v = nv;
      emit();
    };
    presets.appendChild(el);
  });

  emit();

  return {
    element: container,
    getColor() { return hsvToRgb(h, s, v); },
    setColor([r, g, b]) {
      const [nh, ns, nv] = rgbToHsv(r, g, b);
      h = nh; s = ns; v = nv;
      emit();
    },
  };
}
