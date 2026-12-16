/** Colours the keyboard preview and the profile strips from a `LightingEffect`. */

const STRIP_CELLS = 15;
const LAST_LED_COLUMN = 14;
const STARLIGHT_KEYS = new Set([2, 9, 17, 23, 31, 38, 44, 52, 57]);
const REACTIVE_KEYS = new Set(["KeyW", "KeyA", "KeyS", "KeyD"]);
const REACTIVE_CELLS = new Set([2, 3, 4]);

const rgb = (r, g, b) => `rgb(${r} ${g} ${b})`;

const hue = (ratio) => `hsl(${Math.round(ratio * 320)} 85% 62%)`;

const waveHue = (ratio, direction) => hue(direction === "RightToLeft" ? 1 - ratio : ratio);

function mainColor(l) {
  if (l.r != null) return rgb(l.r, l.g, l.b);
  return l.mode === "Random" ? null : rgb(l.r1, l.g1, l.b1);
}

function sequenceColor(l, index, ratio) {
  if (l.mode === "Random") return hue(ratio);
  if (l.mode === "Dual" && index % 2 === 1) return rgb(l.r2, l.g2, l.b2);
  return mainColor(l);
}

/** CSS colour of one layout key, or null when its LED is off. */
export function keyLed(lighting, key, index, units = STRIP_CELLS) {
  const ratio = (key.col + key.w / 2) / units;
  switch (lighting.type) {
    case "static":
      return mainColor(lighting);
    case "breathing":
      return sequenceColor(lighting, index, ratio);
    case "wave":
      return waveHue(ratio, lighting.direction);
    case "spectrum":
      return "hsl(285 80% 68%)";
    case "reactive":
      return REACTIVE_KEYS.has(key.id) ? mainColor(lighting) : null;
    case "starlight":
      return STARLIGHT_KEYS.has(index) ? sequenceColor(lighting, index, ratio) : null;
    case "custom": {
      const led = lighting.keys.find((k) => k.row === key.led?.[0] && k.col === key.led?.[1]);
      return led ? rgb(led.r, led.g, led.b) : null;
    }
    default:
      return null;
  }
}

/** CSS colour of the halo under the deck, or null when lighting is off. */
export function haloColor(lighting) {
  switch (lighting.type) {
    case "wave":
      return "hsl(200 85% 62%)";
    case "spectrum":
      return "hsl(285 80% 68%)";
    case "custom":
      return lighting.keys.length ? rgb(lighting.keys[0].r, lighting.keys[0].g, lighting.keys[0].b) : null;
    case "none":
      return null;
    default:
      return mainColor(lighting) ?? "hsl(200 85% 62%)";
  }
}

/**
 * The 15 cells of a profile's LED strip, one per unit of keyboard width; null
 * marks an unlit cell. LED columns start at 1, and the last one is under
 * Backspace, which is two units wide.
 */
export function ledStrip(lighting) {
  return Array.from({ length: STRIP_CELLS }, (_, i) => {
    const ratio = (i + 0.5) / STRIP_CELLS;
    switch (lighting?.type) {
      case "wave":
        return waveHue(ratio, lighting.direction);
      case "reactive":
        return REACTIVE_CELLS.has(i) ? mainColor(lighting) : null;
      case "starlight":
        return i % 4 === 1 ? sequenceColor(lighting, i, ratio) : null;
      case "breathing":
        return sequenceColor(lighting, i, ratio);
      case "custom": {
        const column = Math.min(i + 1, LAST_LED_COLUMN);
        const led = lighting.keys.find((k) => k.col === column);
        return led ? rgb(led.r, led.g, led.b) : null;
      }
      case "static":
      case "spectrum":
        return keyLed(lighting, { id: "", col: i, w: 1 }, i);
      default:
        return null;
    }
  });
}
