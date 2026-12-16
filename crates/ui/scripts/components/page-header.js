import { icon } from "../icons.js";
import { applyProfile, canSave, createProfile, currentProfile, discardDraft, draft, saveToDevice } from "../session.js";
import { state } from "../state.js";
import { esc } from "../utils/dom.js";
import { openPopover } from "./popover.js";

export function pageHeaderHtml(title, actions = "") {
  return `
    <header class="rk-page-header">
      <h1 class="rk-page-title">${esc(title)}</h1>
      <div class="rk-actions">${actions}</div>
    </header>
  `;
}

export function draftButtonsHtml() {
  return `
    <button type="button" class="rk-btn" data-action="discard" data-focus="discard"${draft.isDirty() ? "" : " disabled"}>Discard</button>
    <button type="button" class="rk-btn rk-btn-primary" data-action="save" data-focus="save"${canSave() ? "" : " disabled"}>Save to device</button>
  `;
}

/** Keep Discard and Save in step with the draft without re-rendering the page. */
export function syncDraftButtons(root) {
  const discard = root.querySelector('[data-action="discard"]');
  if (discard) discard.disabled = !draft.isDirty();
  const save = root.querySelector('[data-action="save"]');
  if (save) save.disabled = !canSave();
}

export function profilePickerHtml() {
  const profile = currentProfile();
  const inactive = profile && profile.id !== state.get("activeProfileId");
  return `
    <button type="button" class="rk-btn rk-picker" data-action="pick-profile" data-focus="pick-profile" aria-haspopup="menu" aria-label="Profile: ${esc(profile?.name ?? "none")}${inactive ? ", not active" : ""}">
      ${esc(profile?.name ?? "No profile")}
      ${inactive ? '<span class="app-muted">not active</span>' : ""}
      ${icon("chevron")}
    </button>
  `;
}

/** Shown on the pages whose content only exists inside a profile. */
export function noProfileHtml(message) {
  return `
    <section class="rk-card">
      <div class="rk-empty">
        <p>${esc(message)}</p>
        <button type="button" class="rk-btn rk-btn-primary" data-action="new-profile">${icon("plus")}New profile</button>
      </div>
    </section>
  `;
}

/** `onAction` handlers shared by the pages that edit the current device. */
export const editorActions = {
  discard: () => discardDraft(),
  save: () => saveToDevice(),
  "pick-profile": (button) => openProfileMenu(button),
  "new-profile": () => createProfile(),
};

function openProfileMenu(button) {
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
  const close = openPopover(button, menu, { align: "end" });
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
