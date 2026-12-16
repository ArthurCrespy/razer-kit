import { icon } from "../icons.js";
import { applyProfile, currentProfile } from "../session.js";
import { state } from "../state.js";
import { esc } from "../utils/dom.js";
import { openPopover } from "./popover.js";

export function profilePickerHtml() {
  const profile = currentProfile();
  const inactive = profile && profile.id !== state.get("activeProfileId");
  return `
    <button type="button" class="rk-btn rk-picker app-profile-picker" data-action="pick-profile" data-focus="pick-profile" aria-haspopup="menu" aria-label="Profile: ${esc(profile?.name ?? "none")}${inactive ? ", not active" : ""}">
      <span class="app-profile-picker-name">${esc(profile?.name ?? "No profile")}</span>
      ${inactive ? '<span class="app-muted">not active</span>' : ""}
      ${icon("chevron")}
    </button>
  `;
}

export function openProfileMenu(button) {
  const activeId = state.get("activeProfileId");
  const menu = document.createElement("div");
  menu.className = "app-menu";
  menu.setAttribute("role", "menu");
  menu.setAttribute("aria-label", "Profile");
  menu.innerHTML = state.get("profiles").map((p) => `
    <button type="button" class="rk-list-row" role="menuitemradio" aria-checked="${p.id === activeId}" data-profile="${esc(p.id)}">
      <span class="app-grow">${esc(p.name)}</span>
      ${p.id === activeId ? icon("check", 16) : ""}
    </button>
  `).join("") + `
    <button type="button" class="rk-list-row app-menu-manage" role="menuitem">Manage profiles</button>
  `;
  const close = openPopover(button, menu);
  menu.addEventListener("click", (event) => {
    const item = event.target.closest("button");
    if (!item) return;
    close();
    if (item.dataset.profile) applyProfile(item.dataset.profile);
    else state.set("currentView", "profiles");
  });
  menu.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const items = [...menu.querySelectorAll("button")];
    items.at((items.indexOf(document.activeElement) + step) % items.length).focus();
  });
  (menu.querySelector('[aria-checked="true"]') ?? menu.querySelector("button")).focus();
}
