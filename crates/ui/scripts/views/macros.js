import { api, reportError } from "../api.js";
import { confirmDialog, promptDialog } from "../components/dialog.js";
import {
  draftButtonsHtml, editorActions, noProfileHtml, pageHeaderHtml, remapErrorHtml, syncDraftButtons,
} from "../components/page-header.js";
import { makeReorderable } from "../components/reorder.js";
import { factsHtml } from "../components/rows.js";
import { icon } from "../icons.js";
import { currentProfile, draft, editRemap } from "../session.js";
import { state } from "../state.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { newId } from "../utils/id.js";
import { keyLabel } from "../utils/keys.js";
import {
  DEFAULT_DELAY_MS, eventText, insertEvent, macroMappings, moveItem, normalizeEvents, removeEvent,
} from "../utils/macros.js";
import { openMapping } from "./remap.js";

// While recording, keys belong to the macro: they must not press the buttons
const swallow = (event) => {
  event.preventDefault();
  event.stopPropagation();
};

const layerName = (mapping) => (mapping.layer === "standard" ? "Standard" : "Hypershift");

const CARD_KEYS = 5;

function assignedKeys(mappings, holdKey) {
  if (mappings.length > 1) return `${mappings.length} keys`;
  const [mapping] = mappings;
  if (!mapping) return "";
  const hold = holdKey ? keyLabel(holdKey) : "Hypershift";
  return `${mapping.layer === "standard" ? "" : `${hold} + `}${keyLabel(mapping.source)}`;
}

function assignedHtml([mapping, ...others]) {
  if (!mapping) return "<span>Not assigned</span>";
  if (others.length) return "<span>Assigned to multiple keys</span>";
  return `<span>Assigned to</span><span class="rk-keychip">${esc(keyLabel(mapping.source))}</span><span>on ${layerName(mapping)}</span>`;
}

export function mountMacros(root) {
  let selectedId = draft.get().macros[0]?.id ?? null;
  let eventIndex = 0;
  let recording = false;
  let typing = false;
  let fixedMs = DEFAULT_DELAY_MS;
  let testedId = null;
  let testText = "";

  const macros = () => draft.get().macros;
  const current = () => macros().find((m) => m.id === selectedId) ?? null;
  const mappingsOf = (id) => macroMappings(draft.get().key_mappings, id);

  const isNormalized = (events) => JSON.stringify(normalizeEvents(events, fixedMs)) === JSON.stringify(events);

  const updateMacro = (patch) =>
    editRemap({ macros: macros().map((m) => (m.id === selectedId ? { ...m, ...patch } : m)) });

  function eventHtml(event, index) {
    const { label, sign, aria } = eventText(event);
    const kind = { delay: "rk-event-delay", key_down: "rk-event-down" }[event.type] ?? "";
    return `<button type="button" class="rk-event ${kind}" data-action="event" data-value="${index}" data-focus="event-${index}" aria-label="${esc(aria)}"${index === eventIndex ? ' aria-current="true"' : ""}>${esc(label)}${sign ? `<small>${sign}</small>` : ""}</button>`;
  }

  const newButtonHtml = () =>
    `<button type="button" class="rk-btn" data-action="new" data-focus="new"${recording ? " disabled" : ""}>${icon("plus")}New macro</button>`;

  function cardHtml(macro) {
    const keys = macro.events.filter((e) => e.type === "key_down");
    const more = keys.length - CARD_KEYS;
    const assigned = assignedKeys(mappingsOf(macro.id), draft.get().hypershift_key);
    return `
      <button type="button" class="rk-profile app-profile app-macro" data-action="select" data-value="${esc(macro.id)}" data-focus="macro-${esc(macro.id)}" ${pressed(macro.id === selectedId)}>
        <span class="app-macro-keys">
          ${keys.length ? keys.slice(0, CARD_KEYS).map((e) => `<span class="rk-keychip app-chip-plain">${esc(keyLabel(e.key))}</span>`).join("") : icon("macros", 20)}
          ${more > 0 ? `<span class="app-macro-more">+${more}</span>` : ""}
        </span>
        <span class="app-profile-name"><b>${esc(macro.name)}</b></span>
        ${factsHtml([["Key", assigned], ["Events", macro.events.length]])}
      </button>
    `;
  }

  function sequenceHtml(events) {
    if (!events.length && !recording) return "";
    return `
      <div class="app-control">
        <div class="app-inline app-sequence-head">
          <h3 class="rk-overline app-overline">Sequence</h3>
          ${recording ? "" : `
            <span class="app-grow"></span>
            <label class="app-inline">Fixed delay <input class="rk-input app-ms" type="number" min="0" max="60000" step="10" value="${fixedMs}" data-input="fixed-ms" data-focus="fixed-ms"> ms</label>
            <button type="button" class="rk-btn rk-btn-sm" data-action="normalize" data-focus="normalize"${isNormalized(events) ? " disabled" : ""}>Normalize</button>`}
        </div>
        <div class="app-sequence" role="group" aria-label="Events">
          ${events.map(eventHtml).join("")}
          ${recording ? '<span class="rk-event rk-event-delay" role="status">Press any keys</span>' : ""}
        </div>
      </div>
    `;
  }

  function selectedEventHtml(events) {
    const event = events[eventIndex];
    if (!event || recording) return "";
    return `
      <div class="app-profile-device app-macro-event" role="group" aria-label="Selected event">
        <b>Event ${eventIndex + 1} of ${events.length}</b>
        ${event.type === "delay"
          ? `<label class="app-inline">Wait <input class="rk-input app-ms" type="number" min="0" max="60000" step="10" value="${event.ms}" data-input="ms" data-focus="ms"> ms</label>`
          : `<span class="rk-keychip${event.type === "key_down" ? "" : " app-chip-plain"}">${esc(keyLabel(event.key))}</span>
            <span>${event.type === "key_down" ? "pressed" : "released"}</span>`}
        <span class="app-grow"></span>
        <button type="button" class="rk-btn rk-btn-sm" data-action="move" data-value="-1" data-focus="move-left"${eventIndex === 0 ? " disabled" : ""}>Move left</button>
        <button type="button" class="rk-btn rk-btn-sm" data-action="move" data-value="1" data-focus="move-right"${eventIndex === events.length - 1 ? " disabled" : ""}>Move right</button>
        <button type="button" class="rk-btn rk-btn-sm rk-btn-danger-outline" data-action="remove-event">Remove</button>
      </div>
    `;
  }

  function testHtml(macro) {
    if (testedId !== macro.id || !macro.events.length || recording) return "";
    return `
      <label class="app-control">
        <span class="rk-overline app-overline">Test</span>
        <textarea class="rk-input app-test" data-input="test" data-focus="test-text" spellcheck="false" autocorrect="off" autocapitalize="off">${esc(testText)}</textarea>
      </label>
    `;
  }

  function detailsHtml(macro) {
    const { events } = macro;
    const locked = recording ? " disabled" : "";
    const assigned = mappingsOf(macro.id);
    const tool = (action, label, glyph, danger = "") =>
      `<button type="button" class="rk-icon-btn ${danger}" data-action="${action}" data-focus="${action}" aria-label="${label}"${locked}>${icon(glyph)}</button>`;
    return `
      <section class="rk-card" aria-label="Macro details">
        <div class="rk-actions">
          <h2 class="app-section-title">${esc(macro.name)}</h2>
          <span class="app-grow"></span>
          ${tool("rename", "Rename", "pencil")}
          ${tool("duplicate", "Duplicate", "copy")}
          ${tool("delete", "Delete macro", "trash", "rk-icon-btn-danger")}
          <button type="button" class="rk-btn" data-action="delay" data-focus="delay"${locked}>${icon("timer")}Add delay</button>
          <button type="button" class="rk-btn" data-action="test" data-focus="test"${events.length ? locked : " disabled"}>${icon("play")}Test</button>
          <button type="button" class="rk-btn ${recording ? "rk-btn-recording" : "rk-btn-record"}" data-action="record">
            <span class="rk-rec-dot" aria-hidden="true"></span>${recording ? "Stop" : "Record"}
          </button>
        </div>
        ${sequenceHtml(events)}
        ${selectedEventHtml(events)}
        ${testHtml(macro)}
        <div class="app-file">
          ${icon("remap", 14)}
          ${assignedHtml(assigned)}
          <span class="app-grow"></span>
          <button type="button" class="rk-btn rk-btn-sm" data-action="assigned" data-focus="assigned"${locked}>${assigned.length ? "Edit" : "Assign"}</button>
        </div>
      </section>
    `;
  }

  // Keep the scroll of the sequence, and the selected event in sight
  function scrollSequence(top) {
    const list = root.querySelector(".app-sequence");
    const event = list?.querySelector('[aria-current="true"]');
    if (!event) return;
    list.scrollTop = top;
    const margin = 4;
    const view = list.getBoundingClientRect();
    const box = event.getBoundingClientRect();
    if (box.bottom + margin > view.bottom) list.scrollTop += box.bottom + margin - view.bottom;
    if (box.top - margin < view.top) list.scrollTop -= view.top - box.top + margin;
  }

  function render() {
    if (!currentProfile()) {
      setHtml(root, pageHeaderHtml("Macros", draftButtonsHtml()) + remapErrorHtml()
        + noProfileHtml("Macros are saved in a profile. Create one to record keys."));
      return;
    }
    const macro = current();
    const top = root.querySelector(".app-sequence")?.scrollTop ?? 0;
    setHtml(root, `
      ${pageHeaderHtml("Macros", draftButtonsHtml(), macro ? newButtonHtml() : "")}
      ${remapErrorHtml()}
      ${macro ? `
        <div class="app-profiles">${macros().map(cardHtml).join("")}</div>
        ${detailsHtml(macro)}
      ` : `<section class="rk-card"><div class="rk-empty"><p>No macro in this profile.</p>${newButtonHtml()}</div></section>`}
    `);
    scrollSequence(top);
  }

  function add(macro) {
    selectedId = macro.id;
    eventIndex = 0;
    editRemap({ macros: [...macros(), macro] });
  }

  async function startRecording() {
    try {
      await api.startMacroRecording();
      recording = true;
      window.addEventListener("keydown", swallow, true);
      window.addEventListener("keyup", swallow, true);
      render();
    } catch (err) {
      reportError(err);
    }
  }

  async function stopRecording() {
    recording = false;
    window.removeEventListener("keydown", swallow, true);
    window.removeEventListener("keyup", swallow, true);
    try {
      const { events } = await api.stopMacroRecording();
      const previous = current()?.events ?? [];
      eventIndex = events.length ? previous.length : eventIndex;
      if (events.length) updateMacro({ events: [...previous, ...events] });
    } catch (err) {
      reportError(err);
    }
    render();
  }

  async function remove() {
    const macro = current();
    const bound = mappingsOf(macro.id);
    const ok = await confirmDialog({
      title: `Delete ${macro.name}?`,
      message: bound.length
        ? `${bound.map((m) => keyLabel(m.source)).join(", ")} will go back to its default action.`
        : "It is not assigned to any key.",
      confirmLabel: "Delete macro",
      danger: true,
    });
    if (!ok) return;
    selectedId = macros().find((m) => m.id !== macro.id)?.id ?? null;
    eventIndex = 0;
    editRemap({
      macros: macros().filter((m) => m.id !== macro.id),
      key_mappings: draft.get().key_mappings.filter((m) => !bound.includes(m)),
    });
  }

  onAction(root, {
    ...editorActions,
    new: async () => {
      const name = await promptDialog({ title: "New macro", confirmLabel: "Create" });
      if (name) add({ id: newId(), name, events: [] });
    },
    rename: async () => {
      const { name: initial } = current();
      const name = await promptDialog({ title: "Rename macro", initial, confirmLabel: "Rename" });
      if (name && name !== initial) updateMacro({ name });
    },
    select: (el) => {
      if (recording) return;
      selectedId = el.dataset.value;
      eventIndex = 0;
      render();
    },
    assigned: () => {
      const [mapping, ...others] = mappingsOf(selectedId);
      if (mapping && !others.length) openMapping(mapping.layer, mapping.source);
      state.set("currentView", "remap");
    },
    record: () => (recording ? stopRecording() : startRecording()),
    delay: () => {
      const { events } = current();
      const at = events.length ? eventIndex + 1 : 0;
      eventIndex = at;
      updateMacro({ events: insertEvent(events, at, { type: "delay", ms: DEFAULT_DELAY_MS }) });
    },
    normalize: () => {
      const { events } = current();
      const next = normalizeEvents(events, fixedMs);
      eventIndex = Math.max(0, next.indexOf(events[eventIndex]));
      updateMacro({ events: next });
    },
    // The macro types in whatever has the focus
    test: () => {
      if (testedId !== selectedId) {
        testedId = selectedId;
        testText = "";
        render();
      }
      root.querySelector('[data-input="test"]').focus();
      api.playMacro(current()).catch(reportError);
    },
    duplicate: () => add({ ...current(), id: newId(), name: `${current().name} copy` }),
    delete: remove,
    event: (el) => {
      eventIndex = Number(el.dataset.value);
      render();
    },
    move: (el) => {
      const step = Number(el.dataset.value);
      const from = eventIndex;
      eventIndex += step;
      updateMacro({ events: moveItem(current().events, from, step) });
    },
    "remove-event": () => {
      const events = removeEvent(current().events, eventIndex);
      eventIndex = Math.max(0, Math.min(eventIndex, events.length - 1));
      updateMacro({ events });
    },
  });

  makeReorderable(root, {
    item: ".app-sequence .rk-event",
    enabled: () => !recording,
    onDrop: (from, to) => {
      eventIndex = to;
      updateMacro({ events: moveItem(current().events, from, to - from) });
    },
    onCancel: render,
  });

  makeReorderable(root, {
    item: ".app-macro",
    enabled: () => !recording,
    onDrop: (from, to) => editRemap({ macros: moveItem(macros(), from, to - from) }),
    onCancel: render,
  });

  const readMs = (input) => Math.max(0, Math.round(Number(input.value)) || 0);

  const syncNormalize = () => {
    root.querySelector('[data-action="normalize"]').disabled = isNormalized(current().events);
  };

  // Applied without a render, which would drop the click that ends the typing
  root.addEventListener("input", ({ target }) => {
    if (target.dataset.input === "test") testText = target.value;
    if (target.dataset.input === "fixed-ms") {
      fixedMs = readMs(target);
      syncNormalize();
    }
    if (target.dataset.input !== "ms") return;
    const event = { type: "delay", ms: readMs(target) };
    typing = true;
    updateMacro({ events: current().events.map((e, i) => (i === eventIndex ? event : e)) });
    typing = false;
    const { label, aria } = eventText(event);
    const button = root.querySelector(`[data-focus="event-${eventIndex}"]`);
    button.textContent = label;
    button.setAttribute("aria-label", aria);
    syncNormalize();
    syncDraftButtons(root);
  });

  root.addEventListener("change", ({ target }) => {
    if (["ms", "fixed-ms"].includes(target.dataset.input)) target.value = readMs(target);
  });

  const unsubscribe = draft.subscribe(() => {
    if (typing || !draft.get()) return;
    if (!current()) {
      selectedId = macros()[0]?.id ?? null;
      eventIndex = 0;
    }
    render();
  });

  render();
  return {
    render,
    destroy() {
      unsubscribe();
      if (recording) stopRecording();
    },
  };
}
