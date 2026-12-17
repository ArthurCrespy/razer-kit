export function esc(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

// Replace the content of `root`, keeping the page scroll and the keyboard focus on the same `data-focus` value
// WebKit first lays the new content out without its container queries, which can be short enough to send the page back
// to the top
export function setHtml(root, html) {
  const focused = root.contains(document.activeElement)
    ? document.activeElement.closest("[data-focus]")?.dataset.focus
    : null;
  const { scrollX, scrollY } = window;
  root.innerHTML = html;
  if (focused) root.querySelector(`[data-focus="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
  if (window.scrollY !== scrollY) window.scrollTo(scrollX, scrollY);
}

// Delegate clicks on `[data-action]` descendants of `root` to `handlers`, called with the clicked element
// Bind once per root: it survives re-renders
export function onAction(root, handlers) {
  root.addEventListener("click", (event) => {
    const el = event.target.closest("[data-action]");
    if (!el || !root.contains(el) || el.disabled) return;
    const handler = handlers[el.dataset.action];
    if (!handler) return;
    event.preventDefault();
    handler(el, event);
  });
}

export const pressed = (on) => `aria-pressed="${on ? "true" : "false"}"`;
