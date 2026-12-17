import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { tokensToCss } from "../tools/generate-tokens.mjs";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("tokens.css is up to date with tokens.json", () => {
  assert.equal(read("../styles/tokens.css"), tokensToCss(JSON.parse(read("../design/tokens.json"))));
});

test("text on danger-fill has a 4.5:1 contrast in both themes", () => {
  const { tokens } = JSON.parse(read("../design/tokens.json")).color;
  const luminance = (hex) => [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
    .reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
  const value = (name, theme) => luminance(tokens.find((t) => t.name === name).value[theme]);
  for (const theme of ["light", "dark"]) {
    const ratio = (value("on-danger-fill", theme) + 0.05) / (value("danger-fill", theme) + 0.05);
    assert.ok(ratio >= 4.5, `${theme}: ${ratio.toFixed(2)}:1`);
  }
});

test("every design system class used by the app is styled", () => {
  const scripts = readdirSync(new URL("../scripts", import.meta.url), { recursive: true })
    .filter((path) => path.endsWith(".js"))
    .map((path) => read(`../scripts/${path}`));
  const used = new Set(scripts.join("").match(/\brk-[a-z]+(?:-[a-z]+)*\b/g));
  const styled = new Set(read("../styles/rk.css").match(/\brk-[a-z]+(?:-[a-z]+)*\b/g));
  assert.ok(used.size > 0);
  assert.deepEqual([...used].filter((name) => !styled.has(name)), []);
});

test("every custom property used by the stylesheets is defined", () => {
  const css = read("../styles/tokens.css") + read("../styles/rk.css") + read("../styles/app.css");
  const defined = new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  const used = new Set([...css.matchAll(/var\((--[\w-]+)/g)].map((m) => m[1]));
  assert.deepEqual([...used].filter((name) => !defined.has(name)), []);
});
