import { esc } from "../utils/dom.js";

const LAYOUT_URLS = { ansi: "/layouts/us-ansi-60.json", iso: "/layouts/iso-60.json" };
const ROW_UNITS = 15;

const layouts = {};
let rows = [];

/** Load the keyboard layouts once, before the first render. */
export async function loadLayouts() {
  await Promise.all(Object.entries(LAYOUT_URLS).map(async ([id, url]) => {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`Failed to load keyboard layout: ${res.status}`);
    layouts[id] = layoutRows(await res.json());
  }));
}

/** Choose the physical layout every deck shows: "ansi" or "iso". */
export function selectLayout(id) {
  rows = layouts[id] ?? layouts.ansi;
}

/** Layout keys grouped by physical row, each with its index in the layout. */
export function layoutRows(layout) {
  const grouped = [];
  layout.keys.forEach((key, index) => (grouped[key.row] ??= []).push({ ...key, index }));
  return grouped;
}

/** Markup of a row, with `gapHtml(units)` wherever no key of that row sits. */
export function rowHtml(row, keyHtml, gapHtml) {
  let col = 0;
  const cells = row.map((key) => {
    const gap = key.col > col ? gapHtml(key.col - col) : "";
    col = key.col + key.w;
    return gap + keyHtml(key);
  });
  return cells.join("") + (col < ROW_UNITS ? gapHtml(ROW_UNITS - col) : "");
}

/** Every key of the selected layout, in order. */
export const layoutKeys = () => rows.flat();

export const keyName = (key) => key.label.trim() || key.id;

const shapeClass = (key) => (key.shape ? `app-key-${key.shape}` : "");

/**
 * KeyboardDeck markup. `describe(key)` returns
 * `{ led?, className?, pressed?, disabled?, aria? }`; with `interactive`, keys are buttons
 * carrying `data-key="<layout id>"`.
 */
export function deckHtml({ describe, interactive = false, label, style = "" }) {
  const keyHtml = (key) => {
    const { led = null, className = "", pressed = null, disabled = false, aria = keyName(key) } = describe(key);
    const toggle = pressed == null ? "" : ` aria-pressed="${pressed}"`;
    const shared = `class="rk-key ${shapeClass(key)}${className}" data-key="${esc(key.id)}" data-w="${key.w}"${led ? ` style="--led: ${led}"` : ""}`;
    const legend = esc(key.label.trim());
    return interactive
      ? `<button type="button" ${shared} data-focus="key-${esc(key.id)}" aria-label="${esc(aria)}"${toggle}${disabled ? " disabled" : ""}>${legend}</button>`
      : `<span ${shared}>${legend}</span>`;
  };
  const gapHtml = (units) => `<span class="app-key-gap" style="flex-grow: ${units}"></span>`;
  return `
    <div class="app-deck-fit">
      <div class="rk-deck app-deck" role="${interactive ? "group" : "img"}" aria-label="${esc(label)}" style="${style}">
        ${rows.map((row) => `<div class="rk-deck-row">${rowHtml(row, keyHtml, gapHtml)}</div>`).join("")}
      </div>
    </div>
  `;
}

/** The unlit silhouette shown while no device is connected. */
export function silhouetteHtml() {
  const keyHtml = (key) => `<span class="${shapeClass(key)}" style="flex-grow: ${key.w}"></span>`;
  const gapHtml = (units) => `<i class="app-key-gap" style="flex-grow: ${units}"></i>`;
  return `
    <div class="app-silhouette" aria-hidden="true">
      ${rows.map((row) => `<div class="app-silhouette-row">${rowHtml(row, keyHtml, gapHtml)}</div>`).join("")}
    </div>
  `;
}
