import assert from "node:assert/strict";
import { test } from "node:test";

import { dropIndex } from "../scripts/components/reorder.js";

// Three 40 px boxes on a first row, one on a second row
const boxes = [[0, 0], [50, 0], [100, 0], [0, 60]]
  .map(([left, top]) => ({ left, top, right: left + 40, bottom: top + 40 }));

test("an item is dropped on the side of the closest box the pointer is on", () => {
  assert.equal(dropIndex(boxes, 0, 60, 20), 0);
  assert.equal(dropIndex(boxes, 0, 80, 20), 1);
  assert.equal(dropIndex(boxes, 2, 60, 20), 1);
  assert.equal(dropIndex(boxes, 2, 10, 20), 0);
  assert.equal(dropIndex(boxes, 1, 70, 20), 1);
});

test("an item can be dropped past the end of a row", () => {
  assert.equal(dropIndex(boxes, 0, 300, 10), 2);
  assert.equal(dropIndex(boxes, 0, 300, 90), 3);
  assert.equal(dropIndex(boxes, 3, 300, 10), 3);
});
