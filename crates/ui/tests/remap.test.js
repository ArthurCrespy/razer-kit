import assert from "node:assert/strict";
import { test } from "node:test";

import { draft } from "../scripts/session.js";
import { state } from "../scripts/state.js";
import { mountRemap, openMapping } from "../scripts/views/remap.js";

const mapping = { source: "KeyA", action: "disable", layer: "standard" };

function open() {
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  const view = mountRemap(root);
  view.destroy();
  return root.innerHTML;
}

test("no key is selected on arrival, unless a macro leads to one", () => {
  globalThis.document = { activeElement: null };
  globalThis.window = { scrollX: 0, scrollY: 0 };
  state.set("selectedPid", 1);
  state.set("profiles", [{ id: "a", name: "A", devices: {} }]);
  state.set("activeProfileId", "a");
  draft.load({ pid: 1, key_mappings: [mapping], macros: [], hypershift_key: null });

  assert.match(open(), /Select a key/);
  openMapping("standard", "KeyA");
  assert.match(open(), /data-focus="mapping-KeyA" aria-pressed="true"/);
  assert.match(open(), /Select a key/);
});

test("the settings and the mappings are only shown when there are some", () => {
  const load = (key_mappings) => draft.load({ pid: 1, key_mappings, macros: [], hypershift_key: null });
  const openOn = (action) => {
    load(action ? [{ ...mapping, action }] : []);
    openMapping("standard", "KeyA");
    return open();
  };

  assert.match(openOn({ keystroke: "KeyB" }), /aria-label="Settings"[^]*aria-label="Mappings"/);
  assert.doesNotMatch(openOn("disable"), /aria-label="Settings"/);
  assert.doesNotMatch(openOn(null), /aria-label="(Settings|Mappings)"/);
});
