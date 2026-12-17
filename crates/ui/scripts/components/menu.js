import { icon } from "../icons.js";
import { esc } from "../utils/dom.js";
import { openPopover } from "./popover.js";

export function pickerHtml({ action, label, text, note = "", className = "" }) {
  return `
    <button type="button" class="rk-btn rk-picker ${className}" data-action="${action}" data-focus="${action}" aria-haspopup="menu" aria-label="${esc(`${label}: ${text}${note ? `, ${note}` : ""}`)}">
      <span class="app-picker-text">${esc(text)}</span>
      ${note ? `<span class="app-muted">${esc(note)}</span>` : ""}
      ${icon("chevron")}
    </button>
  `;
}

// `options` holds `[value, text, disabled]` entries
export function openMenu(button, { label, options, current, onPick }) {
  const menu = document.createElement("div");
  menu.className = "app-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", label);
  menu.innerHTML = options.map(([value, text, disabled = false]) => `
    <button type="button" class="rk-list-row" role="menuitemradio" aria-checked="${value === current}" data-value="${esc(value)}"${disabled ? " disabled" : ""}>
      <span class="app-grow">${esc(text)}</span>
      ${value === current ? icon("check", 16) : ""}
    </button>
  `).join("");
  const close = openPopover(button, menu, { className: "app-popover-menu", width: button.offsetWidth });
  menu.addEventListener("click", (event) => {
    const item = event.target.closest("button");
    if (!item) return;
    close();
    button.focus();
    onPick(item.dataset.value);
  });
  menu.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const items = [...menu.querySelectorAll("button:not(:disabled)")];
    items.at((items.indexOf(document.activeElement) + step) % items.length).focus();
  });
  (menu.querySelector('[aria-checked="true"]:not(:disabled)') ?? menu.querySelector("button:not(:disabled)")).focus();
}
