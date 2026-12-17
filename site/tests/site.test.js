import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const html = read("../index.html");
const siteCss = read("../site.css");
const sharedCss = read("../../crates/ui/styles/tokens.css") + read("../../crates/ui/styles/rk.css");

test("every custom property used by the site is defined", () => {
  const defined = new Set([...(siteCss + sharedCss + html).matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  const used = new Set([...siteCss.matchAll(/var\((--[\w-]+)/g)].map((m) => m[1]));
  assert.ok(used.size > 0);
  assert.deepEqual([...used].filter((name) => !defined.has(name)), []);
});

test("every class used by the site is styled", () => {
  const used = new Set([...html.matchAll(/class="([^"]+)"/g)].flatMap((m) => m[1].split(" ")));
  const styled = new Set([...(siteCss + sharedCss).matchAll(/\.([a-z][\w-]*)/g)].map((m) => m[1]));
  assert.ok(used.size > 0);
  assert.deepEqual([...used].filter((name) => !styled.has(name)), []);
});

test("the site loads nothing from a third party", () => {
  const loaded = [...html.matchAll(/<(?:link|script|img)\b[^>]*\b(?:href|src)="([^"]+)"/g)].map((m) => m[1]);
  assert.ok(loaded.length > 0);
  assert.deepEqual(loaded.filter((url) => /^(?:https?:)?\/\//.test(url)), []);
  assert.doesNotMatch(siteCss, /https?:\/\//);
});
