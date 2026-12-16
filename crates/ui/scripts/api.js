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
  setEffect(pid, params) {
    const {
      effect,
      r = 0, g = 0, b = 0,
      r2 = 0, g2 = 0, b2 = 0,
      speed = 1, direction = 1, colorMode = 1,
    } = params;
    return invoke("set_lighting_effect", {
      pid, effect, r, g, b, r2, g2, b2,
      speed, direction, colorMode,
    });
  },
  setBrightness(pid, level) {
    return invoke("set_brightness", { pid, level });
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
