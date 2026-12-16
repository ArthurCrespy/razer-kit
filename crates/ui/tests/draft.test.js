import assert from "node:assert/strict";
import { test } from "node:test";

import { createDraft } from "../scripts/utils/draft.js";

const stored = () => ({ pid: 1, brightness: 255, lighting: { type: "spectrum" }, macros: [] });

test("a loaded draft is clean and detached from its source", () => {
  const source = stored();
  const draft = createDraft();
  draft.load(source);
  source.brightness = 1;
  assert.equal(draft.get().brightness, 255);
  assert.equal(draft.isDirty(), false);
});

test("updates make the draft dirty until they are undone", () => {
  const draft = createDraft();
  draft.load(stored());
  draft.update({ brightness: 100 });
  assert.equal(draft.isDirty(), true);
  draft.update({ brightness: 255 });
  assert.equal(draft.isDirty(), false);
});

test("discard restores the stored profile", () => {
  const draft = createDraft();
  draft.load(stored());
  draft.update({ lighting: { type: "none" } });
  draft.discard();
  assert.deepEqual(draft.get(), stored());
});

test("edits made while saving stay dirty", () => {
  const draft = createDraft();
  draft.load(stored());
  draft.update({ brightness: 100 });
  const sent = draft.get();
  draft.update({ brightness: 50 });
  draft.markSaved(sent);
  assert.equal(draft.isDirty(), true);
  assert.equal(draft.get().brightness, 50);
});

test("subscribers are told about every change until they leave", () => {
  const draft = createDraft();
  const seen = [];
  const leave = draft.subscribe((d) => seen.push(d?.brightness));
  draft.load(stored());
  draft.update({ brightness: 10 });
  leave();
  draft.discard();
  assert.deepEqual(seen, [255, 10]);
});

test("loading nothing leaves an empty, clean draft", () => {
  const draft = createDraft();
  draft.load(null);
  assert.equal(draft.get(), null);
  assert.equal(draft.isDirty(), false);
});
