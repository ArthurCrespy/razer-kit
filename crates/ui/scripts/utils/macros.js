import { keyLabel } from "./keys.js";

export const DEFAULT_DELAY_MS = 50;

export function eventText(event) {
  if (event.type === "delay") return { label: `${event.ms} ms`, sign: "", aria: `Delay ${event.ms} ms` };
  const label = keyLabel(event.key);
  const down = event.type === "key_down";
  return {
    label,
    sign: down ? "↓" : "↑",
    aria: `${label} key ${down ? "down" : "up"}`,
  };
}

export const insertEvent = (events, index, event) => [...events.slice(0, index), event, ...events.slice(index)];

export const removeEvent = (events, index) => events.filter((_, i) => i !== index);

// Move an event of a macro, or a macro of the list
export function moveItem(items, index, step) {
  const target = index + step;
  if (target < 0 || target >= items.length) return items;
  return insertEvent(removeEvent(items, index), target, items[index]);
}

// Replace the recorded pauses: none while a key is pressed then released, `ms` between a release and the next press
export function normalizeEvents(events, ms) {
  const keys = events.filter((e) => e.type !== "delay");
  return keys.flatMap((event, i) => {
    const pause = ms > 0 && event.type === "key_down" && keys[i - 1]?.type === "key_up";
    return pause ? [{ type: "delay", ms }, event] : [event];
  });
}

export const macroMappings = (mappings, id) => mappings.filter((m) => m.action?.run_macro === id);
