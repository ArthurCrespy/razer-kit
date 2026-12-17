import assert from "node:assert/strict";
import { test } from "node:test";

import { holdKeys } from "../scripts/utils/keys.js";

const row = (number, ids) => ids.map((id, col) => ({ id, row: number, col }));

test("the keys offered to hold Hypershift are the ones the keyboard has", () => {
  const letters = row(1, ["Tab", "KeyQ"]);
  const full = [
    ...row(0, ["Escape", "F1"]), ...letters, ...row(2, ["CapsLock", "KeyA"]), ...row(3, ["ShiftLeft", "ShiftRight"]),
    ...row(4, ["ControlLeft", "MetaLeft", "AltLeft", "Space", "AltRight", "MetaRight", "Fn", "ControlRight", "ArrowLeft"]),
  ];
  assert.deepEqual(holdKeys(full), [
    "Escape", "Tab", "CapsLock", "ControlLeft", "MetaLeft", "Alt", "AltGr", "MetaRight", "Function", "ControlRight",
  ]);
  assert.deepEqual(holdKeys([...letters, ...row(4, ["ControlLeft", "Space", "ControlRight"])]), [
    "Tab", "ControlLeft", "ControlRight",
  ]);
});
