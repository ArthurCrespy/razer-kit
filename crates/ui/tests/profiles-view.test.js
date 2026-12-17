import assert from "node:assert/strict";
import { test } from "node:test";

import { icon } from "../scripts/icons.js";
import { state } from "../scripts/state.js";
import { mountProfiles } from "../scripts/views/profiles.js";
import { mountSettings } from "../scripts/views/settings.js";

const device = { pid: 1, lighting: { type: "wave" }, brightness: 255, key_mappings: [{}], macros: [] };

function open(profiles) {
  const root = {
    innerHTML: "",
    contains: () => true,
    addEventListener: (type, listener) => { if (type === "click") root.click = listener; },
    querySelector: () => null,
  };
  globalThis.document = { activeElement: { closest: () => null } };
  globalThis.window = { scrollX: 0, scrollY: 0 };
  state.set("profiles", profiles);
  state.set("activeProfileId", profiles[0]?.id ?? null);
  mountProfiles(root).destroy();
  return root;
}

test("a profile labels its effect and counts", () => {
  const card = (devices) => open([{ id: "a", name: "A", devices }]).innerHTML.split("</button>")
    .find((html) => html.includes('data-action="select"'));
  assert.match(card({ 1: device }), /Effect <b>Wave<\/b>[^]*Mappings <b>1<\/b>[^]*Macros <b>0<\/b>/);
  assert.match(card({}), /Effect none[^]*Mappings <b>0<\/b>/);
});

test("a device of a profile has the icon of its type", () => {
  state.set("knownDeviceStates", [{ pid: 1, device_type: "keyboard" }, { pid: 2, device_type: "mouse" }]);
  const { innerHTML } = open([{ id: "a", name: "A", devices: { 1: device, 2: { ...device, pid: 2 } } }]);
  const [, keyboard, mouse] = innerHTML.split('class="app-profile-device"');
  assert.ok(keyboard.includes(icon("keyboard", 20)));
  assert.ok(mouse.includes(icon("mouse", 20)));
  state.set("knownDeviceStates", []);
});

test("the file of a profile is revealed under the same name as the config folder", () => {
  const label = (html) => html.match(/data-action="reveal"[^>]*>([^<]+)</)[1];
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  const profiles = open([{ id: "a", name: "A", devices: {} }]).innerHTML;
  mountSettings(root).destroy();
  assert.equal(label(profiles), label(root.innerHTML));
});

test("the header exports every profile, when there is one", async () => {
  assert.match(open([]).innerHTML, /data-action="export-all"[^>]* disabled>/);
  const root = open([{ id: "a", name: "A", devices: {} }]);
  assert.doesNotMatch(root.innerHTML, /data-action="export-all"[^>]* disabled>/);
  const calls = [];
  window.__TAURI__ = { core: { invoke: async (command) => { calls.push(command); } } };
  root.click({ target: { closest: () => ({ dataset: { action: "export-all" } }) }, preventDefault() {} });
  await new Promise(setImmediate);
  assert.deepEqual(calls, ["export_all_profiles"]);
});
