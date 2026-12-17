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
