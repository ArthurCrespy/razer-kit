import assert from "node:assert/strict";
import { test } from "node:test";

import { setHtml } from "../scripts/utils/dom.js";

test("replacing the content keeps the page scroll", () => {
  globalThis.document = { activeElement: null };
  globalThis.window = {
    scrollX: 0,
    scrollY: 238,
    scrollTo(x, y) { Object.assign(this, { scrollX: x, scrollY: y }); },
  };
  const root = {
    contains: () => false,
    set innerHTML(_html) { window.scrollY = 0; },
  };
  setHtml(root, "<p></p>");
  assert.equal(window.scrollY, 238);
});
