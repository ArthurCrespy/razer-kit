import { api, reportError, toast } from "../api.js";
import { state } from "../state.js";
import { createColorPicker } from "./color-picker.js";

const EFFECTS = [
  { id: "static", label: "Static", icon: "●", needs: ["color"] },
  { id: "breathing", label: "Breathing", icon: "◐", needs: ["color", "colorMode"] },
  { id: "wave", label: "Wave", icon: "≋", needs: ["direction", "speed"] },
  { id: "spectrum", label: "Spectrum", icon: "⚇", needs: [] },
  { id: "reactive", label: "Reactive", icon: "✦", needs: ["color", "speed"] },
  { id: "starlight", label: "Starlight", icon: "✧", needs: ["color", "colorMode", "speed"] },
  { id: "none", label: "Off", icon: "○", needs: [] },
];

const draft = {
  effect: "static",
  color1: [68, 214, 44],
  color2: [0, 80, 255],
  colorMode: 1,
  speed: 2,
  direction: 1,
};

export function renderLightingPanel(container, actions) {
  container.innerHTML = "";
  if (actions) actions.innerHTML = "";
  const device = state.get("activeDevice");

  if (!device) {
    container.innerHTML = `
      <div class="empty-state">
        <h3>No device selected</h3>
        <p>Pick a device from the Devices panel to configure its lighting.</p>
      </div>
    `;
    return;
  }

  const layout = document.createElement("div");
  layout.className = "col";

  const header = document.createElement("div");
  header.className = "row";
  header.style.justifyContent = "space-between";
  header.innerHTML = `
    <div class="col" style="gap: 2px;">
      <div class="card-title">${escape(device.name)}</div>
      <div class="card-subtitle">PID 0x${device.product_id.toString(16).padStart(4, "0")}</div>
    </div>
  `;
  layout.appendChild(header);

  const effectsSection = document.createElement("div");
  effectsSection.className = "section";
  effectsSection.innerHTML = `<div class="section-title">Effect</div>`;
  const grid = document.createElement("div");
  grid.className = "grid grid-effects";
  EFFECTS.forEach((e) => {
    const card = document.createElement("div");
    card.className = "card card-hover effect-card" + (draft.effect === e.id ? " selected" : "");
    card.innerHTML = `
      <div class="effect-icon">${e.icon}</div>
      <div class="effect-name">${e.label}</div>
    `;
    card.onclick = () => {
      draft.effect = e.id;
      renderLightingPanel(container, actions);
      maybeApply(device);
    };
    grid.appendChild(card);
  });
  effectsSection.appendChild(grid);
  layout.appendChild(effectsSection);

  const needs = EFFECTS.find((e) => e.id === draft.effect)?.needs ?? [];
  if (needs.length > 0) {
    const controls = document.createElement("div");
    controls.className = "section";
    controls.innerHTML = `<div class="section-title">Controls</div>`;

    if (needs.includes("colorMode")) {
      const modeRow = document.createElement("div");
      modeRow.className = "field";
      modeRow.innerHTML = `<label>Color mode</label>`;
      const seg = document.createElement("div");
      seg.className = "segmented";
      [["Single", 1], ["Dual", 2], ["Random", 3]].forEach(([name, val]) => {
        const b = document.createElement("button");
        b.textContent = name;
        b.className = draft.colorMode === val ? "active" : "";
        b.onclick = () => {
          draft.colorMode = val;
          renderLightingPanel(container, actions);
          maybeApply(device);
        };
        seg.appendChild(b);
      });
      modeRow.appendChild(seg);
      controls.appendChild(modeRow);
    }

    if (needs.includes("color")) {
      const row = document.createElement("div");
      row.className = "row";
      row.style.alignItems = "flex-start";
      row.style.gap = "var(--sp-4)";

      const primary = document.createElement("div");
      primary.className = "col";
      primary.innerHTML = `<label style="font-size: var(--fs-sm); color: var(--text-secondary);">Primary</label>`;
      const cp1 = createColorPicker({
        initial: draft.color1,
        onChange: (r, g, b) => {
          draft.color1 = [r, g, b];
          maybeApply(device);
        },
      });
      primary.appendChild(cp1.element);
      row.appendChild(primary);

      if (draft.colorMode === 2 && draft.effect !== "reactive") {
        const secondary = document.createElement("div");
        secondary.className = "col";
        secondary.innerHTML = `<label style="font-size: var(--fs-sm); color: var(--text-secondary);">Secondary</label>`;
        const cp2 = createColorPicker({
          initial: draft.color2,
          onChange: (r, g, b) => {
            draft.color2 = [r, g, b];
            maybeApply(device);
          },
        });
        secondary.appendChild(cp2.element);
        row.appendChild(secondary);
      }

      controls.appendChild(row);
    }

    if (needs.includes("direction")) {
      const row = document.createElement("div");
      row.className = "field";
      row.innerHTML = `<label>Direction</label>`;
      const seg = document.createElement("div");
      seg.className = "segmented";
      [["← Left", 2], ["Right →", 1]].forEach(([name, val]) => {
        const b = document.createElement("button");
        b.textContent = name;
        b.className = draft.direction === val ? "active" : "";
        b.onclick = () => {
          draft.direction = val;
          renderLightingPanel(container, actions);
          maybeApply(device);
        };
        seg.appendChild(b);
      });
      row.appendChild(seg);
      controls.appendChild(row);
    }

    if (needs.includes("speed")) {
      const row = document.createElement("div");
      row.className = "field";
      row.innerHTML = `<label>Speed</label>`;
      const sliderRow = document.createElement("div");
      sliderRow.className = "slider-row";
      const slider = document.createElement("input");
      slider.type = "range";
      slider.min = "1"; slider.max = "4"; slider.step = "1";
      slider.value = String(draft.speed);
      slider.className = "slider";
      const val = document.createElement("span");
      val.className = "slider-value";
      val.textContent = draft.speed;
      slider.oninput = () => {
        draft.speed = parseInt(slider.value, 10);
        val.textContent = draft.speed;
      };
      slider.onchange = () => maybeApply(device);
      sliderRow.appendChild(slider);
      sliderRow.appendChild(val);
      row.appendChild(sliderRow);
      controls.appendChild(row);
    }

    layout.appendChild(controls);
  }

  const bright = document.createElement("div");
  bright.className = "section";
  bright.innerHTML = `<div class="section-title">Brightness</div>`;
  const brRow = document.createElement("div");
  brRow.className = "slider-row";
  const brSlider = document.createElement("input");
  brSlider.type = "range";
  brSlider.min = "0"; brSlider.max = "255"; brSlider.step = "1";
  brSlider.value = String(state.get("brightness") ?? 255);
  brSlider.className = "slider";
  const brVal = document.createElement("span");
  brVal.className = "slider-value";
  brVal.textContent = brSlider.value;
  brSlider.oninput = () => { brVal.textContent = brSlider.value; };
  brSlider.onchange = async () => {
    const level = parseInt(brSlider.value, 10);
    state.set("brightness", level);
    try { await api.setBrightness(device.product_id, level); }
    catch (err) { reportError(err); }
  };
  brRow.appendChild(brSlider);
  brRow.appendChild(brVal);
  bright.appendChild(brRow);
  layout.appendChild(bright);

  container.appendChild(layout);

  if (actions) {
    const applyBtn = document.createElement("button");
    applyBtn.className = "btn btn-primary";
    applyBtn.textContent = "Apply";
    applyBtn.onclick = () => applyEffect(device);
    actions.appendChild(applyBtn);
  }
}

function maybeApply(device) {
  applyEffect(device);
}

export async function applyEffect(device) {
  const [r, g, b] = draft.color1;
  const [r2, g2, b2] = draft.color2;
  try {
    await api.setEffect(device.product_id, {
      effect: draft.effect,
      r, g, b, r2, g2, b2,
      speed: draft.speed,
      direction: draft.direction,
      colorMode: draft.colorMode,
    });
  } catch (err) {
    reportError(err);
  }
}

export function currentDraft() {
  return { ...draft, color1: [...draft.color1], color2: [...draft.color2] };
}

function escape(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}
