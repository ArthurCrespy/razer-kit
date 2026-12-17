import { api, reportError } from "../api.js";
import { icon } from "../icons.js";
import { canSave, createProfile, discardDraft, draft, saveToDevice } from "../session.js";
import { state } from "../state.js";
import { esc } from "../utils/dom.js";

export function pageHeaderHtml(title, actions = "", beside = "") {
  return `
    <header class="rk-page-header">
      <div class="app-page-heading"><h1 class="rk-page-title">${esc(title)}</h1>${beside}</div>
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

// Keep Discard and Save in step with the draft without re-rendering the page
export function syncDraftButtons(root) {
  const discard = root.querySelector('[data-action="discard"]');
  if (discard) discard.disabled = !draft.isDirty();
  const save = root.querySelector('[data-action="save"]');
  if (save) save.disabled = !canSave();
}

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

export function remapErrorHtml() {
  const error = state.get("remapError");
  if (!error) return "";
  return `
    <div class="rk-banner" role="status">
      <span class="app-grow">Mappings are not running: ${esc(error)}</span>
      ${state.get("accessibilityGranted") ? "" : '<button type="button" class="rk-btn rk-btn-sm" data-action="open-accessibility">Open System Settings</button>'}
    </div>
  `;
}

export const editorActions = {
  "open-accessibility": () => api.openAccessibilitySettings().catch(reportError),
  discard: () => discardDraft(),
  save: () => saveToDevice(),
  "new-profile": () => createProfile(),
};
