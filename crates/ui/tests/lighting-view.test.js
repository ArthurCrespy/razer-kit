import assert from "node:assert/strict";
import { test } from "node:test";

import { draft } from "../scripts/session.js";
import { mountLighting } from "../scripts/views/lighting.js";

function open(lighting) {
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  draft.load({ pid: 1, brightness: 200, lighting, custom_keys: [], key_mappings: [], macros: [] });
  mountLighting(root).destroy();
  return root.innerHTML;
}

test("the settings are hidden when the lighting is off", () => {
  globalThis.document = { activeElement: null };
  globalThis.window = { addEventListener() {}, removeEventListener() {} };
  globalThis.requestAnimationFrame = () => 0;
  globalThis.cancelAnimationFrame = () => {};

  assert.match(open({ type: "wave" }), /app-card-settings/);
  assert.doesNotMatch(open({ type: "none" }), /app-card-settings/);
});
