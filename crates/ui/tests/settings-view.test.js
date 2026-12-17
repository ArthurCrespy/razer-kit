import assert from "node:assert/strict";
import { test } from "node:test";

import { state } from "../scripts/state.js";
import { mountSettings } from "../scripts/views/settings.js";

function open() {
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  globalThis.document = { activeElement: null };
  globalThis.window = {};
  mountSettings(root).destroy();
  return root.innerHTML;
}

test("the macOS permission has the name shown in System Settings", () => {
  state.set("appInfo", { os: "macos" });
  state.set("accessibilityGranted", false);
  assert.match(open(), /System &amp; App Protection Override[^]*Not granted[^]*data-action="open-accessibility"/);
  state.set("appInfo", { os: "linux" });
  assert.doesNotMatch(open(), /Protection Override/);
});
