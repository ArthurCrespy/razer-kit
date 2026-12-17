const THRESHOLD = 5;
const EDGE = 24;
const SCROLL_STEP = 10;

const closestOf = (indexes, distance) =>
  indexes.reduce((best, i) => (distance(i) < distance(best) ? i : best));

// Index the item `from` takes when dropped at `x`, `y`: in the closest row, next to its closest box
export function dropIndex(boxes, from, x, y) {
  const dx = (i) => Math.max(boxes[i].left - x, 0, x - boxes[i].right);
  const dy = (i) => Math.max(boxes[i].top - y, 0, y - boxes[i].bottom);
  const all = [...boxes.keys()];
  const row = dy(closestOf(all, dy));
  const closest = closestOf(all.filter((i) => dy(i) === row), dx);
  if (closest === from) return from;
  const { left, right } = boxes[closest];
  const slot = x > (left + right) / 2 ? closest + 1 : closest;
  return slot > from ? slot - 1 : slot;
}

// Drag the `item` descendants of `root` among their siblings. `onDrop` gets the old and new index, `onCancel` has to
// put the items back
export function makeReorderable(root, { item, enabled, onDrop, onCancel }) {
  root.addEventListener("pointerdown", (down) => {
    const dragged = down.target.closest(item);
    if (!dragged || down.button !== 0 || !enabled()) return;
    const list = dragged.parentElement;
    const start = [...list.children].indexOf(dragged);
    let dragging = false;

    const stop = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onAbort);
      window.removeEventListener("keydown", onKeydown, true);
      document.documentElement.classList.remove("app-dragging");
    };
    const onAbort = () => {
      stop();
      if (dragging) onCancel();
    };

    function onMove({ clientX: x, clientY: y }) {
      // The page was rendered again meanwhile
      if (!dragged.isConnected) {
        stop();
        return;
      }
      if (!dragging) {
        if (Math.hypot(x - down.clientX, y - down.clientY) < THRESHOLD) return;
        dragging = true;
        dragged.classList.add("app-dragged");
        document.documentElement.classList.add("app-dragging");
      }
      const view = list.getBoundingClientRect();
      if (y > view.bottom - EDGE) list.scrollTop += SCROLL_STEP;
      if (y < view.top + EDGE) list.scrollTop -= SCROLL_STEP;
      const items = [...list.children];
      const from = items.indexOf(dragged);
      const to = dropIndex(items.map((el) => el.getBoundingClientRect()), from, x, y);
      if (to === from) return;
      items.splice(from, 1);
      list.insertBefore(dragged, items[to] ?? null);
    }

    function onUp() {
      stop();
      if (dragging && dragged.isConnected) onDrop(start, [...list.children].indexOf(dragged));
    }

    function onKeydown(event) {
      if (event.key !== "Escape" || !dragging) return;
      event.preventDefault();
      onAbort();
    }

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onAbort);
    window.addEventListener("keydown", onKeydown, true);
  });
}
