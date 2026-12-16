/** Key names: browser `KeyboardEvent.code`, layout ids, backend `KeyCode`s and legends. */

const CODE_TO_KEYCODE = {
  AltLeft: "Alt", AltRight: "AltGr",
  Enter: "Return", NumpadEnter: "KpReturn", Backspace: "BackSpace",
  ArrowUp: "UpArrow", ArrowDown: "DownArrow", ArrowLeft: "LeftArrow", ArrowRight: "RightArrow",
  BracketLeft: "LeftBracket", BracketRight: "RightBracket", Semicolon: "SemiColon",
  Backquote: "BackQuote", Backslash: "BackSlash", Period: "Dot",
  NumpadSubtract: "KpMinus", NumpadAdd: "KpPlus", NumpadMultiply: "KpMultiply",
  NumpadDivide: "KpDivide", NumpadDecimal: "KpDelete", Fn: "Function",
};

const SAME_NAME = new Set([
  "ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "MetaLeft", "MetaRight",
  "Space", "Tab", "Escape", "Delete", "Insert", "Home", "End", "PageUp", "PageDown",
  "CapsLock", "PrintScreen", "ScrollLock", "Pause", "NumLock",
  "Minus", "Equal", "Quote", "Comma", "Slash", "IntlBackslash",
]);

const MODIFIERS = new Set([
  "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "Alt", "AltGr", "MetaLeft", "MetaRight", "Function",
]);

const LEGENDS = {
  Escape: "Esc", BackSpace: "Bksp", CapsLock: "Caps", Return: "Enter", KpReturn: "Num Enter",
  ShiftLeft: "Shift", ShiftRight: "Right Shift", ControlLeft: "Ctrl", ControlRight: "Right Ctrl",
  Alt: "Alt", AltGr: "Right Alt", MetaLeft: "Super", MetaRight: "Right Super", Function: "Fn",
  UpArrow: "Up", DownArrow: "Down", LeftArrow: "Left", RightArrow: "Right",
  PageUp: "Page Up", PageDown: "Page Down", PrintScreen: "Print Screen", ScrollLock: "Scroll Lock", NumLock: "Num Lock",
  Minus: "-", Equal: "=", LeftBracket: "[", RightBracket: "]", SemiColon: ";", Quote: "'",
  BackQuote: "`", BackSlash: "\\", IntlBackslash: "<", Comma: ",", Dot: ".", Slash: "/",
  KpMinus: "Num -", KpPlus: "Num +", KpMultiply: "Num *", KpDivide: "Num /", KpDelete: "Num .",
};

/** Backend `KeyCode` for a browser code or layout key id, or null when it has none. */
export function toKeyCode(code) {
  if (/^Key[A-Z]$/.test(code) || /^F([1-9]|1[0-2])$/.test(code)) return code;
  if (/^Digit\d$/.test(code)) return `Num${code.slice(5)}`;
  if (/^Numpad\d$/.test(code)) return `Kp${code.slice(6)}`;
  if (SAME_NAME.has(code)) return code;
  return CODE_TO_KEYCODE[code] ?? null;
}

/** Legend of a backend `KeyCode`. */
export function keyLabel(keyCode) {
  if (LEGENDS[keyCode]) return LEGENDS[keyCode];
  if (/^Key[A-Z]$/.test(keyCode)) return keyCode.slice(3);
  if (/^Num\d$/.test(keyCode)) return keyCode.slice(3);
  if (/^Kp\d$/.test(keyCode)) return `Num ${keyCode.slice(2)}`;
  return keyCode;
}

export const isModifier = (keyCode) => MODIFIERS.has(keyCode);

/**
 * Capture the next key (or, with `shortcut`, the next chord ending in a
 * non-modifier key) pressed in the window. Returns a cancel function;
 * `onDone` receives the key codes, or null when the capture is cancelled.
 */
export function captureKeys({ shortcut = false, onProgress = () => {}, onDone }) {
  const held = new Set();

  const stop = (result) => {
    window.removeEventListener("keydown", down, true);
    window.removeEventListener("keyup", up, true);
    window.removeEventListener("blur", cancel);
    onDone(result);
  };
  const cancel = () => stop(null);

  function down(event) {
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat) return;
    const keyCode = toKeyCode(event.code);
    if (!keyCode) return;
    if (!shortcut) {
      stop([keyCode]);
      return;
    }
    held.add(keyCode);
    if (isModifier(keyCode)) onProgress([...held]);
    else stop([...[...held].filter(isModifier), keyCode]);
  }

  function up(event) {
    event.preventDefault();
    event.stopPropagation();
    held.delete(toKeyCode(event.code));
    onProgress([...held]);
  }

  window.addEventListener("keydown", down, true);
  window.addEventListener("keyup", up, true);
  window.addEventListener("blur", cancel);
  return cancel;
}
