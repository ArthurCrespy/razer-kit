/** Escape a value for interpolation into HTML text or attribute values. */
export function esc(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

/** Show the right-hand info sidebar and render into it. */
export function setInfoSidebar(renderer, ...args) {
  const layout = document.querySelector(".app-layout");
  const sidebar = document.getElementById("info-sidebar");
  if (!layout || !sidebar) return;
  layout.setAttribute("data-info", "on");
  renderer(sidebar, ...args);
}

/** Hide and empty the right-hand info sidebar. */
export function clearInfoSidebar() {
  const layout = document.querySelector(".app-layout");
  const sidebar = document.getElementById("info-sidebar");
  if (!layout || !sidebar) return;
  layout.removeAttribute("data-info");
  sidebar.innerHTML = "";
}
