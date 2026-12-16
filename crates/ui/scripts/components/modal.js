import { esc } from "../utils/dom.js";

/**
 * Generic modal helper.
 * opts = {
 *   title: string,
 *   body: string (HTML) | HTMLElement,
 *   buttons: [{ label, variant: "primary"|"secondary"|"ghost"|"danger", value }],
 *   dismissOnBackdrop: bool,
 * }
 * Returns Promise<value> — resolves with the button value, or null on backdrop dismiss.
 */
export function modal(opts = {}) {
  const {
    title = "",
    body = "",
    buttons = [{ label: "OK", variant: "primary", value: true }],
    dismissOnBackdrop = true,
  } = opts;

  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";

    const btns = buttons
      .map(
        (b, i) =>
          `<button class="btn btn-${b.variant ?? "secondary"}" data-mi="${i}">${esc(b.label)}</button>`
      )
      .join("");

    backdrop.innerHTML = `
      <div class="modal" role="dialog" aria-modal="true">
        <div class="modal-header"><h3>${esc(title)}</h3></div>
        <div class="modal-body"></div>
        <div class="modal-footer">${btns}</div>
      </div>
    `;

    // Insert body — supports HTML string or DOM node
    const bodyEl = backdrop.querySelector(".modal-body");
    if (body instanceof HTMLElement) {
      bodyEl.appendChild(body);
    } else {
      bodyEl.innerHTML = body;
    }

    const close = (v) => {
      backdrop.remove();
      resolve(v);
    };

    if (dismissOnBackdrop) {
      backdrop.addEventListener("click", (e) => {
        if (e.target === backdrop) close(null);
      });
    }

    backdrop.querySelectorAll("[data-mi]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const idx = parseInt(btn.dataset.mi, 10);
        close(buttons[idx].value);
      });
    });

    document.body.appendChild(backdrop);
    // Focus the last (primary) button by default
    const lastBtn = backdrop.querySelector(".modal-footer button:last-child");
    if (lastBtn) lastBtn.focus();
  });
}

