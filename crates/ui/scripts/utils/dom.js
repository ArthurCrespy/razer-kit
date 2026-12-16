/** Escape a value for interpolation into HTML text or attribute values. */
export function esc(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

/**
 * Replace the content of `root`, keeping keyboard focus on the element that
 * carries the same `data-focus` value as the one focused before, and the page
 * scroll: WebKit first lays the new content out without its container queries,
 * which can be short enough to send the page back to the top.
 */
export function setHtml(root, html) {
  const focused = root.contains(document.activeElement)
    ? document.activeElement.closest("[data-focus]")?.dataset.focus
    : null;
  const { scrollX, scrollY } = window;
  root.innerHTML = html;
  if (focused) root.querySelector(`[data-focus="${CSS.escape(focused)}"]`)?.focus({ preventScroll: true });
  if (window.scrollY !== scrollY) window.scrollTo(scrollX, scrollY);
}

/**
 * Delegate clicks on `[data-action]` descendants of `root` to `handlers`,
 * called with the clicked element. Bind once per root: it survives re-renders.
 */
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

/** `aria-pressed` attribute for tiles, segments, swatches and keys. */
export const pressed = (on) => `aria-pressed="${on ? "true" : "false"}"`;
