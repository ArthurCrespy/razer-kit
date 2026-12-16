import assert from "node:assert/strict";
import { afterEach, beforeEach, mock, test } from "node:test";

import { draftButtonsHtml, editorActions } from "../scripts/components/page-header.js";
import { draft, editBrightness, editLighting, reloadDraft } from "../scripts/session.js";
import { state } from "../scripts/state.js";

const PID = 1;
const stored = { pid: PID, brightness: 200, lighting: { type: "wave" }, key_mappings: [], macros: [] };

const isDisabled = (action) =>
  new RegExp(`data-action="${action}"[^>]* disabled>`).test(draftButtonsHtml());

let sent;

beforeEach(() => {
  mock.timers.enable({ apis: ["setTimeout"] });
  sent = [];
  globalThis.window = { __TAURI__: { core: { invoke: async (cmd, args) => { sent.push([cmd, args]); } } } };
  state.set("connectedDevices", [{ product_id: PID }]);
  state.set("selectedPid", PID);
  state.set("profiles", [{ id: "a", name: "A", devices: { [PID]: stored } }, { id: "b", name: "B", devices: { [PID]: stored } }]);
  state.set("activeProfileId", "a");
  state.set("editingProfileId", null);
  reloadDraft();
});

afterEach(() => {
  reloadDraft();
  mock.timers.reset();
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

test("Discard restores the stored profile on the keyboard", () => {
  editLighting({ type: "none" });
  editBrightness(10);
  mock.timers.tick(50);
  assert.equal(sent.length, 2);
  sent.length = 0;
  editorActions.discard();
  mock.timers.tick(50);
  assert.deepEqual(draft.get(), stored);
  assert.deepEqual(sent, [
    ["set_lighting", { pid: PID, lighting: stored.lighting, persistent: false }],
    ["set_brightness", { pid: PID, level: stored.brightness, persistent: false }],
  ]);
});

test("Discard leaves the keyboard alone when the edited profile is not active", () => {
  state.set("editingProfileId", "b");
  reloadDraft();
  editBrightness(10);
  editorActions.discard();
  mock.timers.tick(50);
  assert.deepEqual(draft.get(), stored);
  assert.deepEqual(sent, []);
});
