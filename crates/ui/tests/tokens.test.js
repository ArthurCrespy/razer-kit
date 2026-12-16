import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { tokensToCss } from "../tools/generate-tokens.mjs";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("tokens.css is up to date with tokens.json", () => {
  assert.equal(read("../styles/tokens.css"), tokensToCss(JSON.parse(read("../design/tokens.json"))));
});

test("every custom property used by the stylesheets is defined", () => {
  const css = read("../styles/tokens.css") + read("../styles/rk.css") + read("../styles/app.css");
  const defined = new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  const used = new Set([...css.matchAll(/var\((--[\w-]+)/g)].map((m) => m[1]));
  assert.deepEqual([...used].filter((name) => !defined.has(name)), []);
});
