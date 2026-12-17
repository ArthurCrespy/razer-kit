import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";

import { draftButtonsHtml, editorActions, remapErrorHtml } from "../scripts/components/page-header.js";
import {
  draft, editBrightness, editLighting, editRemap, followBrightnessKeys, isKeyboard, listedPids, reloadDraft, removeDevice,
  saveToDevice, unreachableKeys,
} from "../scripts/session.js";
import { state } from "../scripts/state.js";
import { controlsToLighting, profileToControls } from "../scripts/utils/lighting.js";

const PID = 1;
const stored = { pid: PID, brightness: 200, lighting: { type: "wave" }, custom_keys: [], key_mappings: [], macros: [] };

const isDisabled = (action) =>
  new RegExp(`data-action="${action}"[^>]* disabled>`).test(draftButtonsHtml());

const settle = () => new Promise((resolve) => setImmediate(resolve));

let sent;
let keyboardLevel;
let remapError;

beforeEach(async () => {
  await settle();
  sent = [];
  keyboardLevel = null;
  remapError = null;
  const invoke = async (cmd, args) => {
    // Read after each change of the mappings
    if (cmd === "get_remap_error") return remapError;
    sent.push([cmd, args]);
    if (cmd === "read_brightness_change") return keyboardLevel;
    return cmd === "get_profiles" ? [...state.get("profiles")] : null;
  };
  globalThis.window = { __TAURI__: { core: { invoke } } };
  state.set("connectedDevices", [{ product_id: PID }]);
  state.set("selectedPid", PID);
  state.set("profiles", [{ id: "a", name: "A", devices: { [PID]: stored } }, { id: "b", name: "B", devices: { [PID]: stored } }]);
  state.set("activeProfileId", "a");
  state.set("editingProfileId", null);
  reloadDraft();
});

test("Discard comes before Save and is only enabled with unsaved edits", () => {
  const html = draftButtonsHtml();
  assert.ok(html.indexOf('data-action="discard"') < html.indexOf('data-action="save"'));
  assert.equal(isDisabled("discard"), true);
  editBrightness(10);
  assert.equal(isDisabled("discard"), false);
  editorActions.discard();
  assert.equal(isDisabled("discard"), true);
});

test("Discard restores the stored profile on the keyboard", async () => {
  editLighting({ type: "none" });
  editBrightness(10);
  await settle();
  assert.equal(sent.length, 2);
  sent.length = 0;
  editorActions.discard();
  await settle();
  assert.deepEqual(draft.get(), stored);
  assert.deepEqual(sent, [
    ["set_lighting", { pid: PID, lighting: stored.lighting, persistent: false }],
    ["set_brightness", { pid: PID, level: stored.brightness, persistent: false }],
    ["preview_remap", { pid: PID, keyMappings: [], macros: [], hypershiftKey: null }],
  ]);
});

test("Discard leaves the keyboard alone when the edited profile is not active", async () => {
  state.set("editingProfileId", "b");
  reloadDraft();
  editBrightness(10);
  editorActions.discard();
  await settle();
  assert.deepEqual(draft.get(), stored);
  assert.deepEqual(sent, []);
});

test("edits reach the keyboard during the gesture, the last one included", async () => {
  for (const level of [10, 20, 30, 40]) editBrightness(level);
  assert.deepEqual(sent.map(([, args]) => args.level), [10]);
  await settle();
  assert.deepEqual(sent.map(([, args]) => args.level), [10, 40]);
});

test("saving waits for the preview being sent and drops the waiting one", async () => {
  editBrightness(10);
  editBrightness(20);
  await saveToDevice();
  assert.deepEqual(sent.map(([cmd]) => cmd), ["set_brightness", "save_profile", "get_profiles", "apply_profile"]);
  assert.equal(sent[1][1].profile.devices[PID].brightness, 20);
});

test("the painted keys stay in the saved profile whatever the effect", async () => {
  const custom = { type: "custom", keys: [{ row: 0, col: 1, r: 1, g: 2, b: 3 }] };
  const pick = (effect) => editLighting(controlsToLighting({ ...profileToControls(draft.get()), effect }));
  editLighting(custom);
  pick("static");
  pick("none");
  await saveToDevice();
  const saved = sent.find(([cmd]) => cmd === "save_profile")[1].profile.devices[PID];
  assert.deepEqual([saved.lighting, saved.custom_keys], [{ type: "none" }, custom.keys]);
  pick("custom");
  assert.deepEqual([draft.get().lighting, draft.get().custom_keys], [custom, []]);
});

const mapping = { source: "KeyA", action: "disable", layer: "standard" };

test("a mapping runs before it is saved, and Discard removes it", async () => {
  editRemap({ key_mappings: [mapping] });
  await settle();
  assert.deepEqual(sent, [["preview_remap", { pid: PID, keyMappings: [mapping], macros: [], hypershiftKey: null }]]);
  editorActions.discard();
  await settle();
  assert.deepEqual(sent.at(-1), ["preview_remap", { pid: PID, keyMappings: [], macros: [], hypershiftKey: null }]);
});

test("mappings that cannot run say why until they do", async () => {
  remapError = "no <access>";
  editRemap({ key_mappings: [mapping] });
  await settle();
  assert.match(remapErrorHtml(), /no &lt;access&gt;/);
  remapError = null;
  await saveToDevice();
  assert.equal(remapErrorHtml(), "");
});

test("a mapping of a profile that is not active does not run", async () => {
  state.set("editingProfileId", "b");
  reloadDraft();
  editRemap({ key_mappings: [mapping] });
  await settle();
  assert.deepEqual(sent, []);
});

test("the unplugged devices of the active profile stay listed, after the connected ones", () => {
  state.set("connectedDevices", [{ product_id: 3 }]);
  state.set("profiles", [{ id: "a", devices: { 1: stored, 3: stored } }, { id: "b", devices: { 4: stored } }]);
  state.set("selectedPid", null);
  assert.deepEqual(listedPids(), [3, 1]);
  state.set("selectedPid", 4);
  assert.deepEqual(listedPids(), [3, 1, 4]);
});

test("removing the device being edited drops its edits and selects a connected one", async () => {
  state.set("connectedDevices", [{ product_id: 3 }]);
  state.set("knownDeviceStates", [{ pid: PID }, { pid: 3 }]);
  editBrightness(10);
  await removeDevice(PID);
  assert.deepEqual(sent[0], ["delete_device", { pid: PID }]);
  assert.deepEqual(state.get("knownDeviceStates"), [{ pid: 3 }]);
  assert.deepEqual([state.get("selectedPid"), draft.get().pid, draft.isDirty()], [3, 3, false]);
  state.set("knownDeviceStates", []);
});

test("an unplugged mouse is still a mouse", () => {
  state.set("connectedDevices", []);
  state.set("knownDeviceStates", [{ pid: PID, device_type: "keyboard" }, { pid: 2, device_type: "mouse" }]);
  assert.deepEqual([PID, 2].map(isKeyboard), [true, false]);
  state.set("knownDeviceStates", []);
});

test("the keys handled by the firmware depend on the device", () => {
  state.set("knownDeviceStates", [{ pid: PID, firmware_keys: ["Function"] }, { pid: 2, firmware_keys: [] }]);
  assert.deepEqual([PID, 2, 3].map(unreachableKeys), [["Function"], [], []]);
  state.set("knownDeviceStates", []);
});

test("Menu can only be remapped where its presses are seen", () => {
  state.set("appInfo", { os: "macos" });
  assert.equal(unreachableKeys(PID).includes("ContextMenu"), false);
  state.set("appInfo", { os: "linux" });
  assert.equal(unreachableKeys(PID).includes("ContextMenu"), true);
});

test("leaving Custom and coming back is not an edit", () => {
  const custom = { type: "custom", keys: [{ row: 0, col: 1, r: 1, g: 2, b: 3 }] };
  draft.load({ ...stored, lighting: custom });
  editLighting({ type: "none" });
  assert.equal(draft.isDirty(), true);
  editLighting(custom);
  assert.equal(draft.isDirty(), false);
});

test("the brightness keys make an unsaved edit that is not sent back", async () => {
  await followBrightnessKeys();
  assert.equal(draft.isDirty(), false);
  keyboardLevel = 128;
  await followBrightnessKeys();
  await settle();
  assert.deepEqual([draft.get().brightness, draft.isDirty()], [128, true]);
  assert.ok(sent.every(([cmd]) => cmd === "read_brightness_change"));
  editorActions.discard();
  assert.equal(sent.find(([cmd]) => cmd === "set_brightness")[1].level, stored.brightness);
});

test("a slider moved during the read wins over the brightness keys", async () => {
  keyboardLevel = 128;
  const read = followBrightnessKeys();
  editBrightness(50);
  await read;
  assert.equal(draft.get().brightness, 50);
});

test("the brightness is not read for a profile that is not active", async () => {
  state.set("editingProfileId", "b");
  await followBrightnessKeys();
  assert.deepEqual(sent, []);
});
