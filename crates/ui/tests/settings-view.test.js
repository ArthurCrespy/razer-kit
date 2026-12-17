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

test("a known device shows its serial number and its version when they were read", () => {
  state.set("knownDeviceStates", [{ pid: 1, name: "Razer Keys", serial: "PM<1>", firmware: "1.2", last_seen: "" }]);
  assert.match(open(), /Keys <span class="app-path">PM&lt;1&gt; v1\.2<\/span>/);
  state.set("knownDeviceStates", [{ pid: 1, name: "Razer Keys", serial: null, firmware: null, last_seen: "" }]);
  assert.match(open(), /Keys <span class="app-path"><\/span>/);
});

test("only an unplugged device can be deleted", () => {
  state.set("knownDeviceStates", [1, 2].map((pid) => ({ pid, name: `Keys ${pid}`, last_seen: "" })));
  state.set("connectedDevices", [{ product_id: 1, name: "Keys 1" }]);
  const html = open();
  assert.match(html, /aria-label="Delete Keys 1" disabled>/);
  assert.match(html, /aria-label="Delete Keys 2">/);
});

test("statuses are badges whose colour follows the state", () => {
  state.set("knownDeviceStates", [1, 2].map((pid) => ({ pid, name: `Keys ${pid}`, last_seen: "" })));
  state.set("connectedDevices", [{ product_id: 1, name: "Keys 1" }]);
  state.set("appInfo", { os: "macos" });
  const badge = (kind, text) => new RegExp(`class="rk-badge ${kind}"><span[^>]*></span>${text}`);
  state.set("accessibilityGranted", false);
  const html = open();
  assert.match(html, badge("rk-badge-success", "Connected"));
  assert.match(html, badge("app-badge-neutral", "Last seen "));
  assert.match(html, badge("app-badge-warning", "Not granted"));
  state.set("accessibilityGranted", true);
  assert.match(open(), badge("rk-badge-success", "Granted"));
});

test("the macOS permission has the name shown in System Settings", () => {
  state.set("appInfo", { os: "macos" });
  state.set("accessibilityGranted", false);
  assert.match(open(), /System &amp; App Protection Override[^]*Not granted[^]*data-action="open-accessibility"/);
  state.set("appInfo", { os: "linux" });
  assert.doesNotMatch(open(), /Protection Override/);
});
