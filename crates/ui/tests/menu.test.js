import assert from "node:assert/strict";
import { test } from "node:test";

import { pickerHtml } from "../scripts/components/menu.js";

test("a picker announces its label, its value and its note, escaped", () => {
  const html = pickerHtml({ action: "pick", label: "Macro", text: "<Copy>", note: "not active" });
  assert.match(html, /aria-label="Macro: &lt;Copy&gt;, not active"/);
  assert.doesNotMatch(html, /<Copy>/);
  assert.match(pickerHtml({ action: "pick", label: "Hold", text: "Alt" }), /aria-label="Hold: Alt"/);
});
