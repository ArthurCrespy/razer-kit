import { esc } from "../utils/dom.js";

let nextId = 0;

/**
 * A modal question with two answers. `body` is trusted HTML: escape values.
 * Resolves to `{ confirmed, dialog }`, the dialog element being kept so the
 * caller can read its fields.
 */
export function openDialog({ title, body, confirmLabel, dismissLabel = "Cancel", danger = false, connected = false }) {
  return new Promise((resolve) => {
    const titleId = `dialog-title-${nextId++}`;
    const opener = document.activeElement;
    const scrim = document.createElement("div");
    scrim.className = "rk-scrim app-scrim";
    scrim.innerHTML = `
      <form class="rk-dialog" role="dialog" aria-modal="true" aria-labelledby="${titleId}">
        <div class="app-dialog-title">
          ${connected ? '<span class="rk-dot" aria-hidden="true"></span>' : ""}
          <h2 id="${titleId}">${esc(title)}</h2>
        </div>
        ${body}
        <div class="app-dialog-actions">
          <button type="button" class="rk-btn rk-btn-ghost" data-dismiss>${esc(dismissLabel)}</button>
          <button type="submit" class="rk-btn ${danger ? "rk-btn-danger-outline" : "rk-btn-primary"}">${esc(confirmLabel)}</button>
        </div>
      </form>
    `;
    const dialog = scrim.querySelector(".rk-dialog");

    const close = (confirmed) => {
      document.removeEventListener("keydown", onKeydown, true);
      scrim.remove();
      opener?.focus?.();
      resolve({ confirmed, dialog });
    };

    function onKeydown(event) {
      if (event.key === "Escape") {
        event.preventDefault();
        close(false);
        return;
      }
      if (event.key !== "Tab") return;
      const items = [...dialog.querySelectorAll("button, input, select")];
      const edge = event.shiftKey ? items[0] : items.at(-1);
      if (document.activeElement === edge || !dialog.contains(document.activeElement)) {
        event.preventDefault();
        (event.shiftKey ? items.at(-1) : items[0]).focus();
      }
    }

    scrim.addEventListener("pointerdown", (event) => {
      if (event.target === scrim) close(false);
    });
    dialog.querySelector("[data-dismiss]").addEventListener("click", () => close(false));
    dialog.addEventListener("submit", (event) => {
      event.preventDefault();
      close(true);
    });
    document.addEventListener("keydown", onKeydown, true);
    document.body.appendChild(scrim);

    const field = dialog.querySelector('input:not([type="checkbox"])');
    (field ?? dialog.querySelector(danger ? "[data-dismiss]" : '[type="submit"]')).focus();
    field?.select();
  });
}

export async function confirmDialog({ message, ...options }) {
  const { confirmed } = await openDialog({ ...options, body: `<p>${esc(message)}</p>` });
  return confirmed;
}

/** Ask for a name. Resolves to the trimmed text, or null when dismissed or empty. */
export async function promptDialog({ label = "Name", initial = "", ...options }) {
  const { confirmed, dialog } = await openDialog({
    ...options,
    body: `<label class="rk-field">${esc(label)}<input class="rk-input" name="value" value="${esc(initial)}" required></label>`,
  });
  return confirmed ? dialog.elements.value.value.trim() || null : null;
}
