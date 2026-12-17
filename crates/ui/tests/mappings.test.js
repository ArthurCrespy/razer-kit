import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { layoutRows, rowHtml } from "../scripts/components/deck.js";
import { keyLabel, toKeyCode } from "../scripts/utils/keys.js";
import { eventText, insertEvent, macroMappings, moveEvent, normalizeEvents, removeEvent } from "../scripts/utils/macros.js";
import {
  actionKind, actionSummary, buildAction, findMapping, holdKeyPatch, layerMappings, readAction, setMapping,
} from "../scripts/utils/mappings.js";

const readLayout = (name) => JSON.parse(readFileSync(new URL(`../public/layouts/${name}.json`, import.meta.url), "utf8"));
const ansi = readLayout("us-ansi-60");
const iso = readLayout("iso-60");

test("layout keys have one LED each, inside the 5 x 15 matrix", () => {
  for (const layout of [ansi, iso]) {
    const leds = layout.keys.map((key) => key.led.join());
    assert.equal(new Set(leds).size, layout.keys.length);
    assert.ok(layout.keys.every(({ led: [row, col] }) => row < 5 && col < 15));
  }
});

test("an ISO Enter overhangs its stem by a quarter unit", () => {
  const enters = [ansi, iso].flatMap((layout) => layout.keys
    .filter((key) => key.shape === "iso-enter")
    .map((enter) => ({ enter, below: layout.keys.filter((key) => key.row === enter.row + 1) })));
  assert.ok(enters.length > 0);
  for (const { enter, below } of enters) {
    assert.equal(Math.max(...below.map((key) => key.col + key.w)), enter.col + 0.25);
  }
});

test("every layout row is 15 units wide, gaps included", () => {
  const widths = (layout) => layoutRows(layout).map((row) => {
    const cells = [];
    rowHtml(row, (key) => cells.push(key.w), (units) => cells.push(units));
    return cells.reduce((sum, w) => sum + w, 0);
  });
  assert.deepEqual(widths(ansi), [15, 15, 15, 15, 15]);
  assert.deepEqual(widths(iso), [15, 15, 15, 15, 15]);
});

test("the ISO layout lights the two keys ANSI boards do not have", () => {
  const led = (layout, id) => layout.keys.find((key) => key.id === id)?.led;
  assert.deepEqual(led(iso, "Backslash"), [2, 13]);
  assert.deepEqual(led(iso, "IntlBackslash"), [3, 2]);
  assert.equal(led(ansi, "IntlBackslash"), undefined);
});

test("layout keys have a key code of their own", () => {
  for (const layout of [ansi, iso]) {
    assert.ok(layout.keys.every((key) => toKeyCode(key.id)));
    assert.equal(new Set(layout.keys.map((key) => toKeyCode(key.id))).size, layout.keys.length);
  }
});

test("the backend knows the key code of every layout key", () => {
  const rust = readFileSync(new URL("../../core/src/features/mapping.rs", import.meta.url), "utf8");
  const [start, end] = ["pub fn parse_keycode", "pub fn launch_command"].map((mark) => rust.indexOf(mark));
  assert.ok(start > 0 && end > start);
  const parser = rust.slice(start, end);
  const codes = [...ansi.keys, ...iso.keys].map((key) => toKeyCode(key.id));
  assert.deepEqual(codes.filter((code) => !parser.includes(`"${code}"`)), []);
});

test("browser codes become backend key codes", () => {
  assert.deepEqual(
    ["KeyA", "Digit4", "Numpad7", "F12", "ArrowUp", "AltRight", "Fn", "Unknown"].map(toKeyCode),
    ["KeyA", "Num4", "Kp7", "F12", "UpArrow", "AltGr", "Function", null],
  );
  assert.deepEqual(["KeyA", "Num4", "Kp7", "ControlRight", "Space"].map(keyLabel), ["A", "4", "Num 7", "Right Ctrl", "Space"]);
});

test("actions survive a round trip through the editor", () => {
  for (const action of ["disable", { keystroke: "Escape" }, { shortcut: ["ControlLeft", "KeyC"] }, { run_macro: "id" }, { launch_app: "/a" }]) {
    assert.deepEqual(buildAction(readAction(action)), action);
  }
  assert.equal(readAction(undefined).type, "default");
  assert.equal(buildAction({ type: "keystroke", value: null }), null);
  assert.equal(buildAction({ type: "launch_app", value: "" }), null);
});

test("actions are summed up in plain words", () => {
  const macros = [{ id: "id", name: "Git push" }];
  assert.equal(actionSummary({ shortcut: ["ControlLeft", "KeyC"] }, macros), "Left Ctrl + C");
  assert.equal(actionSummary({ launch_app: "/Applications/Terminal.app" }, macros), "Terminal");
  assert.equal(actionSummary({ run_macro: "id" }, macros), "Git push");
  assert.equal(actionSummary({ run_macro: "gone" }, macros), "Missing macro");
  assert.equal(actionSummary("disable", macros), "Disabled");
  assert.equal(actionKind({ keystroke: "Escape" }), "Key");
});

test("the same key can be mapped once per layer", () => {
  let mappings = setMapping([], "standard", "KeyA", "disable");
  mappings = setMapping(mappings, "hypershift", "KeyA", { keystroke: "LeftArrow" });
  mappings = setMapping(mappings, "standard", "KeyA", { keystroke: "Escape" });
  assert.equal(mappings.length, 2);
  assert.deepEqual(findMapping(mappings, "standard", "KeyA").action, { keystroke: "Escape" });
  mappings = setMapping(mappings, "standard", "KeyA", null);
  assert.deepEqual(layerMappings(mappings, "standard"), []);
  assert.equal(layerMappings(mappings, "hypershift").length, 1);
  assert.deepEqual(setMapping(mappings, "standard", "KeyB", null), mappings);
});

test("choosing the Hypershift key clears its own mappings only", () => {
  const on = (source, layer) => ({ source, layer, action: "disable" });
  const kept = [on("KeyA", "standard"), on("KeyB", "hypershift")];
  const mappings = [...kept, on("ControlRight", "standard"), on("ControlRight", "hypershift")];
  assert.deepEqual(holdKeyPatch(mappings, "ControlRight"), { hypershift_key: "ControlRight", key_mappings: kept });
  assert.deepEqual(holdKeyPatch(mappings, ""), { hypershift_key: null, key_mappings: mappings });
});

test("macro events can be inserted, moved and removed", () => {
  const events = [{ type: "key_down", key: "KeyA" }, { type: "key_up", key: "KeyA" }];
  const delay = { type: "delay", ms: 50 };
  const withDelay = insertEvent(events, 1, delay);
  assert.deepEqual(withDelay.map((e) => e.type), ["key_down", "delay", "key_up"]);
  assert.deepEqual(moveEvent(withDelay, 1, 1).map((e) => e.type), ["key_down", "key_up", "delay"]);
  assert.equal(moveEvent(withDelay, 0, -1), withDelay);
  assert.deepEqual(moveEvent(withDelay, 0, 2).map((e) => e.type), ["delay", "key_up", "key_down"]);
  assert.deepEqual(moveEvent(withDelay, 2, -2).map((e) => e.type), ["key_up", "key_down", "delay"]);
  assert.deepEqual(removeEvent(withDelay, 1), events);
  assert.equal(eventText(delay).label, "50 ms");
  assert.equal(eventText(events[0]).aria, "A key down");
});

test("normalizing only pauses between a release and the next press", () => {
  const down = (key) => ({ type: "key_down", key });
  const up = (key) => ({ type: "key_up", key });
  const delay = (ms) => ({ type: "delay", ms });
  const recorded = [
    down("ControlLeft"), delay(80), down("KeyC"), delay(35), up("KeyC"), delay(12), up("ControlLeft"),
    delay(400), down("KeyV"), delay(7), delay(50), up("KeyV"), delay(90),
  ];
  const keys = [down("ControlLeft"), down("KeyC"), up("KeyC"), up("ControlLeft")];
  const normalized = [...keys, delay(20), down("KeyV"), up("KeyV")];
  assert.deepEqual(normalizeEvents(recorded, 20), normalized);
  assert.deepEqual(normalizeEvents(normalized, 20), normalized);
  assert.deepEqual(normalizeEvents(recorded, 0), [...keys, down("KeyV"), up("KeyV")]);
});

test("a macro knows the keys it is assigned to", () => {
  const mappings = [
    { source: "KeyA", layer: "standard", action: { run_macro: "id" } },
    { source: "KeyB", layer: "standard", action: "disable" },
  ];
  assert.deepEqual(macroMappings(mappings, "id"), [mappings[0]]);
});
