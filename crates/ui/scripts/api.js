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

  getDevices() {
    return invoke("get_connected_devices");
  },
  getDeviceInfo(pid) {
    return invoke("get_device_info", { pid });
  },
  setEffect(pid, params, persistent = true) {
    const {
      effect,
      r = 0, g = 0, b = 0,
      r2 = 0, g2 = 0, b2 = 0,
      speed = 1, direction = 1, colorMode = 1,
    } = params;
    return invoke("set_lighting_effect", {
      pid, effect, r, g, b, r2, g2, b2,
      speed, direction, colorMode, persistent,
    });
  },
  setBrightness(pid, level, persistent = true) {
    return invoke("set_brightness", { pid, level, persistent });
  },
  getBrightness(pid) {
    return invoke("get_brightness", { pid });
  },
  getProfiles() {
    return invoke("get_profiles");
  },
  saveProfile(profile) {
    return invoke("save_profile", { profile });
  },
  applyProfile(profileId) {
    return invoke("apply_profile", { profileId });
  },
  deleteProfile(profileId) {
    return invoke("delete_profile", { profileId });
  },
  getDeviceState(pid) {
    return invoke("get_device_state", { pid });
  },
  getAllDeviceStates() {
    return invoke("get_all_device_states");
  },
  getBattery(pid) {
    return invoke("get_battery", { pid });
  },
  getSettings() {
    return invoke("get_settings");
  },
  setSettings(settings) {
    return invoke("set_settings", { settings });
  },
  startMacroRecording() {
    return invoke("start_macro_recording");
  },
  stopMacroRecording() {
    return invoke("stop_macro_recording");
  },
  playMacro(profileId, pid, macroId) {
    return invoke("play_macro", { profileId, pid, macroId });
  },
  checkAccessibilityPermission() {
    return invoke("check_accessibility_permission");
  },
  openAccessibilitySettings() {
    return invoke("open_accessibility_settings");
  },
};

export function toast(message, kind = "info") {
  let container = document.querySelector(".toast-container");
  if (!container) {
    container = document.createElement("div");
    container.className = "toast-container";
    document.body.appendChild(container);
  }
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = message;
  container.appendChild(el);
  setTimeout(() => el.remove(), 3200);
}

export function reportError(err) {
  const msg = err instanceof Error ? err.message : String(err);
  console.error(err);
  toast(msg, "error");
}
