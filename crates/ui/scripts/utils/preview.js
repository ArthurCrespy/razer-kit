/** Colours the keyboard preview and the profile strips from a `LightingEffect`. */

const STRIP_CELLS = 15;
const LAST_LED_COLUMN = 14;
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

/** Seconds of one cycle, from speed 1 (fast) to 4; breathing and spectrum match `animation.rs`. */
const CYCLE_SECONDS = {
  breathing: [2, 3.5, 6, 10],
  wave: [1.5, 3, 5, 9],
  spectrum: [4, 8, 14, 24],
  starlight: [1.5, 2.5, 4],
};
/** Reactive is previewed as someone typing "razer-kit" and Return: one cycle is one key press. */
const TYPED_KEYS = ["KeyR", "KeyA", "KeyZ", "KeyE", "KeyR", "Minus", "KeyK", "KeyI", "KeyT", "Enter"];
const PRESS_SECONDS = 0.45;
/** Presses skipped before typing again: longer than the slowest fade, so the deck goes dark. */
const PAUSE_PRESSES = 6;
const REACTIVE_FADE_PRESSES = [1, 2, 3.5, 5];
const RANDOM_HUE_STEP = 0.618034;
const STARLIGHT_DENSITY = 0.35;

const atSpeed = (table, speed) => table[Math.min(Math.max(1, speed), table.length) - 1];

const fract = (n) => n - Math.floor(n);

/** Repeatable pseudo-random number in [0, 1) for two integers. */
const noise = (a, b) => fract(Math.sin(a * 127.1 + b * 311.7 + 74.7) * 43758.5453);

const wheel = (turn) => `hsl(${Math.round(fract(turn) * 360)} 85% 62%)`;

/** `color` at `level` (0 to 1) over an unlit LED; null when it is off. */
function glow(color, level) {
  const percent = Math.round(level * 100);
  if (percent <= 0) return null;
  return percent >= 100 ? color : `color-mix(in srgb, ${color} ${percent}%, var(--led-off))`;
}

/** Cycles `lighting` plays per second, or 0 when it does not move. */
export function cyclesPerSecond(lighting) {
  if (lighting.type === "reactive") return 1 / PRESS_SECONDS;
  const table = CYCLE_SECONDS[lighting.type];
  return table ? 1 / atSpeed(table, lighting.speed) : 0;
}

function breathColor(l, cycles) {
  const breath = Math.floor(cycles);
  if (l.mode === "Random") return wheel(breath * RANDOM_HUE_STEP);
  return l.mode === "Dual" && breath % 2 === 1 ? rgb(l.r2, l.g2, l.b2) : mainColor(l);
}

const breathLevel = (cycles) => (1 - Math.cos(fract(cycles) * 2 * Math.PI)) / 2;

function reactiveLed(l, id, cycles) {
  const position = cycles % (TYPED_KEYS.length + PAUSE_PRESSES);
  const press = TYPED_KEYS.lastIndexOf(id, Math.floor(position));
  if (press < 0) return null;
  return glow(mainColor(l), 1 - (position - press) / atSpeed(REACTIVE_FADE_PRESSES, l.speed));
}

function starlightLed(l, index, cycles) {
  const own = cycles + noise(index, 1);
  const twinkle = Math.floor(own);
  if (noise(index, twinkle + 2) >= STARLIGHT_DENSITY) return null;
  const pick = noise(twinkle, index + 3);
  let color = mainColor(l);
  if (l.mode === "Random") color = wheel(pick);
  if (l.mode === "Dual" && pick >= 0.5) color = rgb(l.r2, l.g2, l.b2);
  return glow(color, Math.sin(fract(own) * Math.PI));
}

/** CSS colour of one layout key after `cycles` of the effect, or null when its LED is off. */
export function keyLed(lighting, key, index, cycles = 0) {
  switch (lighting.type) {
    case "static":
      return mainColor(lighting);
    case "breathing":
      return glow(breathColor(lighting, cycles), breathLevel(cycles));
    case "wave": {
      const position = (key.col + key.w / 2) / STRIP_CELLS;
      return wheel(lighting.direction === "RightToLeft" ? position + cycles : position - cycles);
    }
    case "spectrum":
      return wheel(cycles);
    case "reactive":
      return reactiveLed(lighting, key.id, cycles);
    case "starlight":
      return starlightLed(lighting, index, cycles);
    case "custom": {
      const led = lighting.keys.find((k) => k.row === key.led?.[0] && k.col === key.led?.[1]);
      return led ? rgb(led.r, led.g, led.b) : null;
    }
    default:
      return null;
  }
}

/** The halo follows the keys when they all share one moving colour. */
export const haloMoves = (lighting) => lighting.type === "breathing" || lighting.type === "spectrum";

/** CSS colour of the halo under the deck after `cycles`, or null without one. */
export function haloColor(lighting, cycles = 0) {
  switch (lighting.type) {
    case "wave":
      return "hsl(200 85% 62%)";
    case "spectrum":
      return wheel(cycles);
    case "breathing": {
      const percent = Math.round(breathLevel(cycles) * 100);
      return percent ? `color-mix(in srgb, ${breathColor(lighting, cycles)} ${percent}%, transparent)` : null;
    }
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
        return mainColor(lighting);
      case "spectrum":
        return "hsl(285 80% 68%)";
      default:
        return null;
    }
  });
}
