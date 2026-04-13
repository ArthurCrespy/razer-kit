const LAYOUT_URL = "/src-frontend/assets/layouts/us-ansi-60.json";

const UNIT = 48;
const GAP = 4;
const KEY_RADIUS = 5;
const PADDING = 10;

function contrastColor(r, g, b) {
  const toLinear = (c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  const L = 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
  return L > 0.179 ? "#000000" : "#ffffff";
}

let _layoutCache = null;
async function loadLayout() {
  if (_layoutCache) return _layoutCache;
  const res = await fetch(LAYOUT_URL);
  if (!res.ok) throw new Error(`Failed to load keyboard layout: ${res.status}`);
  _layoutCache = await res.json();
  return _layoutCache;
}

function buildSvg(layout, { onKeyClick, getKeyColor } = {}) {
  let maxRight = 0;
  let maxBottom = 0;
  for (const key of layout.keys) {
    const right = key.col + key.w;
    const bottom = key.row + 1;
    if (right > maxRight) maxRight = right;
    if (bottom > maxBottom) maxBottom = bottom;
  }

  const totalW = maxRight * UNIT + (maxRight - 1) * GAP + PADDING * 2;
  const totalH = maxBottom * UNIT + (maxBottom - 1) * GAP + PADDING * 2;

  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("xmlns", NS);
  svg.setAttribute("viewBox", `0 0 ${totalW} ${totalH}`);
  svg.setAttribute("width", "100%");
  svg.setAttribute("preserveAspectRatio", "xMidYMid meet");
  svg.classList.add("kb-svg");

  const defs = document.createElementNS(NS, "defs");
  svg.appendChild(defs);

  for (const key of layout.keys) {
    const x = PADDING + key.col * (UNIT + GAP);
    const y = PADDING + key.row * (UNIT + GAP);
    const w = key.w * UNIT + (key.w - 1) * GAP;
    const h = UNIT;

    const g = document.createElementNS(NS, "g");
    g.classList.add("kb-key");
    g.dataset.keyId = key.id;
    g.setAttribute("role", "button");
    g.setAttribute("aria-label", key.label);

    const title = document.createElementNS(NS, "title");
    title.textContent = key.label;
    g.appendChild(title);

    const rect = document.createElementNS(NS, "rect");
    rect.setAttribute("x", x);
    rect.setAttribute("y", y);
    rect.setAttribute("width", w);
    rect.setAttribute("height", h);
    rect.setAttribute("rx", KEY_RADIUS);
    rect.setAttribute("ry", KEY_RADIUS);

    const color = getKeyColor ? getKeyColor(key.id) : null;
    if (color) {
      rect.setAttribute("fill", `rgb(${color.r},${color.g},${color.b})`);
      rect.classList.add("kb-key-colored");
    }

    g.appendChild(rect);

    const text = document.createElementNS(NS, "text");
    text.setAttribute("x", x + w / 2);
    text.setAttribute("y", y + h / 2);
    text.setAttribute("dominant-baseline", "central");
    text.setAttribute("text-anchor", "middle");
    text.textContent = key.label;

    if (color) {
      text.style.fill = contrastColor(color.r, color.g, color.b);
    }

    g.appendChild(text);

    g.addEventListener("click", () => {
      if (onKeyClick) onKeyClick(key.id);
    });

    g.addEventListener("mouseenter", () => {
      g.classList.add("kb-key-hover");
    });

    g.addEventListener("mouseleave", () => {
      g.classList.remove("kb-key-hover");
    });

    svg.appendChild(g);
  }

  return svg;
}

export async function renderKeyboardLayout(container, { onKeyClick, getKeyColor } = {}) {
  const layout = await loadLayout();

  container.innerHTML = "";
  container.classList.add("kb-container");

  const svg = buildSvg(layout, { onKeyClick, getKeyColor });
  container.appendChild(svg);

  function update({ getKeyColor: newGetKeyColor } = {}) {
    const fn = newGetKeyColor ?? getKeyColor;
    if (!fn) return;
    const groups = svg.querySelectorAll(".kb-key");
    groups.forEach((g) => {
      const keyId = g.dataset.keyId;
      const color = fn(keyId);
      const rect = g.querySelector("rect");
      const text = g.querySelector("text");
      if (color) {
        rect.setAttribute("fill", `rgb(${color.r},${color.g},${color.b})`);
        rect.classList.add("kb-key-colored");
        if (text) text.style.fill = contrastColor(color.r, color.g, color.b);
      } else {
        rect.removeAttribute("fill");
        rect.classList.remove("kb-key-colored");
        if (text) text.style.fill = "";
      }
    });
  }

  function destroy() {
    container.innerHTML = "";
    container.classList.remove("kb-container");
  }

  return { update, destroy };
}

export function destroyKeyboardLayout(container) {
  container.innerHTML = "";
  container.classList.remove("kb-container");
}
