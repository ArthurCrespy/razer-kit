import { api, reportError } from "../api.js";
import { confirmDialog } from "../components/dialog.js";
import {
  draftButtonsHtml, editorActions, noProfileHtml, pageHeaderHtml, remapErrorHtml, syncDraftButtons,
} from "../components/page-header.js";
import { icon } from "../icons.js";
import { currentProfile, draft, editRemap } from "../session.js";
import { state } from "../state.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { newId } from "../utils/id.js";
import { keyLabel } from "../utils/keys.js";
import { DEFAULT_DELAY_MS, eventText, insertEvent, macroMappings, moveEvent, removeEvent } from "../utils/macros.js";
import { openMapping } from "./remap.js";

// While recording, keys belong to the macro: they must not press the buttons
const swallow = (event) => {
  event.preventDefault();
  event.stopPropagation();
};

export function mountMacros(root) {
  let selectedId = draft.get().macros[0]?.id ?? null;
  let eventIndex = 0;
  let recording = false;
  let typing = false;

  const macros = () => draft.get().macros;
  const current = () => macros().find((m) => m.id === selectedId) ?? null;
  const mappingsOf = (id) => macroMappings(draft.get().key_mappings, id);

  const updateMacro = (patch) =>
    editRemap({ macros: macros().map((m) => (m.id === selectedId ? { ...m, ...patch } : m)) });

  function toolsHtml() {
    const { events } = current() ?? { events: [] };
    const locked = recording || !current() ? " disabled" : "";
    return `
      <div class="rk-actions" role="toolbar" aria-label="Macro tools">
        <button type="button" class="rk-btn ${recording ? "rk-btn-recording" : "rk-btn-record"}" data-action="record"${current() ? "" : " disabled"}>
          <span class="rk-rec-dot" aria-hidden="true"></span>${recording ? "Stop" : "Record"}
        </button>
        <button type="button" class="rk-btn" data-action="delay" data-focus="delay"${locked}>${icon("timer")}Add delay</button>
        <button type="button" class="rk-btn" data-action="test" data-focus="test"${events.length ? locked : " disabled"}>${icon("play")}Test</button>
      </div>
    `;
  }

  function eventHtml(event, index) {
    const { label, sign, aria } = eventText(event);
    const kind = { delay: "rk-event-delay", key_down: "rk-event-down" }[event.type] ?? "";
    return `<button type="button" class="rk-event ${kind}" data-action="event" data-value="${index}" data-focus="event-${index}" aria-label="${esc(aria)}"${index === eventIndex ? ' aria-current="true"' : ""}>${esc(label)}${sign ? `<small>${sign}</small>` : ""}</button>`;
  }

  function sequenceHtml(events) {
    if (!events.length && !recording) return "";
    return `
      <section class="rk-card app-card-tight" aria-label="Sequence">
        <h2 class="rk-card-title">Sequence</h2>
        <div class="app-sequence" role="group" aria-label="Events">
          ${events.map(eventHtml).join("")}
          ${recording ? '<span class="rk-event rk-event-delay" role="status">Press any keys</span>' : ""}
        </div>
      </section>
    `;
  }

  function tilesHtml() {
    return `
      <h2 class="rk-card-title">Macro</h2>
      <div class="rk-tiles app-macro-tiles">
        ${macros().map((m) => {
          const [mapping] = mappingsOf(m.id);
          return `
            <button type="button" class="rk-tile" data-action="select" data-value="${esc(m.id)}" data-focus="macro-${esc(m.id)}" ${pressed(m.id === selectedId)}>
              ${mapping ? `<span class="rk-keychip">${esc(keyLabel(mapping.source))}</span>` : icon("macros")}
              <span class="app-tile-name" data-name="${esc(m.id)}">${esc(m.name)}</span>
            </button>`;
        }).join("")}
        <button type="button" class="rk-tile" data-action="new" data-focus="new"${recording ? " disabled" : ""}>${icon("plus")}<span>New macro</span></button>
      </div>
    `;
  }

  function selectedEventHtml(events) {
    const event = events[eventIndex];
    if (!event || recording) return "";
    return `
      <section class="rk-card" aria-label="Selected event">
        <div class="app-inline app-editor-head">
          <h2 class="rk-card-title">Event ${eventIndex + 1} of ${events.length}</h2>
          ${event.type === "delay"
            ? `<label class="app-inline">Wait <input class="rk-input app-ms" type="number" min="0" max="60000" step="10" value="${event.ms}" data-input="ms" data-focus="ms"> ms</label>`
            : `<span class="rk-keychip${event.type === "key_down" ? "" : " app-chip-plain"}">${esc(keyLabel(event.key))}</span>
              <span>${event.type === "key_down" ? "pressed" : "released"}</span>`}
          <span class="app-grow"></span>
          <button type="button" class="rk-btn rk-btn-sm" data-action="move" data-value="-1" data-focus="move-left"${eventIndex === 0 ? " disabled" : ""}>Move left</button>
          <button type="button" class="rk-btn rk-btn-sm" data-action="move" data-value="1" data-focus="move-right"${eventIndex === events.length - 1 ? " disabled" : ""}>Move right</button>
          <button type="button" class="rk-btn rk-btn-sm rk-btn-danger" data-action="remove-event">Remove</button>
        </div>
      </section>
    `;
  }

  function settingsHtml(macro) {
    const locked = recording ? " disabled" : "";
    const [mapping] = mappingsOf(macro.id);
    const assigned = mapping
      ? `${keyLabel(mapping.source)} on ${mapping.layer === "standard" ? "Standard" : "Hypershift"}`
      : "None";
    return `
      <section class="rk-card app-card-settings" aria-label="Settings">
        <div class="app-inline app-editor-head">
          <h2 class="rk-card-title">Settings</h2>
          <span class="app-grow"></span>
          <button type="button" class="rk-btn rk-btn-sm" data-action="duplicate" data-focus="duplicate"${locked}>Duplicate</button>
          <button type="button" class="rk-btn rk-btn-sm rk-btn-danger" data-action="delete"${locked}>Delete</button>
        </div>
        <div class="app-macro-fields">
          <label class="rk-field">Name<input class="rk-input app-action-field" value="${esc(macro.name)}" data-input="name" data-focus="name"></label>
          <div class="rk-field">
            Assigned to
            <button type="button" class="rk-btn rk-btn-lg rk-picker app-action-field" data-action="assigned" data-focus="assigned" aria-label="Assigned to: ${esc(assigned)}">
              <span class="app-picker-text">${esc(assigned)}</span>${icon("arrow")}
            </button>
          </div>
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
    const events = macro?.events ?? [];
    const top = root.querySelector(".app-sequence")?.scrollTop ?? 0;
    setHtml(root, `
      ${pageHeaderHtml("Macros", draftButtonsHtml(), toolsHtml())}
      ${remapErrorHtml()}
      <div class="app-stack">
        <section class="rk-card app-card-tight" aria-label="Macros">${tilesHtml()}</section>
        ${sequenceHtml(events)}
        ${selectedEventHtml(events)}
        ${macro ? settingsHtml(macro) : ""}
      </div>
    `);
    scrollSequence(top);
  }

  function add(macro) {
    selectedId = macro.id;
    eventIndex = 0;
    editRemap({ macros: [...macros(), macro] });
    root.querySelector('[data-input="name"]')?.select();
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
    new: () => add({ id: newId(), name: "New macro", events: [] }),
    select: (el) => {
      if (recording) return;
      selectedId = el.dataset.value;
      eventIndex = 0;
      render();
    },
    assigned: () => {
      const [mapping] = mappingsOf(selectedId);
      if (mapping) openMapping(mapping.layer, mapping.source);
      state.set("currentView", "remap");
    },
    record: () => (recording ? stopRecording() : startRecording()),
    delay: () => {
      const { events } = current();
      const at = events.length ? eventIndex + 1 : 0;
      eventIndex = at;
      updateMacro({ events: insertEvent(events, at, { type: "delay", ms: DEFAULT_DELAY_MS }) });
    },
    test: () => api.playMacro(current()).catch(reportError),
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
      updateMacro({ events: moveEvent(current().events, from, step) });
    },
    "remove-event": () => {
      const events = removeEvent(current().events, eventIndex);
      eventIndex = Math.max(0, Math.min(eventIndex, events.length - 1));
      updateMacro({ events });
    },
  });

  root.addEventListener("input", (event) => {
    if (event.target.dataset.input !== "name") return;
    typing = true;
    updateMacro({ name: event.target.value });
    typing = false;
    root.querySelector(`[data-name="${CSS.escape(selectedId)}"]`).textContent = event.target.value;
    syncDraftButtons(root);
  });

  root.addEventListener("change", (event) => {
    if (event.target.dataset.input !== "ms") return;
    const ms = Math.max(0, Math.round(Number(event.target.value)) || 0);
    updateMacro({ events: current().events.map((e, i) => (i === eventIndex ? { ...e, ms } : e)) });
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
