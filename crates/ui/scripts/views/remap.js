import { api, reportError } from "../api.js";
import { deckHtml, keyName, layoutKeys } from "../components/deck.js";
import { openMenu, pickerHtml } from "../components/menu.js";
import {
  draftButtonsHtml, editorActions, noProfileHtml, pageHeaderHtml, remapErrorHtml, syncDraftButtons,
} from "../components/page-header.js";
import { macosPermissionHtml } from "../components/rows.js";
import { icon } from "../icons.js";
import { currentPid, currentProfile, draft, editRemap, isKeyboard, unreachableKeys } from "../session.js";
import { state } from "../state.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { captureKeys, holdKeys, keyLabel, toKeyCode } from "../utils/keys.js";
import {
  ACTION_TYPES, actionKind, actionSummary, buildAction, findMapping, holdKeyPatch, layerMappings, readAction, setMapping,
} from "../utils/mappings.js";

// No key is selected when the page opens, unless the "Assigned to" link of a macro asked for one
let target = { layer: "standard", source: null };

export function openMapping(layer, source) {
  target = { layer, source };
}

export function mountRemap(root) {
  let edit = null;
  let cancelCapture = null;
  let captured = null;
  let typing = false;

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

  function editorHtml() {
    const settings = actionRowHtml();
    return `
      <section class="rk-card app-card-tight" aria-label="Action">
        <div class="app-inline app-editor-head">
          ${target.source ? `
            <h2 class="rk-card-title">Key</h2>
            <span class="rk-keychip">${esc(keyLabel(target.source))}</span>
            <span>on ${layerName()}</span>` : '<h2 class="rk-card-title">Select a key</h2>'}
        </div>
        <div class="rk-tiles" role="group" aria-label="Action">
          ${ACTION_TYPES.map((t) => `<button type="button" class="rk-tile" data-action="type" data-value="${t.id}" data-focus="type-${t.id}" ${pressed(target.source != null && t.id === edit.type)}${target.source ? "" : " disabled"}>${icon(t.id)}<span>${t.label}</span></button>`).join("")}
        </div>
      </section>
      ${settings ? `
        <section class="rk-card app-card-settings" aria-label="Settings">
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

  // Without the permission no mapping runs, so the error would only repeat the card
  const alertHtml = () => (state.get("appInfo")?.os === "macos" && !state.get("accessibilityGranted")
    ? macosPermissionHtml()
    : remapErrorHtml());

  function render() {
    const header = pageHeaderHtml("Remap", draftButtonsHtml()) + alertHtml();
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
      ${alertHtml()}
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
        if (!root.querySelector("[data-editor]")) return;
        if (keys) change({ ...edit, value: shortcut ? keys : keys[0] });
        else renderEditor();
      },
    });
    renderEditor();
  }

  // An action still missing its value leaves the mapping as it is
  function change(next) {
    edit = next;
    if (!typing) renderEditor();
    const action = buildAction(edit);
    if (!action && edit.type !== "default") return;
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
      change(stored.type === el.dataset.value ? stored : { type: el.dataset.value, value: null });
    },
    record,
    "hold-key": (el) => {
      const keys = holdKeys(layoutKeys()).filter((key) => !unreachableKeys(currentPid()).includes(key));
      // macOS does not report the release of Caps Lock
      const disabled = (key) => key === "CapsLock" && state.get("appInfo")?.os === "macos";
      openMenu(el, {
        label: "Hold",
        options: [["", "None"], ...keys.map((key) => [key, keyLabel(key), disabled(key)])],
        current: holdKey() ?? "",
        onPick: (key) => editRemap(holdKeyPatch(mappings(), key)),
      });
    },
    macro: (el) => openMenu(el, {
      label: "Macro",
      options: macros().map((m) => [m.id, m.name]),
      current: edit.value,
      onPick: (id) => change({ ...edit, value: id }),
    }),
    "open-macros": () => state.set("currentView", "macros"),
    browse: async () => {
      try {
        const path = await api.pickApplication();
        if (path) change({ type: "launch_app", value: path });
      } catch (err) {
        reportError(err);
      }
    },
  });

  root.addEventListener("click", (event) => {
    const el = event.target.closest("button[data-key]");
    if (el && !el.disabled) select(toKeyCode(el.dataset.key));
  });

  let pressing = false;
  root.addEventListener("pointerdown", () => {
    pressing = true;
    window.addEventListener("pointerup", () => {
      pressing = false;
    }, { once: true });
  });

  // Applied once the path is complete: the edited key may be one of its letters
  root.addEventListener("change", (event) => {
    if (event.target.dataset.input !== "app") return;
    const next = { ...edit, value: event.target.value.trim() };
    // A click ends the typing: rendering before its release would drop it
    typing = pressing;
    change(next);
    typing = false;
    if (pressing) window.addEventListener("pointerup", () => setTimeout(render), { once: true });
  });

  const shown = () => [mappings(), macros(), holdKey()];
  let last = draft.get() ? shown() : [];
  const unsubscribe = draft.subscribe(() => {
    if (!draft.get()) return;
    const previous = last;
    last = shown();
    if (typing) return;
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
