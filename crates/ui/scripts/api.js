const invoke = (cmd, args) => {
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.core || !tauri.core.invoke) {
    return Promise.reject(new Error("Tauri bridge unavailable"));
  }
  return tauri.core.invoke(cmd, args);
};

const listen = (event, handler) => {
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.event || !tauri.event.listen) {
    return Promise.resolve(() => {});
  }
  return tauri.event.listen(event, handler);
};

export const api = {
  listen,

  getAppInfo: () => invoke("get_app_info"),
  openLink: (link) => invoke("open_link", { link }),

  getDevices: () => invoke("get_connected_devices"),
  getAllDeviceStates: () => invoke("get_all_device_states"),
  deleteDeviceState: (pid) => invoke("delete_device_state", { pid }),
  setKeyboardLayout:(pid, layout) => invoke("set_keyboard_layout", { pid, layout }),
  getBattery:(pid) => invoke("get_battery", { pid }),
  setLighting: (pid, lighting, persistent = true) => invoke("set_lighting", { pid, lighting, persistent }),
  setBrightness: (pid, level, persistent = true) => invoke("set_brightness", { pid, level, persistent }),
  previewRemap: (pid, { key_mappings: keyMappings, macros, hypershift_key: hypershiftKey = null }) =>
    invoke("preview_remap", { pid, keyMappings, macros, hypershiftKey }),
  getRemapError: () => invoke("get_remap_error"),
  readBrightnessChange: (pid) => invoke("read_brightness_change", { pid }),

  getProfiles: () => invoke("get_profiles"),
  saveProfile: (profile) => invoke("save_profile", { profile }),
  applyProfile: (profileId) => invoke("apply_profile", { profileId }),
  deleteProfile: (profileId) => invoke("delete_profile", { profileId }),
  importProfile: () => invoke("import_profile"),
  exportProfile: (profileId) => invoke("export_profile", { profileId }),
  exportAllProfiles: () => invoke("export_all_profiles"),
  revealProfile: (profileId) => invoke("reveal_profile", { profileId }),

  getSettings: () => invoke("get_settings"),
  updateSettings: (patch) => invoke("update_settings", { patch }),
  resetSettings: () => invoke("reset_settings"),
  getLaunchAtLogin: () => invoke("get_launch_at_login"),
  setLaunchAtLogin: (enabled) => invoke("set_launch_at_login", { enabled }),
  revealConfigDir: () => invoke("reveal_config_dir"),
  getHidLog: (channel) => invoke("get_hid_log", { channel }),

  startMacroRecording: () => invoke("start_macro_recording", {
    reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  }),
  stopMacroRecording: () => invoke("stop_macro_recording"),
  playMacro: (macroDef) => invoke("play_macro", { macroDef }),
  pickApplication: () => invoke("pick_application"),

  checkAccessibilityPermission: () => invoke("check_accessibility_permission"),
  openAccessibilitySettings: () => invoke("open_accessibility_settings"),
};

// Successes are never announced: the UI state shows them
export function reportError(err) {
  const message = err instanceof Error ? err.message : String(err);
  console.error(err);
  let container = document.querySelector(".toast-container");
  if (!container) {
    container = document.createElement("div");
    container.className = "toast-container";
    container.setAttribute("role", "alert");
    document.body.appendChild(container);
  }
  const el = document.createElement("div");
  el.className = "rk-banner toast";
  el.textContent = message;
  container.appendChild(el);
  setTimeout(() => el.remove(), 6000);
}
