import assert from "node:assert/strict";
import { test } from "node:test";

import { sendLatest } from "../scripts/utils/latest.js";

const settle = () => new Promise((resolve) => setImmediate(resolve));

function setup() {
  const calls = [];
  const errors = [];
  const push = sendLatest((value) => new Promise((resolve, reject) => {
    calls.push({ value, resolve, reject });
  }), (err) => errors.push(err.message));
  return { push, calls, errors, values: () => calls.map((c) => c.value) };
}

test("the first value goes out at once, then only the last one that waited", async () => {
  const { push, calls, values } = setup();
  push(1);
  push(2);
  push(3);
  assert.deepEqual(values(), [1]);
  calls[0].resolve();
  await settle();
  assert.deepEqual(values(), [1, 3]);
  calls[1].resolve();
  await settle();
  push(4);
  assert.deepEqual(values(), [1, 3, 4]);
});

test("cancel drops the waiting value and resolves after the one being sent", async () => {
  const { push, calls, values } = setup();
  push(1);
  push(2);
  let idle = false;
  push.cancel().then(() => { idle = true; });
  await settle();
  assert.equal(idle, false);
  calls[0].resolve();
  await settle();
  assert.equal(idle, true);
  assert.deepEqual(values(), [1]);
});

test("a failure keeps the stream going and is only reported for the last value", async () => {
  const { push, calls, errors, values } = setup();
  push(1);
  push(2);
  calls[0].reject(new Error("first"));
  await settle();
  assert.deepEqual(values(), [1, 2]);
  assert.deepEqual(errors, []);
  calls[1].reject(new Error("last"));
  await settle();
  assert.deepEqual(errors, ["last"]);
  push(3);
  assert.deepEqual(values(), [1, 2, 3]);
});
