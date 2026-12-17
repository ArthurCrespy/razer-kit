import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");

test("the licenses of the Rust crates match Cargo.lock, otherwise run npm run licenses", () => {
  const locked = new Set(
    [...read("Cargo.lock").matchAll(/^name = "(.+)"\nversion = "(.+)"$/gm)].map(([, name, version]) => `${name} ${version}`),
  );
  const listed = [...read("resources/licenses/rust-crates.txt").matchAll(/^- (\S+ \d+\.\d+\.[^\s,]+)/gm)].map(([, crate]) => crate);
  assert.ok(listed.length > 0);
  assert.deepEqual(listed.filter((crate) => !locked.has(crate)), []);
});

test("every license file is bundled with the app", () => {
  const { resources } = JSON.parse(read("src-tauri/tauri.conf.json")).bundle;
  for (const name of ["inter", "jetbrains-mono", "rust-crates"]) {
    assert.equal(resources[`../resources/licenses/${name}.txt`], `licenses/${name}.txt`);
  }
});
