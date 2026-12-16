import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { hsvToRgb, rgbToHsv } from "../scripts/components/color-picker.js";
import {
  controlsToLighting, defaultControls, defaultDeviceProfile, EFFECTS, hexToRgb, levelToPercent,
  lightingToControls, percentToLevel, rgbToHex, sliderToSpeed, speedToSlider,
  SWATCHES, swatchName,
} from "../scripts/utils/lighting.js";
import { cyclesPerSecond, haloColor, keyLed, ledStrip } from "../scripts/utils/preview.js";
import { paintKey } from "../scripts/views/lighting.js";

test("every effect survives a round trip through the controls", () => {
  const keys = [{ row: 0, col: 1, r: 1, g: 2, b: 3 }];
  for (const { id } of EFFECTS) {
    const lighting = controlsToLighting({ ...defaultControls(), effect: id, colorMode: "Dual", speed: 3, keys });
    assert.equal(lighting.type, id);
    assert.deepEqual(controlsToLighting({ ...defaultControls(), ...lightingToControls(lighting) }), lighting);
  }
});

test("speed is limited to what the effect supports and the slider is fast to the right", () => {
  const starlight = controlsToLighting({ ...defaultControls(), effect: "starlight", speed: 4 });
  assert.equal(starlight.speed, 3);
  assert.equal(speedToSlider(1, 4), 4);
  for (const speed of [1, 2, 3, 4]) assert.equal(sliderToSpeed(speedToSlider(speed, 4), 4), speed);
});

test("every animated effect has a speed, the fixed ones have none", () => {
  const withSpeed = EFFECTS.filter((e) => e.speeds).map((e) => e.id);
  assert.deepEqual(withSpeed, ["breathing", "wave", "spectrum", "reactive", "starlight"]);
  for (const { id, speeds } of EFFECTS) {
    const { speed } = controlsToLighting({ ...defaultControls(), effect: id, speed: 3 });
    assert.equal(speed, speeds ? 3 : undefined, id);
  }
});

test("brightness is shown in percent, never below 10", () => {
  assert.equal(levelToPercent(255), 100);
  assert.equal(levelToPercent(0), 10);
  for (let percent = 10; percent <= 100; percent++) assert.equal(levelToPercent(percentToLevel(percent)), percent);
});

test("hex colours", () => {
  assert.equal(rgbToHex([61, 139, 255]), "#3D8BFF");
  assert.deepEqual(hexToRgb("3d8bff"), [61, 139, 255]);
  assert.equal(hexToRgb("#12"), null);
  assert.deepEqual(hsvToRgb(...rgbToHsv(61, 139, 255)), [61, 139, 255]);
});

test("a colour is either one preset swatch or a custom one", () => {
  for (const { name, rgb } of SWATCHES) {
    assert.equal(swatchName(rgb), name);
    assert.equal(swatchName([rgb[0] ^ 1, rgb[1], rgb[2]]), null);
  }
});

test("painting replaces, adds and clears one key", () => {
  const red = paintKey([], [0, 1], [255, 0, 0]);
  const blue = paintKey(red, [0, 1], [0, 0, 255]);
  assert.deepEqual(blue, [{ row: 0, col: 1, r: 0, g: 0, b: 255 }]);
  assert.equal(paintKey(blue, [2, 3], [1, 1, 1]).length, 2);
  assert.deepEqual(paintKey(blue, [0, 1], null), []);
});

test("a custom effect lights only its keys", () => {
  const lighting = { type: "custom", keys: [{ row: 0, col: 1, r: 255, g: 0, b: 0 }] };
  assert.equal(keyLed(lighting, { id: "Escape", col: 0, w: 1, led: [0, 1] }, 0), "rgb(255 0 0)");
  assert.equal(keyLed(lighting, { id: "Digit1", col: 1, w: 1, led: [0, 2] }, 1), null);
});

const readLayout = (name) =>
  JSON.parse(readFileSync(new URL(`../public/layouts/${name}.json`, import.meta.url), "utf8")).keys;
const deckAt = (lighting, cycles, keys = readLayout("us-ansi-60")) =>
  keys.map((key, i) => keyLed(lighting, key, i, cycles));
const effectWith = (patch) => controlsToLighting({ ...defaultControls(), color1: [1, 2, 3], color2: [4, 5, 6], ...patch });

test("the preview plays every effect with a speed, faster to the right of the slider", () => {
  for (const { id, speeds } of EFFECTS) {
    const rate = (speed) => cyclesPerSecond(effectWith({ effect: id, speed }));
    if (!speeds) assert.equal(rate(1), 0, id);
    else if (id !== "reactive") assert.ok(rate(1) > rate(speeds), id);
    if (speeds) assert.notDeepEqual(deckAt(effectWith({ effect: id }), 0.3), deckAt(effectWith({ effect: id }), 4.8), id);
  }
});

test("breathing lights the whole deck, one colour per breath", () => {
  const dual = effectWith({ effect: "breathing", colorMode: "Dual" });
  assert.deepEqual(new Set(deckAt(dual, 0)), new Set([null]));
  assert.deepEqual(new Set(deckAt(dual, 0.5)), new Set(["rgb(1 2 3)"]));
  assert.deepEqual(new Set(deckAt(dual, 1.5)), new Set(["rgb(4 5 6)"]));
});

test("the wave moves in its direction", () => {
  const key = (col) => ({ id: "", col, w: 1 });
  const wave = (direction) => effectWith({ effect: "wave", direction });
  const step = 1 / 15;
  assert.equal(keyLed(wave("LeftToRight"), key(5), 0, step), keyLed(wave("LeftToRight"), key(4), 0, 0));
  assert.equal(keyLed(wave("RightToLeft"), key(4), 0, step), keyLed(wave("RightToLeft"), key(5), 0, 0));
});

test("reactive types razer-kit and Return, goes dark, then starts again", () => {
  const text = [..."RAZER-KIT", "Enter"];
  for (const name of ["us-ansi-60", "iso-60"]) {
    const keys = readLayout(name);
    for (const speed of [1, 2, 3, 4]) {
      const deck = (cycles) => deckAt(effectWith({ effect: "reactive", speed }), cycles, keys);
      const pressed = (press) => keys[deck(press).indexOf("rgb(1 2 3)")]?.label;
      assert.deepEqual(text.map((_, press) => pressed(press)), text, name);
      let press = text.length;
      while (press < 100 && deck(press).some(Boolean)) press++;
      while (press < 100 && !pressed(press)) press++;
      assert.deepEqual(text.map((_, i) => pressed(press + i)), text, `${name} again`);
    }
  }
});

test("reactive fades longer when slow", () => {
  const lit = (speed) => deckAt(effectWith({ effect: "reactive", speed }), 4.5).filter(Boolean).length;
  assert.ok(lit(4) > lit(1));
});

test("starlight lights some keys, never all of them", () => {
  for (const colorMode of ["Single", "Dual", "Random"]) {
    const deck = deckAt(effectWith({ effect: "starlight", colorMode }), 7.5);
    assert.ok(deck.some(Boolean) && !deck.every(Boolean), colorMode);
  }
});

test("the halo is off when no key is lit", () => {
  assert.equal(haloColor({ type: "none" }), null);
  assert.equal(haloColor({ type: "custom", keys: [] }), null);
  assert.equal(haloColor({ type: "static", r: 1, g: 2, b: 3 }), "rgb(1 2 3)");
});

test("led strips have 15 cells, unlit without lighting", () => {
  for (const { id } of EFFECTS) {
    assert.equal(ledStrip(controlsToLighting({ ...defaultControls(), effect: id })).length, 15);
  }
  assert.deepEqual(new Set(ledStrip(undefined)), new Set([null]));
});

test("the strip of a fully painted keyboard has no unlit cell", () => {
  for (const name of ["us-ansi-60", "iso-60"]) {
    const layout = JSON.parse(readFileSync(new URL(`../public/layouts/${name}.json`, import.meta.url), "utf8"));
    const keys = layout.keys.reduce((painted, key) => paintKey(painted, key.led, [1, 2, 3]), []);
    assert.deepEqual(new Set(ledStrip({ type: "custom", keys })), new Set(["rgb(1 2 3)"]), name);
  }
});

test("the strip follows the keyboard from left to right", () => {
  const lit = (col) => ledStrip({ type: "custom", keys: [{ row: 0, col, r: 1, g: 2, b: 3 }] })
    .flatMap((color, cell) => (color ? [cell] : []));
  assert.deepEqual(lit(1), [0]);
  assert.deepEqual(lit(2), [1]);
  assert.deepEqual(lit(14), [13, 14]);
});

test("a new device profile starts from the last known state", () => {
  const profile = defaultDeviceProfile(599, {
    last_lighting: { type: "none" }, last_brightness: 12, last_dpi: [800, 900], last_poll_rate: 1,
  });
  assert.deepEqual([profile.lighting, profile.brightness, profile.dpi_x, profile.dpi_y], [{ type: "none" }, 12, 800, 900]);
  assert.equal(profile.hypershift_key, null);
  assert.deepEqual(defaultDeviceProfile(599).lighting, { type: "spectrum", speed: 2 });
});
