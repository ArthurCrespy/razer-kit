import { api, reportError, toast } from "../api.js";
import { esc } from "../utils/dom.js";
import { defaultDeviceProfile } from "../utils/lighting.js";

export function browserKeyToRdev(e) {
  const code = e.code;

  if (/^Key[A-Z]$/.test(code)) return code;

  if (/^Digit(\d)$/.test(code)) {
    return "Num" + code.slice(5);
  }

  if (/^F(\d{1,2})$/.test(code)) return code;

  const modifiers = {
    ControlLeft: "ControlLeft",
    ControlRight: "ControlRight",
    ShiftLeft: "ShiftLeft",
    ShiftRight: "ShiftRight",
    AltLeft: "Alt",
    AltRight: "AltGr",
    MetaLeft: "MetaLeft",
    MetaRight: "MetaRight",
  };
  if (modifiers[code]) return modifiers[code];

  const common = {
    Space: "Space",
    Enter: "Return",
    NumpadEnter: "KpReturn",
    Tab: "Tab",
    Escape: "Escape",
    Backspace: "BackSpace",
    Delete: "Delete",
    Insert: "Insert",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    CapsLock: "CapsLock",
    PrintScreen: "PrintScreen",
    ScrollLock: "ScrollLock",
    Pause: "Pause",
    NumLock: "NumLock",
  };
  if (common[code]) return common[code];

  const arrows = {
    ArrowUp: "UpArrow",
    ArrowDown: "DownArrow",
    ArrowLeft: "LeftArrow",
    ArrowRight: "RightArrow",
  };
  if (arrows[code]) return arrows[code];

  const punct = {
    Minus: "Minus",
    Equal: "Equal",
    BracketLeft: "LeftBracket",
    BracketRight: "RightBracket",
    Semicolon: "SemiColon",
    Quote: "Quote",
    Backquote: "BackQuote",
    Backslash: "BackSlash",
    Comma: "Comma",
    Period: "Dot",
    Slash: "Slash",
    IntlBackslash: "BackSlash",
  };
  if (punct[code]) return punct[code];

  const numpad = {
    NumpadSubtract: "KpMinus",
    NumpadAdd: "KpPlus",
    NumpadMultiply: "KpMultiply",
    NumpadDivide: "KpDivide",
    NumpadDecimal: "KpDelete",
    Numpad0: "Kp0",
    Numpad1: "Kp1",
    Numpad2: "Kp2",
    Numpad3: "Kp3",
    Numpad4: "Kp4",
    Numpad5: "Kp5",
    Numpad6: "Kp6",
    Numpad7: "Kp7",
    Numpad8: "Kp8",
    Numpad9: "Kp9",
  };
  if (numpad[code]) return numpad[code];

  return null;
}

function layoutKeyToRdev(layoutId) {
  const map = {
    Digit0: "Num0",
    Digit1: "Num1",
    Digit2: "Num2",
    Digit3: "Num3",
    Digit4: "Num4",
    Digit5: "Num5",
    Digit6: "Num6",
    Digit7: "Num7",
    Digit8: "Num8",
    Digit9: "Num9",
    BracketLeft: "LeftBracket",
    BracketRight: "RightBracket",
    Backslash: "BackSlash",
    Semicolon: "SemiColon",
    Period: "Dot",
    Enter: "Return",
    Backspace: "BackSpace",
    AltLeft: "Alt",
    AltRight: "AltGr",
    Fn: null,
    ContextMenu: null,
  };
  if (layoutId in map) return map[layoutId];
  return layoutId;
}

function actionToLabel(action) {
  if (!action) return "Default";
  if (action === "disable") return "Disabled";
  if (typeof action === "object") {
    if (action.keystroke) return `Key: ${action.keystroke}`;
    if (action.shortcut) return `Shortcut: ${action.shortcut.join(" + ")}`;
    if (action.launch_app) return `Launch: ${action.launch_app}`;
    if (action.run_macro) return `Macro: ${action.run_macro}`;
  }
  return "Unknown";
}

const COMMON_KEYS = [
  "KeyA","KeyB","KeyC","KeyD","KeyE","KeyF","KeyG","KeyH","KeyI","KeyJ",
  "KeyK","KeyL","KeyM","KeyN","KeyO","KeyP","KeyQ","KeyR","KeyS","KeyT",
  "KeyU","KeyV","KeyW","KeyX","KeyY","KeyZ",
  "Num0","Num1","Num2","Num3","Num4","Num5","Num6","Num7","Num8","Num9",
  "F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12",
  "ShiftLeft","ShiftRight","ControlLeft","ControlRight","Alt","AltGr",
  "MetaLeft","MetaRight","CapsLock",
  "Space","Return","Tab","Escape","BackSpace","Delete",
  "Insert","Home","End","PageUp","PageDown",
  "UpArrow","DownArrow","LeftArrow","RightArrow",
  "Minus","Equal","LeftBracket","RightBracket","SemiColon","Quote",
  "BackQuote","BackSlash","Comma","Dot","Slash",
];

export function openKeyMapper({ keyId, keyLabel, profile, pid, onSave }) {
  if (!profile) {
    showNoProfileWarning();
    return;
  }

  // Mappings are stored per device (profile.devices[pid]); the backend ignores
  // a profile-level key_mappings field. Without an explicit device, use the
  // profile's only enrolled device.
  const enrolled = Object.keys(profile.devices ?? {});
  const targetPid = pid ?? (enrolled.length === 1 ? Number(enrolled[0]) : null);
  if (targetPid == null) {
    reportError(new Error("Select a device first — key mappings are stored per device."));
    return;
  }

  const rdevId = layoutKeyToRdev(keyId);

  const deviceProfile = profile.devices?.[targetPid] ?? null;
  const mappings = Array.isArray(deviceProfile?.key_mappings) ? deviceProfile.key_mappings : [];
  const macros = Array.isArray(deviceProfile?.macros) ? deviceProfile.macros : [];

  const existing = mappings.find((m) => m.source === rdevId);

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";

  const currentLabel = existing ? actionToLabel(existing.action) : "Default";

  const SEGMENTS = [
    { value: "keystroke",  label: "Single key" },
    { value: "shortcut",   label: "Shortcut" },
    { value: "disable",    label: "Disable" },
    { value: "launch_app", label: "Launch app" },
    { value: "run_macro",  label: "Run macro" },
  ];

  const macroOptions = macros.length
    ? macros.map((m) => `<option value="${esc(m.id)}">${esc(m.name || m.id)}</option>`).join("")
    : `<option value="" disabled>No macros in this profile</option>`;

  backdrop.innerHTML = `
    <div class="modal km-modal" role="dialog" aria-modal="true" aria-label="Remap ${esc(keyLabel)}">
      <div class="modal-header">
        <h3>Remap <span class="km-key-badge">${esc(keyLabel)}</span></h3>
      </div>
      <div class="modal-body">
        <div class="km-current-mapping">
          Currently: <span class="km-current-label">${esc(currentLabel)}</span>
        </div>

        <!-- Segmented action-type selector -->
        <div class="segmented segmented-compact km-seg" id="km-segmented" style="margin-bottom:var(--sp-3);width:100%;display:flex;">
          ${SEGMENTS.map((s) => `<button type="button" data-seg="${s.value}" style="flex:1">${s.label}</button>`).join("")}
        </div>

        <!-- Action bodies -->
        <div id="km-body-keystroke" class="km-option-body">
          <select class="select km-select" id="km-keystroke-select">
            ${COMMON_KEYS.map((k) => `<option value="${esc(k)}">${esc(k)}</option>`).join("")}
          </select>
        </div>

        <div id="km-body-shortcut" class="km-option-body">
          <div class="km-shortcut-capture" id="km-shortcut-capture" tabindex="0">
            <span class="km-shortcut-placeholder">Click then press keys…</span>
          </div>
          <div class="km-shortcut-hint">Press a non-modifier key to confirm. Press Escape to cancel.</div>
        </div>

        <div id="km-body-disable" class="km-option-body">
          <p style="color:var(--text-secondary);font-size:var(--fs-sm);">
            The key will be blocked — no input sent when pressed.
          </p>
        </div>

        <div id="km-body-launch" class="km-option-body">
          <input class="input" id="km-launch-path" placeholder="/usr/bin/open -a Calculator" />
        </div>

        <div id="km-body-run_macro" class="km-option-body">
          <select class="select km-select" id="km-macro-select">
            ${macroOptions}
          </select>
        </div>
      </div>

      <div class="modal-footer km-footer">
        ${existing ? '<button class="btn btn-danger btn-sm" id="km-remove">Remove mapping</button>' : ""}
        <div class="km-footer-right">
          <button class="btn btn-ghost" id="km-cancel">Cancel</button>
          <button class="btn btn-primary" id="km-apply">Apply</button>
        </div>
      </div>
    </div>
  `;

  document.body.appendChild(backdrop);

  let capturedShortcut = [];
  let activeSegment = "keystroke";

  function selectOption(value) {
    activeSegment = value;
    // Update segmented buttons
    backdrop.querySelectorAll(".km-seg button").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.seg === value);
    });
    // Show/hide bodies
    backdrop.querySelectorAll(".km-option-body").forEach((body) => {
      body.style.display = body.id === `km-body-${value}` ? "" : "none";
    });
  }

  // Wire segmented buttons
  backdrop.querySelectorAll(".km-seg button").forEach((btn) => {
    btn.addEventListener("click", () => selectOption(btn.dataset.seg));
  });

  const captureEl = backdrop.querySelector("#km-shortcut-capture");
  let capturingShortcut = false;
  const heldKeys = new Set();

  function renderShortcut(keys) {
    if (!captureEl) return;
    if (keys.length === 0) {
      captureEl.innerHTML = '<span class="km-shortcut-placeholder">Click then press keys…</span>';
    } else {
      captureEl.innerHTML = `<span class="km-shortcut-keys">${esc(keys.join(" + "))}</span>`;
    }
  }

  if (captureEl) {
    captureEl.addEventListener("click", () => {
      selectOption("shortcut");
      captureEl.classList.add("km-shortcut-capturing");
      capturingShortcut = true;
      heldKeys.clear();
      capturedShortcut = [];
      renderShortcut([]);
      captureEl.focus();
    });

    captureEl.addEventListener("blur", () => {
      capturingShortcut = false;
      captureEl.classList.remove("km-shortcut-capturing");
      heldKeys.clear();
    });
  }

  const MODIFIER_RDEV = new Set([
    "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight",
    "Alt", "AltGr", "MetaLeft", "MetaRight",
  ]);

  function isModifier(rdevName) {
    return MODIFIER_RDEV.has(rdevName);
  }

  backdrop.addEventListener("keydown", (e) => {
    if (!capturingShortcut) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.code === "Escape") {
      capturedShortcut = [];
      renderShortcut([]);
      capturingShortcut = false;
      if (captureEl) captureEl.classList.remove("km-shortcut-capturing");
      heldKeys.clear();
      return;
    }

    const rdev = browserKeyToRdev(e);
    if (!rdev) return;

    heldKeys.add(rdev);

    const mods = [...heldKeys].filter(isModifier);
    const main = [...heldKeys].find((k) => !isModifier(k));

    if (main) {
      capturedShortcut = [...mods, main];
      renderShortcut(capturedShortcut);
      heldKeys.clear();
      capturingShortcut = false;
      if (captureEl) captureEl.classList.remove("km-shortcut-capturing");
    } else {
      renderShortcut(mods.length > 0 ? [...mods, "?"] : []);
    }
  }, true /* capture phase */);

  backdrop.addEventListener("keyup", (e) => {
    if (!capturingShortcut) return;
    e.preventDefault();
    const rdev = browserKeyToRdev(e);
    if (rdev) heldKeys.delete(rdev);
  }, true);

  function preselectFromExisting() {
    if (!existing) {
      selectOption("keystroke");
      return;
    }
    const action = existing.action;
    if (action === "disable") {
      selectOption("disable");
    } else if (typeof action === "object") {
      if (action.keystroke) {
        selectOption("keystroke");
        const sel = backdrop.querySelector("#km-keystroke-select");
        if (sel) {
          const idx = COMMON_KEYS.indexOf(action.keystroke);
          if (idx !== -1) sel.selectedIndex = idx;
        }
      } else if (action.shortcut) {
        selectOption("shortcut");
        capturedShortcut = [...action.shortcut];
        renderShortcut(capturedShortcut);
      } else if (action.launch_app !== undefined) {
        selectOption("launch_app");
        const inp = backdrop.querySelector("#km-launch-path");
        if (inp) inp.value = action.launch_app;
      } else if (action.run_macro !== undefined) {
        selectOption("run_macro");
        const sel = backdrop.querySelector("#km-macro-select");
        if (sel) sel.value = action.run_macro;
      }
    }
  }

  function buildAction() {
    const value = activeSegment;

    if (value === "disable") return "disable";

    if (value === "keystroke") {
      const sel = backdrop.querySelector("#km-keystroke-select");
      const key = sel ? sel.value : null;
      if (!key) return null;
      return { keystroke: key };
    }

    if (value === "shortcut") {
      if (capturedShortcut.length === 0) return null;
      return { shortcut: capturedShortcut };
    }

    if (value === "launch_app") {
      const inp = backdrop.querySelector("#km-launch-path");
      const path = inp ? inp.value.trim() : "";
      if (!path) return null;
      return { launch_app: path };
    }

    if (value === "run_macro") {
      const sel = backdrop.querySelector("#km-macro-select");
      const macroId = sel ? sel.value : "";
      if (!macroId) return null;
      // Serialises as {"run_macro": "<uuid>"} matching KeyAction::RunMacro serde shape
      return { run_macro: macroId };
    }

    return null;
  }

  // Build the updated profile with the new mappings for `targetPid`.
  function buildUpdatedProfile(updatedMappings) {
    const prevDp = deviceProfile ?? defaultDeviceProfile(targetPid);
    return {
      ...profile,
      devices: {
        ...(profile.devices ?? {}),
        [targetPid]: { ...prevDp, key_mappings: updatedMappings },
      },
    };
  }

  const close = () => backdrop.remove();
  backdrop.addEventListener("click", (e) => { if (e.target === backdrop) close(); });
  backdrop.querySelector("#km-cancel").addEventListener("click", close);

  const removeBtn = backdrop.querySelector("#km-remove");
  if (removeBtn) {
    removeBtn.addEventListener("click", async () => {
      const updatedMappings = mappings.filter((m) => m.source !== rdevId);
      await persistAndClose(buildUpdatedProfile(updatedMappings));
    });
  }

  backdrop.querySelector("#km-apply").addEventListener("click", async () => {
    const action = buildAction();
    if (action === null) {
      toast("Please complete the mapping configuration.", "warning");
      return;
    }

    if (!rdevId) {
      toast(`Key "${keyLabel}" has no rdev equivalent and cannot be remapped.`, "warning");
      close();
      return;
    }

    const newMapping = { source: rdevId, action };
    const updatedMappings = [
      ...mappings.filter((m) => m.source !== rdevId),
      newMapping,
    ];
    await persistAndClose(buildUpdatedProfile(updatedMappings));
  });

  async function persistAndClose(updatedProfile) {
    try {
      await api.saveProfile(updatedProfile);
      close();
      toast("Mapping saved");
      if (onSave) onSave(updatedProfile);
    } catch (err) {
      reportError(err);
    }
  }

  preselectFromExisting();
}

function showNoProfileWarning() {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  backdrop.innerHTML = `
    <div class="modal" role="dialog">
      <div class="modal-header">
        <h3>No profile selected</h3>
      </div>
      <div class="modal-body">
        <p style="color: var(--text-secondary); font-size: var(--fs-md);">
          Select or create a profile in the <strong>Profiles</strong> tab before
          remapping keys. Mappings are stored per-profile.
        </p>
      </div>
      <div class="modal-footer">
        <button class="btn btn-primary" id="km-warn-ok">OK</button>
      </div>
    </div>
  `;
  document.body.appendChild(backdrop);
  backdrop.querySelector("#km-warn-ok").addEventListener("click", () => backdrop.remove());
  backdrop.addEventListener("click", (e) => { if (e.target === backdrop) backdrop.remove(); });
}
