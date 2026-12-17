import { api, reportError } from "../api.js";
import { deckHtml, keyName, layoutKeys } from "../components/deck.js";
import { openMenu, pickerHtml } from "../components/menu.js";
import {
  draftButtonsHtml, editorActions, noProfileHtml, pageHeaderHtml, remapErrorHtml, syncDraftButtons,
} from "../components/page-header.js";
import { icon } from "../icons.js";
import { currentPid, currentProfile, draft, editRemap, isKeyboard, unreachableKeys } from "../session.js";
import { state } from "../state.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { captureKeys, keyLabel, toKeyCode } from "../utils/keys.js";
import {
  ACTION_TYPES, actionKind, actionSummary, buildAction, findMapping, layerMappings, readAction, setMapping,
} from "../utils/mappings.js";

const HOLD_KEYS = ["ControlRight", "AltGr", "ShiftRight", "MetaRight", "CapsLock", "Function"];

// Key and layer to open next, set by the "Assigned to" link of a macro
let target = { layer: "standard", source: "CapsLock" };

export function openMapping(layer, source) {
  target = { layer, source };
}

export function mountRemap(root) {
  let edit = null;
  let cancelCapture = null;
  let captured = null;

  const mappings = () => draft.get().key_mappings;
  const macros = () => draft.get().macros;
  const holdKey = () => draft.get().hypershift_key;
  const currentMapping = () => findMapping(mappings(), target.layer, target.source);

  function loadEdit() {
    cancelCapture?.();
    edit = readAction(currentMapping()?.action);
  }

  function select(source) {
    target = { ...target, source };
    loadEdit();
    render();
  }

  const layerName = () => (target.layer === "standard" ? "Standard" : "Hypershift");

  function describeKey(key) {
    const source = toKeyCode(key.id);
    const name = keyName(key);
    if (unreachableKeys(currentPid()).includes(source)) return { className: "rk-key-dim", disabled: true, aria: `${name}, cannot be remapped` };
    if (source === holdKey()) return { className: "rk-key-dim", disabled: true, aria: `${name}, Hypershift key` };
    const mapped = findMapping(mappings(), target.layer, source) != null;
    const selected = source === target.source;
    const dim = target.layer === "hypershift" && !mapped && !selected;
    return {
      className: `${mapped ? "rk-key-mapped" : ""} ${dim ? "rk-key-dim" : ""}`,
      pressed: selected,
      aria: `${name}${mapped ? ", remapped" : ""}`,
    };
  }

  function layerHtml() {
    const hypershift = holdKey() ? `Hypershift (${keyLabel(holdKey())})` : "Hypershift";
    return `
      <div class="rk-segmented" role="group" aria-label="Layer">
        ${[["standard", "Standard"], ["hypershift", hypershift]].map(([id, label]) => `<button type="button" class="rk-segment" data-action="layer" data-value="${id}" data-focus="layer-${id}" ${pressed(id === target.layer)}>${esc(label)}</button>`).join("")}
      </div>
      ${target.layer === "hypershift" ? `
        <div class="app-inline">
          Hold
          ${pickerHtml({ action: "hold-key", label: "Hold", text: holdKey() ? keyLabel(holdKey()) : "Choose a key", className: "app-hold-picker" })}
        </div>` : ""}
    `;
  }

  function editorBodyHtml() {
    const capturing = cancelCapture != null;
    switch (edit.type) {
      case "keystroke":
        return `
          <div class="app-inline">
            <span>Sends</span>
            <button type="button" class="app-record" data-action="record" data-focus="record">
              ${capturing ? "Press a key" : `<b>${esc(edit.value ? keyLabel(edit.value) : "—")}</b><span>· press to record</span>`}
            </button>
          </div>`;
      case "shortcut": {
        const keys = capturing ? captured : edit.value;
        return `
          <div class="app-inline">
            <span>Sends</span>
            ${(keys ?? []).map((key) => `<span class="rk-keychip app-chip-plain">${esc(keyLabel(key))}</span>`).join("")}
            <button type="button" class="rk-btn rk-btn-sm" data-action="record" data-focus="record">${capturing ? "Press the shortcut" : "Record"}</button>
          </div>`;
      }
      case "run_macro":
        return macros().length ? `
          <div class="app-inline">
            Macro
            ${pickerHtml({ action: "macro", label: "Macro", text: macros().find((m) => m.id === edit.value)?.name ?? "Choose a macro", className: "app-grow" })}
          </div>` : `
          <div class="app-inline">
            <span>No macro yet.</span>
            <button type="button" class="rk-btn rk-btn-sm" data-action="open-macros">Open Macros</button>
          </div>`;
      case "launch_app":
        return `
          <label class="rk-field">
            Application
            <span class="app-inline">
              <input class="rk-input rk-input-mono app-grow" value="${esc(edit.value ?? "")}" data-input="app" data-focus="app" spellcheck="false">
              <button type="button" class="rk-btn rk-btn-lg" data-action="browse" data-focus="browse">Browse</button>
            </span>
          </label>`;
      case "disable":
        return '<p class="app-note">This key does nothing on this layer.</p>';
      default:
        return `<p class="app-note">${target.layer === "standard" ? "Factory behaviour." : "Same as the Standard layer."} Pick an action above to change it.</p>`;
    }
  }

  const canApply = () => {
    const action = edit.type === "default" ? null : buildAction(edit);
    if (edit.type !== "default" && !action) return false;
    return JSON.stringify(action) !== JSON.stringify(currentMapping()?.action ?? null);
  };

  function editorHtml() {
    return `
      <div class="app-inline">
        <h2 class="rk-card-title">Key</h2>
        <span class="rk-keychip">${esc(keyLabel(target.source))}</span>
        <span>on ${layerName()}</span>
      </div>
      <div class="rk-tiles app-tiles-3" role="group" aria-label="Action">
        ${ACTION_TYPES.map((t) => `<button type="button" class="rk-tile rk-tile-compact" data-action="type" data-value="${t.id}" data-focus="type-${t.id}" ${pressed(t.id === edit.type)}>${t.label}</button>`).join("")}
      </div>
      ${editorBodyHtml()}
      <div class="app-card-foot">
        <button type="button" class="rk-btn rk-btn-danger" data-action="remove"${currentMapping() ? "" : " disabled"}>Remove mapping</button>
        <button type="button" class="rk-btn" data-action="apply" data-focus="apply"${canApply() ? "" : " disabled"}>Apply</button>
      </div>
    `;
  }

  function listHtml() {
    const list = layerMappings(mappings(), target.layer);
    return `
      <h2 class="rk-card-title">${layerName()} mappings${list.length ? ` · ${list.length}` : ""}</h2>
      ${list.length ? "" : '<p class="app-note">No key is remapped on this layer.</p>'}
      <div class="rk-list">
        ${list.map((m) => `
          <button type="button" class="rk-list-row app-mapping" data-action="select" data-value="${esc(m.source)}" data-focus="mapping-${esc(m.source)}" ${pressed(m.source === target.source)}>
            <span class="rk-keychip">${esc(keyLabel(m.source))}</span>
            ${icon("arrow", 14)}
            <span>${esc(actionSummary(m.action, macros()))}</span>
            <span class="rk-meta">${actionKind(m.action)}</span>
          </button>`).join("")}
      </div>
    `;
  }

  function render() {
    const header = pageHeaderHtml("Remap", draftButtonsHtml()) + remapErrorHtml();
    if (!currentProfile()) {
      setHtml(root, header + noProfileHtml("Mappings are saved in a profile. Create one to remap keys."));
      return;
    }
    if (!isKeyboard(currentPid())) {
      setHtml(root, `${header}<section class="rk-card"><div class="rk-empty"><p>Remapping is available on keyboards only.</p></div></section>`);
      return;
    }
    setHtml(root, `
      ${pageHeaderHtml("Remap", draftButtonsHtml(), layerHtml())}
      ${remapErrorHtml()}
      <section class="rk-card app-hero" aria-label="Keyboard">
        ${deckHtml({ describe: describeKey, interactive: true, label: "Keys" })}
      </section>
      <div class="app-grid app-grid-wide">
        <section class="rk-card" aria-label="Mapping editor" data-editor>${editorHtml()}</section>
        <section class="rk-card app-card-tight">${listHtml()}</section>
      </div>
    `);
  }

  function renderEditor() {
    setHtml(root.querySelector("[data-editor]"), editorHtml());
  }

  function record() {
    if (cancelCapture) {
      cancelCapture();
      return;
    }
    const shortcut = edit.type === "shortcut";
    captured = [];
    cancelCapture = captureKeys({
      shortcut,
      onProgress: (keys) => {
        captured = keys;
        renderEditor();
      },
      onDone: (keys) => {
        cancelCapture = null;
        if (keys) edit = { ...edit, value: shortcut ? keys : keys[0] };
        const editor = root.querySelector("[data-editor]");
        if (editor) renderEditor();
      },
    });
    renderEditor();
  }

  function store(action) {
    editRemap({ key_mappings: setMapping(mappings(), target.layer, target.source, action) });
  }

  onAction(root, {
    ...editorActions,
    layer: (el) => {
      const first = layerMappings(mappings(), el.dataset.value)[0]?.source;
      target = { layer: el.dataset.value, source: first ?? target.source };
      loadEdit();
      render();
    },
    select: (el) => select(el.dataset.value),
    type: (el) => {
      cancelCapture?.();
      const stored = readAction(currentMapping()?.action);
      edit = stored.type === el.dataset.value ? stored : { type: el.dataset.value, value: null };
      renderEditor();
    },
    record,
    "hold-key": (el) => {
      const current = holdKey() ?? "";
      const reachable = HOLD_KEYS.filter((key) => !unreachableKeys(currentPid()).includes(key));
      const keys = !current || reachable.includes(current) ? reachable : [current, ...reachable];
      openMenu(el, {
        label: "Hold",
        options: [["", "None"], ...keys.map((key) => [key, keyLabel(key)])],
        current,
        onPick: (key) => editRemap({ hypershift_key: key || null }),
      });
    },
    macro: (el) => openMenu(el, {
      label: "Macro",
      options: macros().map((m) => [m.id, m.name]),
      current: edit.value,
      onPick: (id) => {
        edit = { ...edit, value: id };
        renderEditor();
      },
    }),
    "open-macros": () => state.set("currentView", "macros"),
    browse: async () => {
      try {
        const path = await api.pickApplication();
        if (path) edit = { type: "launch_app", value: path };
        renderEditor();
      } catch (err) {
        reportError(err);
      }
    },
    remove: () => store(null),
    apply: () => store(edit.type === "default" ? null : buildAction(edit)),
  });

  root.addEventListener("click", (event) => {
    const el = event.target.closest("button[data-key]");
    if (el && !el.disabled) select(toKeyCode(el.dataset.key));
  });

  root.addEventListener("input", (event) => {
    if (event.target.dataset.input !== "app") return;
    edit = { ...edit, value: event.target.value.trim() };
    root.querySelector('[data-action="apply"]').disabled = !canApply();
  });

  const shown = () => [mappings(), macros(), holdKey()];
  let last = draft.get() ? shown() : [];
  const unsubscribe = draft.subscribe(() => {
    if (!draft.get()) return;
    const previous = last;
    last = shown();
    // Something else changed, like the brightness: keep the mapping being edited
    if (last.every((value, i) => value === previous[i])) {
      syncDraftButtons(root);
      return;
    }
    if (target.source === holdKey()) {
      target = { ...target, source: layoutKeys().map((k) => toKeyCode(k.id)).find((k) => k && k !== holdKey()) };
    }
    loadEdit();
    render();
  });

  if (target.source === holdKey()) target = { ...target, source: "Escape" };
  loadEdit();
  render();
  return {
    render,
    destroy() {
      unsubscribe();
      cancelCapture?.();
    },
  };
}
