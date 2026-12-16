import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";

import { draftButtonsHtml, editorActions } from "../scripts/components/page-header.js";
import { draft, editBrightness, editLighting, reloadDraft, saveToDevice } from "../scripts/session.js";
import { state } from "../scripts/state.js";

const PID = 1;
const stored = { pid: PID, brightness: 200, lighting: { type: "wave" }, key_mappings: [], macros: [] };

const isDisabled = (action) =>
  new RegExp(`data-action="${action}"[^>]* disabled>`).test(draftButtonsHtml());

const settle = () => new Promise((resolve) => setImmediate(resolve));

let sent;

beforeEach(async () => {
  await settle();
  sent = [];
  globalThis.window = { __TAURI__: { core: { invoke: async (cmd, args) => { sent.push([cmd, args]); } } } };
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
