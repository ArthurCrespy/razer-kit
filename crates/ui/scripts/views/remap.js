import { api, reportError } from "../api.js";
import { deckHtml, keyName } from "../components/deck.js";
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
  ACTION_TYPES, actionKind, actionSummary, buildAction, findMapping, holdKeyPatch, layerMappings, readAction, setMapping,
} from "../utils/mappings.js";

const HOLD_KEYS = ["ControlRight", "AltGr", "ShiftRight", "MetaRight", "CapsLock", "Function"];

// No key is selected when the page opens, unless the "Assigned to" link of a macro asked for one
let target = { layer: "standard", source: null };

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
    if (source === holdKey()) return { className: "app-key-hold", disabled: true, aria: `${name}, Hypershift key` };
    const mapped = findMapping(mappings(), target.layer, source) != null;
    return {
      className: mapped ? "rk-key-mapped" : "",
      pressed: source === target.source,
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

  function keysRowHtml(label, keys, prompt) {
    const capturing = cancelCapture != null;
    const shown = (capturing ? captured : keys) ?? [];
    const empty = capturing ? prompt : "None";
    return `
      <span>${label}</span>
      <div class="rk-input app-action-field">
        ${shown.length ? shown.map((key) => `<span class="rk-keychip app-chip-plain">${esc(keyLabel(key))}</span>`).join("") : `<span class="app-placeholder">${empty}</span>`}
      </div>
      <button type="button" class="rk-btn rk-btn-lg" data-action="record" data-focus="record">${capturing ? "Cancel" : "Record"}</button>
    `;
  }

  function actionRowHtml() {
    switch (edit.type) {
      case "keystroke":
        return keysRowHtml("Key", edit.value && [edit.value], "Press a key");
      case "shortcut":
        return keysRowHtml("Shortcut", edit.value, "Press the shortcut");
      case "run_macro":
        return `
          <span>Macro</span>
          ${macros().length
            ? pickerHtml({ action: "macro", label: "Macro", text: macros().find((m) => m.id === edit.value)?.name ?? "None", className: "rk-btn-lg app-action-field" })
            : '<div class="rk-input app-action-field"><span class="app-placeholder">None</span></div>'}
          <button type="button" class="rk-btn rk-btn-lg" data-action="open-macros">Edit</button>`;
      case "launch_app":
        return `
          <span>App</span>
          <input class="rk-input app-action-field" value="${esc(edit.value ?? "")}" placeholder="None" aria-label="App" data-input="app" data-focus="app" spellcheck="false">
          <button type="button" class="rk-btn rk-btn-lg" data-action="browse" data-focus="browse">Browse</button>`;
      default:
        return "";
    }
  }

  const canApply = () => {
    const action = edit.type === "default" ? null : buildAction(edit);
    if (edit.type !== "default" && !action) return false;
    return JSON.stringify(action) !== JSON.stringify(currentMapping()?.action ?? null);
  };

  function editorHtml() {
    const settings = actionRowHtml();
    return `
      <section class="rk-card app-card-tight" aria-label="Action">
        <div class="app-inline app-editor-head">
          ${target.source ? `
            <h2 class="rk-card-title">Key</h2>
            <span class="rk-keychip">${esc(keyLabel(target.source))}</span>
            <span>on ${layerName()}</span>` : '<h2 class="rk-card-title">Select a key</h2>'}
          <span class="app-grow"></span>
          <button type="button" class="rk-btn rk-btn-sm rk-btn-danger" data-action="remove"${currentMapping() ? "" : " disabled"}>Remove mapping</button>
          <button type="button" class="rk-btn rk-btn-sm" data-action="apply" data-focus="apply"${canApply() ? "" : " disabled"}>Apply</button>
        </div>
        <div class="rk-tiles" role="group" aria-label="Action">
          ${ACTION_TYPES.map((t) => `<button type="button" class="rk-tile" data-action="type" data-value="${t.id}" data-focus="type-${t.id}" ${pressed(target.source != null && t.id === edit.type)}${target.source ? "" : " disabled"}>${icon(t.id)}<span>${t.label}</span></button>`).join("")}
        </div>
      </section>
      ${settings ? `
        <section class="rk-card app-card-settings app-editor-settings" aria-label="Settings">
          <h2 class="rk-card-title">Settings</h2>
          <div class="app-action-row">${settings}</div>
        </section>` : ""}
    `;
  }

  function listHtml() {
    const list = layerMappings(mappings(), target.layer);
    if (!list.length) return "";
    return `
      <section class="rk-card app-card-tight" aria-label="Mappings">
        <h2 class="rk-card-title">${layerName()} mappings</h2>
        <div class="rk-list app-mappings">
          ${list.map((m) => `
            <button type="button" class="rk-list-row app-mapping" data-action="select" data-value="${esc(m.source)}" data-focus="mapping-${esc(m.source)}" ${pressed(m.source === target.source)}>
              <span class="rk-keychip">${esc(keyLabel(m.source))}</span>
              ${icon("arrow", 14)}
              <span>${esc(actionSummary(m.action, macros()))}</span>
              <span class="rk-meta">${actionKind(m.action)}</span>
            </button>`).join("")}
        </div>
      </section>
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
      <div class="app-stack">
        <div class="app-stack" data-editor>${editorHtml()}</div>
        ${listHtml()}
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
      target = { ...target, layer: el.dataset.value };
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
        onPick: (key) => editRemap(holdKeyPatch(mappings(), key)),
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
      target = { ...target, source: null };
    }
    loadEdit();
    render();
  });

  if (target.source === holdKey()) target = { ...target, source: null };
  loadEdit();
  render();
  return {
    render,
    destroy() {
      unsubscribe();
      cancelCapture?.();
      target = { ...target, source: null };
    },
  };
}
