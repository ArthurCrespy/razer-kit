import { api, reportError, toast } from "../api.js";
import { state } from "../state.js";
import { createColorPicker } from "./color-picker.js";
import { debounce } from "../utils/debounce.js";
import { esc } from "../utils/dom.js";
import { defaultDeviceProfile, draftToLighting, lightingToDraft } from "../utils/lighting.js";

const previewEffect = debounce((device) => applyEffect(device, false), 50);
const previewBrightness = debounce(async (pid, level) => {
  try { await api.setBrightness(pid, level, false); }
  catch (err) { reportError(err); }
}, 50);

const EFFECTS = [
  { id: "static",    label: "Static",    icon: "●", needs: ["color"] },
  { id: "breathing", label: "Breathing", icon: "◐", needs: ["color", "colorMode"] },
  { id: "wave",      label: "Wave",      icon: "≋", needs: ["direction", "speed"] },
  { id: "spectrum",  label: "Spectrum",  icon: "⚇", needs: [] },
  { id: "reactive",  label: "Reactive",  icon: "✦", needs: ["color", "speed"] },
  { id: "starlight", label: "Starlight", icon: "✧", needs: ["color", "colorMode", "speed"] },
  { id: "none",      label: "Off",       icon: "○", needs: [] },
];

const draft = {
  effect: "static",
  color1: [68, 214, 44],
  color2: [0, 80, 255],
  colorMode: 1,
  speed: 2,
  direction: 1,
  _dirty: false,
  // Brightness was previewed (NOSTORE) and must be persisted on Save.
  _brightnessDirty: false,
};

function syncDirtyDot(btn) {
  if (!btn) return;
  const dot = btn.querySelector(".dirty-dot");
  if (draft._dirty && !dot) {
    const d = document.createElement("span");
    d.className = "dirty-dot";
    btn.prepend(d);
  } else if (!draft._dirty && dot) {
    dot.remove();
  }
}

function clearDirty(btn) {
  draft._dirty = false;
  draft._brightnessDirty = false;
  syncDirtyDot(btn);
}

/**
 * context: { mode: "device"|"profile", profile?, pid? }
 * mode "device" (default): sends hardware packets, saves to active profile via backend.
 * mode "profile": no packets, Save updates profile.devices[pid].lighting in memory + api.saveProfile.
 */
export function renderLightingPanel(container, actions, context = {}) {
  const mode = context.mode || "device";
  container.innerHTML = "";
  if (actions) actions.innerHTML = "";
  // Profile mode edits stored data only and needs no connected device.
  const device = mode === "device" ? state.get("activeDevice") : null;

  if (mode === "device" && !device) {
    container.innerHTML = `
      <div class="empty-state">
        <h3>No device selected</h3>
        <p>Pick a device from the Devices panel to configure its lighting.</p>
      </div>
    `;
    return;
  }

  // Internal re-renders (after an edit) keep the in-progress draft and its
  // dirty state; only a fresh render seeds the draft and resets dirtiness.
  if (!context._keepDraft) {
    if (mode === "profile" && context.profile && context.pid != null) {
      const seeded = lightingToDraft(context.profile.devices?.[String(context.pid)]?.lighting);
      if (seeded) Object.assign(draft, seeded);
    }
    clearDirty(null);
  }
  const rerender = () => renderLightingPanel(container, actions, { ...context, _keepDraft: true });

  let saveBtn = null;
  // Record an edit: mark dirty, live-preview it on the device, and either
  // re-render (control layout may change) or just refresh the Save dot.
  const changed = (needsRerender) => {
    draft._dirty = true;
    if (mode === "device") maybeApply(device);
    if (needsRerender) rerender();
    else syncDirtyDot(saveBtn);
  };

  const layout = document.createElement("div");
  layout.className = "col";

  if (mode === "device") {
    const header = document.createElement("div");
    header.className = "row";
    header.style.justifyContent = "space-between";
    header.innerHTML = `
      <div class="col" style="gap: 2px;">
        <div class="card-title">${esc(device.name)}</div>
        <div class="card-subtitle">PID 0x${device.product_id.toString(16).padStart(4, "0")}</div>
      </div>
    `;
    layout.appendChild(header);
  }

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
      changed(true);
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
          changed(true);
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
          changed(false);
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
            changed(false);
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
          changed(true);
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
      // Preview once the drag ends rather than on every step.
      slider.onchange = () => changed(false);
      sliderRow.appendChild(slider);
      sliderRow.appendChild(val);
      row.appendChild(sliderRow);
      controls.appendChild(row);
    }

    layout.appendChild(controls);
  }

  if (mode === "device") {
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
    brSlider.oninput = () => {
      brVal.textContent = brSlider.value;
      const level = parseInt(brSlider.value, 10);
      state.set("brightness", level);
      previewBrightness(device.product_id, level);
      draft._dirty = true;
      draft._brightnessDirty = true;
      syncDirtyDot(saveBtn);
    };
    brSlider.onchange = () => {
      previewBrightness.flush?.();
    };
    brRow.appendChild(brSlider);
    brRow.appendChild(brVal);
    bright.appendChild(brRow);
    layout.appendChild(bright);
  }

  container.appendChild(layout);

  // Save button (or header actions)
  const targetForBtn = actions || (() => {
    const row = document.createElement("div");
    row.className = "row";
    row.style.justifyContent = "flex-end";
    row.style.marginTop = "var(--sp-3)";
    layout.appendChild(row);
    return row;
  })();

  saveBtn = document.createElement("button");
  saveBtn.className = "btn btn-primary";
  saveBtn.textContent = "Save";
  syncDirtyDot(saveBtn);
  saveBtn.onclick = async () => {
    previewEffect.cancel();
    previewBrightness.cancel();
    let ok = false;
    if (mode === "device") {
      ok = await applyEffect(device, true);
      if (ok && draft._brightnessDirty) {
        try {
          await api.setBrightness(device.product_id, state.get("brightness") ?? 255, true);
        } catch (err) {
          reportError(err);
          ok = false;
        }
      }
      if (ok) {
        // The backend also wrote this into the active profile; refresh our
        // copy so a later save of that profile doesn't revert it.
        try { state.set("profiles", await api.getProfiles()); } catch (_) { /* non-fatal */ }
        toast("Lighting saved");
      }
    } else if (mode === "profile" && context.profile && context.pid != null) {
      ok = await saveToProfile(context.profile, context.pid, context.onUpdate);
    }
    if (ok) clearDirty(saveBtn);
  };

  if (actions) {
    actions.appendChild(saveBtn);
  } else {
    targetForBtn.appendChild(saveBtn);
  }
}

/** Returns true on success. */
async function saveToProfile(profile, pid, onUpdate) {
  const pidKey = String(pid);
  const updatedProfile = {
    ...profile,
    devices: {
      ...profile.devices,
      [pidKey]: {
        ...(profile.devices?.[pidKey] ?? defaultDeviceProfile(pid)),
        lighting: draftToLighting(draft),
      },
    },
    updated_at: new Date().toISOString(),
  };
  try {
    await api.saveProfile(updatedProfile);
    // Clear dirtiness before publishing: the profiles update re-renders views.
    clearDirty(null);
    if (onUpdate) onUpdate(updatedProfile);
    const profiles = state.get("profiles") ?? [];
    state.set("profiles", profiles.map((p) => p.id === updatedProfile.id ? updatedProfile : p));
    toast("Profile saved");
    return true;
  } catch (err) {
    reportError(err);
    return false;
  }
}

function maybeApply(device) {
  previewEffect(device);
}

/** Sends the draft effect to the device. Returns true on success. */
export async function applyEffect(device, persistent = true) {
  const [r, g, b] = draft.color1;
  const [r2, g2, b2] = draft.color2;
  try {
    await api.setEffect(device.product_id, {
      effect: draft.effect,
      r, g, b, r2, g2, b2,
      speed: draft.speed,
      direction: draft.direction,
      colorMode: draft.colorMode,
    }, persistent);
    return true;
  } catch (err) {
    reportError(err);
    return false;
  }
}

export function currentDraft() {
  return { ...draft, color1: [...draft.color1], color2: [...draft.color2] };
}

export function isDirty() {
  return draft._dirty;
}

/** Drop unsaved lighting edits (after the user confirmed discarding them). */
export function discardDraft() {
  previewEffect.cancel();
  previewBrightness.cancel();
  clearDirty(null);
}
