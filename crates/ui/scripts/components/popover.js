let open = null;

/**
 * Show `content` in a floating panel under `anchor`, closed by Escape, an
 * outside press, a second call for the same anchor or the returned function.
 */
export function openPopover(anchor, content, { align = "start", onClose = () => {} } = {}) {
  if (open?.anchor === anchor) {
    open.close();
    return () => {};
  }
  const panel = document.createElement("div");
  panel.className = "rk-popover app-popover";
  panel.append(content);
  document.body.appendChild(panel);

  const rect = anchor.getBoundingClientRect();
  const left = align === "end" ? rect.right - panel.offsetWidth : rect.left;
  const below = rect.bottom + 6;
  const fits = below + panel.offsetHeight <= window.innerHeight;
  panel.style.left = `${Math.max(8, Math.min(left, window.innerWidth - panel.offsetWidth - 8))}px`;
  panel.style.top = `${fits ? below : Math.max(8, rect.top - panel.offsetHeight - 6)}px`;

  const close = () => {
    if (!panel.isConnected) return;
    document.removeEventListener("pointerdown", onPress, true);
    document.removeEventListener("keydown", onKeydown, true);
    window.removeEventListener("resize", close);
    panel.remove();
    open = null;
    onClose();
  };
  function onPress(event) {
    if (!panel.contains(event.target) && !anchor.contains(event.target)) close();
  }
  function onKeydown(event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    close();
    anchor.focus();
  }

  document.addEventListener("pointerdown", onPress, true);
  document.addEventListener("keydown", onKeydown, true);
  window.addEventListener("resize", close);
  open = { anchor, close };
  return close;
}
