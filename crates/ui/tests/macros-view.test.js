import assert from "node:assert/strict";
import { test } from "node:test";

import { draft } from "../scripts/session.js";
import { state } from "../scripts/state.js";
import { mountMacros } from "../scripts/views/macros.js";

function open(macros, key_mappings = [], hypershift_key = null) {
  const root = { innerHTML: "", contains: () => false, addEventListener() {}, querySelector: () => null };
  globalThis.document = { activeElement: null };
  globalThis.window = { scrollX: 0, scrollY: 0 };
  state.set("selectedPid", 1);
  state.set("profiles", [{ id: "a", name: "A", devices: {} }]);
  state.set("activeProfileId", "a");
  draft.load({ pid: 1, key_mappings, macros, hypershift_key });
  mountMacros(root).destroy();
  return root.innerHTML;
}

const isDisabled = (html, action) => new RegExp(`data-action="${action}"[^>]* disabled>`).test(html);

test("the cards and tools follow what the macro holds", () => {
  const none = open([]);
  assert.match(none, /data-action="new"/);
  assert.doesNotMatch(none, /aria-label="(Selected event|Macro details)"/);

  const empty = open([{ id: "m", name: "Empty", events: [] }]);
  assert.match(empty, /aria-label="Macro details"/);
  assert.doesNotMatch(empty, /aria-label="(Events|Selected event)"/);
  assert.ok(!isDisabled(empty, "record") && isDisabled(empty, "test"));

  const filled = open([{ id: "m", name: "Wait", events: [{ type: "delay", ms: 50 }] }]);
  assert.match(filled, /aria-label="Events"/);
  assert.match(filled, /aria-label="Selected event"/);
  assert.ok(!isDisabled(filled, "test"));
});

test("a macro names its key, unless it has several", () => {
  const openOn = (...sources) => open(
    [{ id: "m", name: "Copy", events: [] }],
    sources.map((source) => ({ source, layer: "standard", action: { run_macro: "m" } })),
  );
  assert.match(openOn(), /Key none[^]*Not assigned/);
  assert.match(openOn("KeyA"), /Key <b>A<\/b>[^]*on Standard/);
  const several = openOn("KeyA", "KeyB");
  assert.match(several, /Key <b>2 keys<\/b>[^]*Assigned to multiple keys/);
  assert.doesNotMatch(several, /on Standard/);
});

test("a macro on Hypershift names the key to hold", () => {
  const openWith = (hold) =>
    open([{ id: "m", name: "Copy", events: [] }], [{ source: "KeyA", layer: "hypershift", action: { run_macro: "m" } }], hold);
  assert.match(openWith("ControlRight"), /Key <b>Right Ctrl \+ A<\/b>/);
  assert.match(openWith(null), /Key <b>Hypershift \+ A<\/b>/);
});

test("a macro card shows its first keys and counts the others", () => {
  const card = (count) => open([{ id: "m", name: "Type", events: Array(count).fill({ type: "key_down", key: "KeyA" }) }])
    .split('aria-label="Macro details"')[0];
  assert.equal(card(5).match(/rk-keychip/g).length, 5);
  assert.doesNotMatch(card(5), /app-macro-more/);
  assert.equal(card(8).match(/rk-keychip/g).length, 5);
  assert.match(card(8), />\+3</);
});

test("the selected event shows its key", () => {
  const card = (type) => open([{ id: "m", name: "Copy", events: [{ type, key: "KeyC" }] }])
    .split('aria-label="Selected event"')[1].replace(/\s+/g, " ");
  assert.match(card("key_down"), /<span class="rk-keychip">C<\/span> <span>pressed</);
  assert.match(card("key_up"), /<span class="rk-keychip app-chip-plain">C<\/span> <span>released</);
});

test("typing a delay applies it without a render, which would lose the next click", () => {
  open([{ id: "m", name: "Wait", events: [{ type: "delay", ms: 50 }] }]);
  const listeners = {};
  const button = { setAttribute() {} };
  let renders = 0;
  const root = {
    set innerHTML(_html) { renders += 1; },
    contains: () => false,
    addEventListener: (type, listener) => (listeners[type] ??= []).push(listener),
    querySelector: (selector) => (selector.startsWith("[data-") ? button : null),
  };
  const view = mountMacros(root);
  const target = { dataset: { input: "ms" }, value: "120" };
  for (const type of ["input", "change"]) listeners[type]?.forEach((listener) => listener({ target }));
  assert.deepEqual(draft.get().macros[0].events, [{ type: "delay", ms: 120 }]);
  assert.equal(button.textContent, "120 ms");
  assert.equal(renders, 1);
  view.destroy();
});

test("Normalize is only offered when it would change the sequence", () => {
  const macro = (ms) => [{
    id: "m",
    name: "Type",
    events: [{ type: "key_down", key: "KeyA" }, { type: "delay", ms }, { type: "key_up", key: "KeyA" }].filter((e) => e.ms !== 0),
  }];
  assert.ok(!isDisabled(open(macro(30)), "normalize"));
  assert.ok(isDisabled(open(macro(0)), "normalize"));
});

test("dragging a macro card reorders the macros of the profile", () => {
  open(["a", "b", "c"].map((id) => ({ id, name: id, events: [] })));
  const events = {};
  window.addEventListener = (type, listener) => { events[type] = listener; };
  window.removeEventListener = () => {};
  globalThis.document = { activeElement: null, documentElement: { classList: { add() {}, remove() {} } } };
  const list = { children: [], getBoundingClientRect: () => ({ top: 0, bottom: 100 }) };
  list.insertBefore = (card, next) => {
    list.children = list.children.filter((el) => el !== card);
    list.children.splice(next ? list.children.indexOf(next) : list.children.length, 0, card);
  };
  list.children = [0, 1, 2].map(() => ({
    parentElement: list,
    isConnected: true,
    classList: { add() {} },
    closest: (selector) => (selector === ".app-macro" ? card(0) : null),
    getBoundingClientRect() {
      const left = list.children.indexOf(this) * 100;
      return { left, right: left + 90, top: 0, bottom: 100 };
    },
  }));
  const card = (i) => list.children[i];
  const down = [];
  const root = {
    innerHTML: "",
    contains: () => false,
    addEventListener: (type, listener) => { if (type === "pointerdown") down.push(listener); },
    querySelector: () => null,
  };
  const view = mountMacros(root);
  const target = card(0);
  down.forEach((listener) => listener({ target, button: 0, clientX: 40, clientY: 50 }));
  events.pointermove({ clientX: 280, clientY: 50 });
  events.pointerup();
  assert.deepEqual(draft.get().macros.map((m) => m.id), ["b", "c", "a"]);
  assert.ok(draft.isDirty());
  view.destroy();
});

test("Test shows a text area and focuses it before the macro plays", () => {
  open([{ id: "m", name: "Type", events: [{ type: "key_down", key: "KeyA" }] }]);
  const calls = [];
  window.__TAURI__ = { core: { invoke: async (command) => { calls.push(command); } } };
  let click;
  const root = {
    innerHTML: "",
    contains: () => true,
    addEventListener: (type, listener) => { if (type === "click") click = listener; },
    querySelector: (selector) => (selector === '[data-input="test"]' ? { focus: () => calls.push("focus") } : null),
  };
  globalThis.document = { activeElement: { closest: () => null } };
  const view = mountMacros(root);
  assert.doesNotMatch(root.innerHTML, /<textarea/);
  click({ target: { closest: () => ({ dataset: { action: "test" } }) }, preventDefault() {} });
  assert.match(root.innerHTML, /<textarea/);
  assert.deepEqual(calls, ["focus", "play_macro"]);
  view.destroy();
});

test("recording follows the reduced motion setting and hides the fixed delay", async () => {
  open([{ id: "m", name: "Type", events: [{ type: "key_down", key: "KeyA" }] }]);
  const started = [];
  Object.assign(window, {
    __TAURI__: {
      core: {
        invoke: async (command, args) => {
          if (command === "start_macro_recording") started.push(args);
          return { events: [] };
        },
      },
    },
    matchMedia: (query) => ({ matches: query === "(prefers-reduced-motion: reduce)" }),
    addEventListener() {},
    removeEventListener() {},
  });
  let click;
  const root = {
    innerHTML: "",
    contains: () => true,
    addEventListener: (type, listener) => { if (type === "click") click = listener; },
    querySelector: () => null,
  };
  globalThis.document = { activeElement: { closest: () => null } };
  const record = { dataset: { action: "record" } };
  const press = async () => {
    click({ target: { closest: () => record }, preventDefault() {} });
    await new Promise(setImmediate);
  };
  const view = mountMacros(root);
  assert.match(root.innerHTML, /data-action="normalize"/);
  await press();
  assert.deepEqual(started, [{ reducedMotion: true }]);
  assert.match(root.innerHTML, /Press any keys/);
  assert.doesNotMatch(root.innerHTML, /fixed-ms|data-action="normalize"/);
  await press();
  assert.match(root.innerHTML, /data-action="normalize"/);
  view.destroy();
});
