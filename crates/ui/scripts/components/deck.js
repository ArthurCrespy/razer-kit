import { esc } from "../utils/dom.js";

const LAYOUT_URL = "/layouts/us-ansi-60.json";

let rows = [];

/** Load the keyboard layout once, before the first render. */
export async function loadLayout() {
  const res = await fetch(LAYOUT_URL);
  if (!res.ok) throw new Error(`Failed to load keyboard layout: ${res.status}`);
  rows = layoutRows(await res.json());
}

/** Layout keys grouped by physical row, each with its index in the layout. */
export function layoutRows(layout) {
  const grouped = [];
  layout.keys.forEach((key, index) => (grouped[key.row] ??= []).push({ ...key, index }));
  return grouped;
}

/** Every key of the loaded layout, in order. */
export const layoutKeys = () => rows.flat();

export const keyName = (key) => key.label.trim() || key.id;

/**
 * KeyboardDeck markup. `describe(key)` returns
 * `{ led?, className?, pressed?, disabled?, aria? }`; with `interactive`, keys are buttons
 * carrying `data-key="<layout id>"`.
 */
export function deckHtml({ describe, interactive = false, label, style = "" }) {
  const keyHtml = (key) => {
    const { led = null, className = "", pressed = null, disabled = false, aria = keyName(key) } = describe(key);
    const toggle = pressed == null ? "" : ` aria-pressed="${pressed}"`;
    const shared = `class="rk-key ${className}" data-key="${esc(key.id)}" data-w="${key.w}"${led ? ` style="--led: ${led}"` : ""}`;
    const legend = esc(key.label.trim());
    return interactive
      ? `<button type="button" ${shared} data-focus="key-${esc(key.id)}" aria-label="${esc(aria)}"${toggle}${disabled ? " disabled" : ""}>${legend}</button>`
      : `<span ${shared}>${legend}</span>`;
  };
  return `
    <div class="rk-deck app-deck" role="${interactive ? "group" : "img"}" aria-label="${esc(label)}" style="${style}">
      ${rows.map((row) => `<div class="rk-deck-row">${row.map(keyHtml).join("")}</div>`).join("")}
    </div>
  `;
}

/** The unlit silhouette shown while no device is connected. */
export function silhouetteHtml() {
  return `
    <div class="app-silhouette" aria-hidden="true">
      ${rows.map((row) => `<div class="app-silhouette-row">${row.map((key) => `<span style="flex-grow: ${key.w}"></span>`).join("")}</div>`).join("")}
    </div>
  `;
}
