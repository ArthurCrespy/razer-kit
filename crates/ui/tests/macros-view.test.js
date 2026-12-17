import assert from "node:assert/strict";
import { test } from "node:test";

import { draft } from "../scripts/session.js";
import { state } from "../scripts/state.js";
import { mountMacros } from "../scripts/views/macros.js";

function open(macros) {
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  globalThis.document = { activeElement: null };
  globalThis.window = { scrollX: 0, scrollY: 0 };
  state.set("selectedPid", 1);
  state.set("profiles", [{ id: "a", name: "A", devices: {} }]);
  state.set("activeProfileId", "a");
  draft.load({ pid: 1, key_mappings: [], macros, hypershift_key: null });
  mountMacros(root).destroy();
  return root.innerHTML;
}

const isDisabled = (html, action) => new RegExp(`data-action="${action}"[^>]* disabled>`).test(html);

test("the cards and tools follow what the macro holds", () => {
  const none = open([]);
  assert.match(none, /data-action="new"/);
  assert.doesNotMatch(none, /aria-label="(Selected event|Settings)"/);
  assert.ok(isDisabled(none, "record"));

  const empty = open([{ id: "m", name: "Empty", events: [] }]);
  assert.match(empty, /aria-label="Settings"/);
  assert.doesNotMatch(empty, /aria-label="(Sequence|Selected event)"/);
  assert.ok(!isDisabled(empty, "record") && isDisabled(empty, "test"));

  const filled = open([{ id: "m", name: "Wait", events: [{ type: "delay", ms: 50 }] }]);
  assert.match(filled, /aria-label="Sequence"/);
  assert.match(filled, /aria-label="Selected event"/);
  assert.ok(!isDisabled(filled, "test"));
});

test("the selected event shows its key", () => {
  const card = (type) => open([{ id: "m", name: "Copy", events: [{ type, key: "KeyC" }] }])
    .split('aria-label="Selected event"')[1].replace(/\s+/g, " ");
  assert.match(card("key_down"), /<span class="rk-keychip">C<\/span> <span>pressed</);
  assert.match(card("key_up"), /<span class="rk-keychip app-chip-plain">C<\/span> <span>released</);
});
