/** Pure operations on macro events and on the macros of a device profile. */
import { keyLabel } from "./keys.js";

export const DEFAULT_DELAY_MS = 50;

export function eventText(event) {
  if (event.type === "delay") return { label: `${event.ms} ms`, sign: "", description: `Wait ${event.ms} ms`, aria: `Delay ${event.ms} ms` };
  const label = keyLabel(event.key);
  const down = event.type === "key_down";
  return {
    label,
    sign: down ? "↓" : "↑",
    description: `${label} key ${down ? "pressed" : "released"}`,
    aria: `${label} key ${down ? "down" : "up"}`,
  };
}

export const insertEvent = (events, index, event) => [...events.slice(0, index), event, ...events.slice(index)];

export const removeEvent = (events, index) => events.filter((_, i) => i !== index);

export function moveEvent(events, index, step) {
  const target = index + step;
  if (target < 0 || target >= events.length) return events;
  const moved = [...events];
  [moved[index], moved[target]] = [moved[target], moved[index]];
  return moved;
}

/** Mappings that run the macro `id`. */
export const macroMappings = (mappings, id) => mappings.filter((m) => m.action?.run_macro === id);
