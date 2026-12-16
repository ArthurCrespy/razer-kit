import { icon } from "../icons.js";
import { canSave, createProfile, discardDraft, draft, saveToDevice } from "../session.js";
import { esc } from "../utils/dom.js";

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
  "new-profile": () => createProfile(),
};
