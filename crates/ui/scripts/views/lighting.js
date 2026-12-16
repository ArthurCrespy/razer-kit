import { createColorPicker } from "../components/color-picker.js";
import { deckHtml, keyName, layoutKeys } from "../components/deck.js";
import {
  editorActions, pageHeaderHtml, profilePickerHtml, saveButtonHtml, syncSaveButton,
} from "../components/page-header.js";
import { openPopover } from "../components/popover.js";
import { icon } from "../icons.js";
import { currentPid, draft, editBrightness, editLighting, isKeyboard } from "../session.js";
import { onAction, pressed, setHtml } from "../utils/dom.js";
import {
  controlsToLighting, defaultControls, effectById, EFFECTS, levelToPercent, lightingToControls,
  percentToLevel, rgbToHex, sliderToSpeed, speedToSlider, SWATCHES, swatchName,
} from "../utils/lighting.js";
import { cyclesPerSecond, haloColor, haloMoves, keyLed } from "../utils/preview.js";

const COLOR_MODES = ["Single", "Dual", "Random"];
const DIRECTIONS = [["LeftToRight", "Left to right"], ["RightToLeft", "Right to left"]];

const FRAME_MS = 33;

const ledAt = (keys, led) => keys.find((k) => k.row === led[0] && k.col === led[1]);
const sameColor = (led, [r, g, b]) => led != null && led.r === r && led.g === g && led.b === b;

/** Custom effect keys with `led` painted in `rgb`, or turned off when `rgb` is null. */
export function paintKey(keys, led, rgb) {
  const others = keys.filter((k) => k.row !== led[0] || k.col !== led[1]);
  if (!rgb) return others;
  const [r, g, b] = rgb;
  return [...others, { row: led[0], col: led[1], r, g, b }];
}

export function mountLighting(root) {
  let controls = readControls();
  let slot = "color1";
  let stroke = null;
  let editing = false;
  let cycles = 0;
  let lastFrame = null;
  let frameRequest = null;

  function readControls() {
    return { ...defaultControls(), ...lightingToControls(draft.get()?.lighting) };
  }

  const effect = () => effectById(controls.effect);
  const brightness = () => levelToPercent(draft.get().brightness);
  const colorDisabled = () => !effect().color || (effect().colorMode && controls.colorMode === "Random");
  const colorSlot = () => (effect().colorMode && controls.colorMode === "Dual" ? slot : "color1");

  function commit(patch) {
    controls = { ...controls, ...patch };
    editing = true;
    editLighting(controlsToLighting(controls));
    editing = false;
    syncSaveButton(root);
  }

  // ─── Markup ────────────────────────────────────────────────────────────────

  function deckStyle() {
    const halo = haloColor(draft.get().lighting, cycles);
    const shadow = halo ? `box-shadow: 0 40px 90px -40px color-mix(in srgb, ${halo} 70%, transparent);` : "";
    return `filter: saturate(${(0.3 + brightness() / 120).toFixed(2)}); ${shadow}`;
  }

  function describeKey(key) {
    const { lighting } = draft.get();
    const led = keyLed(lighting, key, key.index, cycles, layoutKeys().length);
    if (!effect().paint) return { led };
    const lit = ledAt(lighting.keys, key.led);
    return { led, aria: `${keyName(key)}, ${lit ? rgbToHex([lit.r, lit.g, lit.b]) : "off"}` };
  }

  function previewHtml() {
    return deckHtml({
      describe: describeKey,
      interactive: Boolean(effect().paint),
      label: effect().paint ? "Paint the keys" : "Live preview of the keyboard lighting",
      style: deckStyle(),
    });
  }

  function segmentedHtml(label, action, options, current, beside = "") {
    return `
      <div class="app-control">
        <span>${label}</span>
        <div class="app-segmented-row">
          <div class="rk-segmented app-segmented" role="group" aria-label="${label}">
            ${options.map(([value, text]) => `<button type="button" class="rk-segment" data-action="${action}" data-value="${value}" data-focus="${action}-${value}" ${pressed(value === current)}>${text}</button>`).join("")}
          </div>
          ${beside}
        </div>
      </div>
    `;
  }

  function colorHtml() {
    const disabled = colorDisabled() ? " disabled" : "";
    const current = controls[colorSlot()];
    const selected = disabled ? undefined : swatchName(current);
    return `
      <div class="app-control">
        <span class="app-control-head">
          Color
          <span class="rk-slider-value" data-hex>${disabled ? "—" : rgbToHex(current)}</span>
        </span>
        <div class="rk-swatches">
          ${SWATCHES.map(({ name, rgb }) => `<button type="button" class="rk-swatch" data-action="swatch" data-value="${name}" data-focus="swatch-${name}" aria-label="${name}" style="background: rgb(${rgb.join(" ")})" ${pressed(name === selected)}${disabled}></button>`).join("")}
          <button type="button" class="rk-swatch app-swatch-custom" data-action="hex" data-focus="hex" aria-haspopup="dialog" aria-label="Custom color" ${pressed(selected === null)}${disabled}></button>
        </div>
      </div>
    `;
  }

  function slotHtml() {
    if (controls.colorMode !== "Dual") return "";
    return `
      <div class="rk-segmented app-segmented" role="group" aria-label="Color to edit">
        ${["color1", "color2"].map((name, i) => `<button type="button" class="rk-segment" data-action="slot" data-value="${name}" data-focus="slot-${name}" ${pressed(name === slot)}>${i === 0 ? "First" : "Second"}</button>`).join("")}
      </div>
    `;
  }

  function speedHtml() {
    const { speeds } = effect();
    if (!speeds) return "";
    const value = speedToSlider(controls.speed, speeds);
    return `
      <label class="rk-slider">
        <span class="rk-slider-head">Speed <span class="rk-slider-value" data-speed>${value}</span></span>
        <input type="range" min="1" max="${speeds}" value="${value}" data-input="speed" data-focus="speed">
      </label>
    `;
  }

  function settingsHtml() {
    const e = effect();
    return `
      <h2 class="rk-card-title">Settings</h2>
      <div class="app-settings-columns">
        <div class="app-settings-column">
          ${colorHtml()}
          ${e.colorMode ? segmentedHtml("Color mode", "color-mode", COLOR_MODES.map((m) => [m, m]), controls.colorMode, slotHtml()) : ""}
          ${e.direction ? segmentedHtml("Direction", "direction", DIRECTIONS, controls.direction) : ""}
          ${e.paint ? `
            <div class="rk-actions">
              <button type="button" class="rk-btn rk-btn-sm" data-action="fill" data-focus="fill">Fill all keys</button>
              <button type="button" class="rk-btn rk-btn-sm" data-action="clear" data-focus="clear"${controls.keys.length ? "" : " disabled"}>Clear</button>
            </div>` : ""}
        </div>
        <div class="app-settings-column">
          <label class="rk-slider">
            <span class="rk-slider-head">Brightness <span class="rk-slider-value" data-brightness>${brightness()}%</span></span>
            <input type="range" min="10" max="100" value="${brightness()}" data-input="brightness" data-focus="brightness">
          </label>
          ${speedHtml()}
        </div>
      </div>
    `;
  }

  function render() {
    const keyboard = isKeyboard(currentPid());
    setHtml(root, `
      ${pageHeaderHtml("Lighting", profilePickerHtml() + saveButtonHtml())}
      ${keyboard ? `<section class="rk-card app-hero" aria-label="Live preview" data-preview>${previewHtml()}</section>` : ""}
      <div class="app-lighting-cards">
        <section class="rk-card app-card-tight">
          <h2 class="rk-card-title">Effect</h2>
          <div class="rk-tiles">
            ${EFFECTS.filter((e) => keyboard || !e.paint).map((e) => `
              <button type="button" class="rk-tile" data-action="effect" data-value="${e.id}" data-focus="effect-${e.id}" ${pressed(e.id === controls.effect)}>
                ${icon(e.id)}<span>${e.label}</span>
              </button>`).join("")}
          </div>
        </section>
        <section class="rk-card app-card-settings">${settingsHtml()}</section>
      </div>
    `);
  }

  function renderPreview() {
    const preview = root.querySelector("[data-preview]");
    if (preview) setHtml(preview, previewHtml());
  }

  // ─── Animation ─────────────────────────────────────────────────────────────

  function drawFrame(now) {
    frameRequest = requestAnimationFrame(drawFrame);
    if (lastFrame != null && now - lastFrame < FRAME_MS) return;
    const seconds = lastFrame == null ? 0 : Math.min((now - lastFrame) / 1000, 1);
    lastFrame = now;
    const lighting = draft.get()?.lighting;
    const deck = root.querySelector(".rk-deck");
    if (!deck || !lighting || !cyclesPerSecond(lighting)) return;
    cycles += seconds * cyclesPerSecond(lighting);
    const keys = layoutKeys();
    const elements = deck.querySelectorAll("[data-key]");
    keys.forEach((key, i) => {
      const led = keyLed(lighting, key, key.index, cycles, keys.length);
      if (led) elements[i]?.style.setProperty("--led", led);
      else elements[i]?.style.removeProperty("--led");
    });
    if (haloMoves(lighting)) deck.style.cssText = deckStyle();
  }

  // ─── Interaction ───────────────────────────────────────────────────────────

  function change(patch) {
    commit(patch);
    render();
  }

  function openPicker(button) {
    const picker = createColorPicker({
      initial: controls[colorSlot()],
      onChange: (rgb) => {
        commit({ [colorSlot()]: rgb });
        renderPreview();
        root.querySelector("[data-hex]").textContent = rgbToHex(rgb);      },
    });
    openPopover(button, picker, { onClose: render });
    picker.querySelector(".cp-hex").focus();
  }

  onAction(root, {
    ...editorActions,
    effect: (el) => {
      if (el.dataset.value !== controls.effect) cycles = 0;
      change({ effect: el.dataset.value });
    },
    "color-mode": (el) => change({ colorMode: el.dataset.value }),
    direction: (el) => change({ direction: el.dataset.value }),
    slot: (el) => {
      slot = el.dataset.value;
      render();
    },
    swatch: (el) => change({ [colorSlot()]: SWATCHES.find((s) => s.name === el.dataset.value).rgb }),
    hex: openPicker,
    fill: () => change({
      keys: layoutKeys().reduce((keys, key) => paintKey(keys, key.led, controls.color1), []),
    }),
    clear: () => change({ keys: [] }),
  });

  root.addEventListener("input", (event) => {
    const value = Number(event.target.value);
    if (event.target.dataset.input === "brightness") {
      editing = true;
      editBrightness(percentToLevel(value));
      editing = false;
      root.querySelector("[data-brightness]").textContent = `${value}%`;
      const deck = root.querySelector(".rk-deck");
      if (deck) deck.style.cssText = deckStyle();
      syncSaveButton(root);
    } else if (event.target.dataset.input === "speed") {
      commit({ speed: sliderToSpeed(value, effect().speeds) });
      root.querySelector("[data-speed]").textContent = value;
    }
  });

  // Painting: the first key of a stroke decides whether it paints or erases.
  function paint(el) {
    const key = layoutKeys().find((k) => k.id === el.dataset.key);
    const rgb = stroke === "erase" ? null : controls.color1;
    commit({ keys: paintKey(controls.keys, key.led, rgb) });
    el.style.setProperty("--led", rgb ? `rgb(${rgb.join(" ")})` : "var(--led-off)");
    el.setAttribute("aria-label", describeKey(key).aria);
    root.querySelector(".rk-deck").style.cssText = deckStyle();
    root.querySelector('[data-action="clear"]').disabled = controls.keys.length === 0;
  }

  function startStroke(el) {
    const key = layoutKeys().find((k) => k.id === el.dataset.key);
    stroke = sameColor(ledAt(controls.keys, key.led), controls.color1) ? "erase" : "paint";
    paint(el);
  }

  const keyUnder = (event) => (effect().paint ? event.target.closest?.("button[data-key]") : null);

  root.addEventListener("pointerdown", (event) => {
    const el = keyUnder(event);
    if (!el || event.button !== 0) return;
    el.releasePointerCapture?.(event.pointerId);
    startStroke(el);
  });
  root.addEventListener("pointerover", (event) => {
    const el = stroke && keyUnder(event);
    if (el) paint(el);
  });
  const endStroke = () => {
    stroke = null;
  };
  window.addEventListener("pointerup", endStroke);
  window.addEventListener("pointercancel", endStroke);
  root.addEventListener("click", (event) => {
    const el = keyUnder(event);
    // A keyboard press: pointer clicks were painted on pointerdown.
    if (!el || event.detail !== 0) return;
    startStroke(el);
    endStroke();
  });

  const unsubscribe = draft.subscribe(() => {
    if (editing || !draft.get()) return;
    controls = readControls();
    render();
  });

  render();
  frameRequest = requestAnimationFrame(drawFrame);
  return {
    render,
    destroy() {
      unsubscribe();
      cancelAnimationFrame(frameRequest);
      window.removeEventListener("pointerup", endStroke);
      window.removeEventListener("pointercancel", endStroke);
    },
  };
}
