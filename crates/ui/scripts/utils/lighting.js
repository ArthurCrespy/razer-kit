/**
 * Conversions between the lighting controls and the backend `LightingEffect`
 * JSON shape (serde internally tagged on `type`), plus the default
 * `DeviceProfile` used when enrolling a device in a profile.
 */

export const EFFECTS = [
  { id: "static", label: "Static", color: true },
  { id: "breathing", label: "Breathing", color: true, colorMode: true, speeds: 4 },
  { id: "wave", label: "Wave", direction: true, speeds: 4 },
  { id: "spectrum", label: "Spectrum", speeds: 4 },
  { id: "reactive", label: "Reactive", color: true, speeds: 4 },
  { id: "starlight", label: "Starlight", color: true, colorMode: true, speeds: 3 },
  { id: "custom", label: "Custom", color: true, paint: true },
  { id: "none", label: "Off" },
];

export const SWATCHES = [
  { name: "Blue", rgb: [61, 139, 255] },
  { name: "Mint", rgb: [61, 220, 151] },
  { name: "Amber", rgb: [255, 176, 32] },
  { name: "Coral", rgb: [255, 90, 95] },
  { name: "Violet", rgb: [180, 108, 255] },
  { name: "White", rgb: [242, 242, 242] },
];

export const DEFAULT_LIGHTING = Object.freeze({ type: "spectrum", speed: 2 });

const MIN_BRIGHTNESS = 10;

export const effectById = (id) => EFFECTS.find((e) => e.id === id) ?? EFFECTS[0];

export const defaultControls = () => ({
  effect: "spectrum",
  color1: [61, 139, 255],
  color2: [180, 108, 255],
  colorMode: "Single",
  speed: 2,
  direction: "LeftToRight",
  keys: [],
});

/** Build a backend `LightingEffect` from the lighting controls. */
export function controlsToLighting(c) {
  const [r, g, b] = c.color1;
  const [r2, g2, b2] = c.color2;
  const speed = Math.min(Math.max(1, c.speed), effectById(c.effect).speeds ?? c.speed);
  switch (c.effect) {
    case "static":
      return { type: "static", r, g, b };
    case "breathing":
      return { type: "breathing", mode: c.colorMode, speed, r1: r, g1: g, b1: b, r2, g2, b2 };
    case "wave":
      return { type: "wave", direction: c.direction, speed };
    case "reactive":
      return { type: "reactive", speed, r, g, b };
    case "starlight":
      return { type: "starlight", mode: c.colorMode, speed, r1: r, g1: g, b1: b, r2, g2, b2 };
    case "custom":
      return { type: "custom", keys: c.keys };
    case "none":
      return { type: "none" };
    default:
      return { type: "spectrum", speed };
  }
}

/** Controls fields described by a backend `LightingEffect`. */
export function lightingToControls(l) {
  if (!l || typeof l.type !== "string") return {};
  const out = { effect: l.type };
  if (l.r != null) out.color1 = [l.r, l.g, l.b];
  if (l.r1 != null) out.color1 = [l.r1, l.g1, l.b1];
  if (l.r2 != null) out.color2 = [l.r2, l.g2, l.b2];
  if (l.mode != null) out.colorMode = l.mode;
  if (l.speed != null) out.speed = l.speed;
  if (l.direction != null) out.direction = l.direction;
  if (l.keys != null) out.keys = l.keys;
  return out;
}

/** `DeviceProfile` fields to change for a new effect: the painted keys of a custom one are never lost. */
export function lightingPatch(profile, lighting) {
  if (lighting.type === "custom") return { lighting, custom_keys: [] };
  const { lighting: previous, custom_keys: kept = [] } = profile;
  return { lighting, custom_keys: previous.type === "custom" ? previous.keys : kept };
}

/** Controls of a `DeviceProfile`, its painted keys included whatever its effect. */
export const profileToControls = (profile) =>
  ({ ...defaultControls(), keys: profile?.custom_keys ?? [], ...lightingToControls(profile?.lighting) });

/** The device counts speed from 1 (fast) up to 3 or 4 (slow); the slider goes the other way. */
export const speedToSlider = (speed, speeds) => speeds + 1 - Math.min(speed, speeds);
export const sliderToSpeed = (value, speeds) => speeds + 1 - value;

export const levelToPercent = (level) => Math.max(MIN_BRIGHTNESS, Math.round((level / 255) * 100));
export const percentToLevel = (percent) => Math.round((percent / 100) * 255);

export const rgbToHex = (rgb) =>
  `#${rgb.map((n) => n.toString(16).padStart(2, "0")).join("")}`.toUpperCase();

/** Name of the preset swatch matching `rgb`, or null for a custom colour. */
export const swatchName = (rgb) =>
  SWATCHES.find((swatch) => rgbToHex(swatch.rgb) === rgbToHex(rgb))?.name ?? null;

export function hexToRgb(hex) {
  const match = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!match) return null;
  const n = parseInt(match[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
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
    custom_keys: [],
    brightness: ds?.last_brightness ?? 255,
    dpi_x: dpiX,
    dpi_y: dpiY,
    poll_rate: ds?.last_poll_rate ?? null,
    key_mappings: [],
    hypershift_key: null,
    macros: [],
  };
}
