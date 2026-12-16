/**
 * Conversions between the lighting panel's draft and the backend
 * `LightingEffect` JSON shape (serde internally tagged on `type`), plus the
 * default `DeviceProfile` used when enrolling a device in a profile.
 */

const MODE_NAMES = { 1: "Single", 2: "Dual", 3: "Random" };
const MODE_IDS = { Single: 1, Dual: 2, Random: 3 };
const DIRECTION_NAMES = { 1: "LeftToRight", 2: "RightToLeft" };
const DIRECTION_IDS = { LeftToRight: 1, RightToLeft: 2 };

export const DEFAULT_LIGHTING = Object.freeze({ type: "spectrum" });

/** Build a backend `LightingEffect` from a lighting-panel draft. */
export function draftToLighting(d) {
  const [r, g, b] = d.color1;
  const [r2, g2, b2] = d.color2;
  const mode = MODE_NAMES[d.colorMode] ?? "Single";
  const speed = Math.max(1, d.speed | 0);
  switch (d.effect) {
    case "static":
      return { type: "static", r, g, b };
    case "breathing":
      return { type: "breathing", mode, r1: r, g1: g, b1: b, r2, g2, b2 };
    case "wave":
      return { type: "wave", direction: DIRECTION_NAMES[d.direction] ?? "LeftToRight", speed };
    case "reactive":
      return { type: "reactive", speed, r, g, b };
    case "starlight":
      return { type: "starlight", mode, speed, r1: r, g1: g, b1: b, r2, g2, b2 };
    case "none":
      return { type: "none" };
    default:
      return { ...DEFAULT_LIGHTING };
  }
}

/** Partial draft fields described by a backend `LightingEffect`, or null. */
export function lightingToDraft(l) {
  if (!l || typeof l.type !== "string") return null;
  const out = { effect: l.type };
  if (l.r != null) out.color1 = [l.r, l.g, l.b];
  if (l.r1 != null) out.color1 = [l.r1, l.g1, l.b1];
  if (l.r2 != null) out.color2 = [l.r2, l.g2, l.b2];
  if (l.mode != null) out.colorMode = MODE_IDS[l.mode] ?? 1;
  if (l.speed != null) out.speed = l.speed;
  if (l.direction != null) out.direction = DIRECTION_IDS[l.direction] ?? 1;
  return out;
}

/**
 * Default `DeviceProfile` for `pid`, seeded from its last known device state
 * (a `DeviceStateDto`) when available.
 */
export function defaultDeviceProfile(pid, ds = null) {
  const [dpiX, dpiY] = ds?.last_dpi ?? [null, null];
  return {
    pid,
    lighting: ds?.last_lighting ?? { ...DEFAULT_LIGHTING },
    brightness: ds?.last_brightness ?? 255,
    dpi_x: dpiX,
    dpi_y: dpiY,
    poll_rate: ds?.last_poll_rate ?? null,
    key_mappings: [],
    macros: [],
  };
}

/** RFC 4122 v4 id; the backend rejects ids that are not UUIDs. */
export function newId() {
  if (crypto.randomUUID) return crypto.randomUUID();
  const b = crypto.getRandomValues(new Uint8Array(16));
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}
