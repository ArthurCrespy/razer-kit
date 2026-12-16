import { api, reportError } from "./api.js";
import { loadLayouts, selectLayout } from "./components/deck.js";
import { confirmDialog, openDialog } from "./components/dialog.js";
import { openProfileMenu, profilePickerHtml } from "./components/profile-picker.js";
import { icon } from "./icons.js";
import {
  activeProfile, connectedDevice, currentPid, deviceName, findProfile, followActiveProfile, followBrightnessKeys, isKeyboard,
  knownState, refreshProfiles, selectDevice, storeProfile, syncDraft, syncSelection,
} from "./session.js";
import { state } from "./state.js";
import { esc, onAction, setHtml } from "./utils/dom.js";
import { defaultDeviceProfile } from "./utils/lighting.js";
import { mountDevice } from "./views/device.js";
import { mountLighting } from "./views/lighting.js";
import { mountMacros } from "./views/macros.js";
import { mountNoDevice } from "./views/no-device.js";
import { mountProfiles } from "./views/profiles.js";
import { mountRemap } from "./views/remap.js";
import { mountSettings } from "./views/settings.js";

const VIEWS = {
  device: { label: "Device", mount: mountDevice, needsDevice: true },
  lighting: { label: "Lighting", mount: mountLighting, needsDevice: true },
  remap: { label: "Remap", mount: mountRemap, needsDevice: true },
  macros: { label: "Macros", mount: mountMacros, needsDevice: true },
  profiles: { label: "Profiles", mount: mountProfiles },
  settings: { label: "Settings", mount: mountSettings },
};

// ─── Shell ────────────────────────────────────────────────────────────────────

function navItemHtml(id) {
  const current = state.get("currentView") === id ? ' aria-current="page"' : "";
  return `<button type="button" class="rk-nav-item" data-action="navigate" data-value="${id}" data-focus="nav-${id}"${current}>${icon(id)}${VIEWS[id].label}</button>`;
}

function devicesHtml() {
  const selected = currentPid();
  const pids = state.get("connectedDevices").map((d) => d.product_id);
  // A profile can be edited while its device is unplugged.
  if (selected != null && !pids.includes(selected)) pids.push(selected);
  if (!pids.length) {
    return `<button type="button" class="rk-device rk-device-empty" data-action="navigate" data-value="lighting">${icon("plus")}Plug in a device</button>`;
  }
  const current = state.get("currentView") === "device" ? "page" : "true";
  return pids.map((pid) => `
    <button type="button" class="rk-device ${pid === selected ? "" : "app-device-idle"}" data-action="device" data-value="${pid}" data-focus="device-${pid}"${pid === selected ? ` aria-current="${current}"` : ""}>
      ${icon(isKeyboard(pid) ? "keyboard" : "mouse")}
      <span class="app-grow">${esc(deviceName(pid))}</span>
      ${connectedDevice(pid) ? '<span class="rk-dot" role="img" aria-label="Connected"></span>' : '<span class="app-muted">Unplugged</span>'}
    </button>
  `).join("");
}

function renderSidebar() {
  const version = state.get("appInfo")?.version;
  setHtml(document.getElementById("sidebar"), `
    <div class="rk-sidebar-head">
      <span class="rk-wordmark">razer<b>·</b>kit</span>
      <span class="rk-version">${version ? `v${esc(version)}` : ""}</span>
    </div>
    <div class="app-devices">
      <span class="rk-overline">Profile</span>
      ${profilePickerHtml()}
    </div>
    <div class="app-devices">
      <span class="rk-overline">Devices</span>
      ${devicesHtml()}
    </div>
    <div class="rk-nav">${["lighting", "remap", "macros", "profiles"].map(navItemHtml).join("")}</div>
    <div class="rk-sidebar-foot">
      ${navItemHtml("settings")}
      <span class="rk-sticker">Offline. No account. Ever.</span>
    </div>
  `);
}

function renderShell() {
  document.getElementById("app").innerHTML = `
    <div class="app-shell">
      <nav class="rk-sidebar app-sidebar" id="sidebar" aria-label="Main"></nav>
      <main class="app-main" id="view"></main>
    </div>
  `;
  onAction(document.getElementById("sidebar"), {
    navigate: (el) => state.set("currentView", el.dataset.value),
    "pick-profile": openProfileMenu,
    device: async (el) => {
      const pid = Number(el.dataset.value);
      if (pid === currentPid() && state.get("editingProfileId") == null) {
        state.set("currentView", "device");
        return;
      }
      if (!(await selectDevice(pid))) return;
      if (!VIEWS[state.get("currentView")].needsDevice) state.set("currentView", "lighting");
    },
  });
}

// ─── Views ────────────────────────────────────────────────────────────────────

let mounted = { id: null, view: null };

function renderView() {
  const current = state.get("currentView");
  const id = VIEWS[current].needsDevice && currentPid() == null ? "no-device" : current;
  if (mounted.id === id) {
    mounted.view.render();
    return;
  }
  mounted.view?.destroy();
  const root = document.createElement("div");
  root.className = "app-view";
  document.getElementById("view").replaceChildren(root);
  window.scrollTo(0, 0);
  mounted = { id, view: (VIEWS[id]?.mount ?? mountNoDevice)(root) };
}

let renderQueued = false;

function scheduleRender() {
  if (renderQueued) return;
  renderQueued = true;
  queueMicrotask(() => {
    renderQueued = false;
    applyLayout();
    renderSidebar();
    renderView();
  });
}

// ─── Theme ────────────────────────────────────────────────────────────────────

const prefersDark = window.matchMedia("(prefers-color-scheme: dark)");

function applyTheme() {
  const { theme } = state.get("settings");
  document.documentElement.dataset.theme = theme === "system" ? (prefersDark.matches ? "dark" : "light") : theme;
}

const applyLayout = () => selectLayout(knownState(currentPid())?.keyboard_layout);

// ─── Data ─────────────────────────────────────────────────────────────────────

async function refreshDevices() {
  const [connected, known] = await Promise.all([api.getDevices(), api.getAllDeviceStates()]);
  state.set("connectedDevices", connected);
  state.set("knownDeviceStates", known);
}

async function refreshAccessibility() {
  state.set("accessibilityGranted", await api.checkAccessibilityPermission());
}

// ─── Prompts ──────────────────────────────────────────────────────────────────

async function promptEnroll(pid) {
  const profile = activeProfile();
  if (!profile || profile.devices?.[pid] || state.get("settings").dont_ask_save_new_device) return;

  const { confirmed, dialog } = await openDialog({
    title: `${deviceName(pid)} connected`,
    connected: true,
    body: `
      <p>Add it to the <strong>${esc(profile.name)}</strong> profile so its lighting and mappings are saved?</p>
      <label class="app-inline"><input type="checkbox" name="dontAsk" class="app-checkbox"> Don't ask again</label>
    `,
    dismissLabel: "Skip",
    confirmLabel: "Add to profile",
  });
  if (dialog.elements.dontAsk.checked) {
    state.set("settings", await api.updateSettings({ dont_ask_save_new_device: true }));
  }
  // The profile may have changed while the dialog was open.
  const latest = findProfile(profile.id);
  if (!confirmed || !latest || latest.devices?.[pid]) return;
  await storeProfile({ ...latest, devices: { ...latest.devices, [pid]: defaultDeviceProfile(pid, knownState(pid)) } });
  syncDraft();
}

async function promptAccessibility() {
  if (state.get("accessibilityGranted") || state.get("appInfo")?.os !== "macos") return;
  const open = await confirmDialog({
    title: "Allow Accessibility access",
    message: "razer-kit needs it to remap keys and play macros. Enable razer-kit in System Settings, Privacy & Security, Accessibility.",
    dismissLabel: "Later",
    confirmLabel: "Open System Settings",
  });
  if (open) await api.openAccessibilitySettings();
}

// ─── Boot ─────────────────────────────────────────────────────────────────────

const BRIGHTNESS_POLL_MS = 1000;

const guard = (fn) => (event) => Promise.resolve(fn(event?.payload)).catch(reportError);

function wireEvents() {
  [
    "currentView", "connectedDevices", "knownDeviceStates", "selectedPid", "profiles", "activeProfileId",
    "editingProfileId", "settings", "appInfo", "accessibilityGranted",
  ].forEach((key) => state.subscribe(key, scheduleRender));
  state.subscribe("settings", applyTheme);
  prefersDark.addEventListener("change", applyTheme);
  window.addEventListener("focus", guard(refreshAccessibility));
  window.addEventListener("focus", followBrightnessKeys);
  setInterval(() => {
    if (!document.hidden) followBrightnessKeys();
  }, BRIGHTNESS_POLL_MS);

  api.listen("device-event", guard(async (payload) => {
    await refreshDevices();
    syncSelection();
    if (payload.kind === "connected") await promptEnroll(payload.product_id);
  }));

  api.listen("device-state-changed", guard((payload) => {
    const known = state.get("knownDeviceStates");
    const exists = known.some((d) => d.pid === payload.pid);
    state.set("knownDeviceStates", exists
      ? known.map((d) => (d.pid === payload.pid ? { ...d, ...payload } : d))
      : [...known, payload]);
    syncDraft();
  }));

  // The tray also wrote the change into the active profile.
  api.listen("lighting-changed", guard(async () => {
    await Promise.all([refreshProfiles(), refreshDevices()]);
    syncDraft();
  }));

  api.listen("profile-applied", guard((payload) => followActiveProfile(payload.profile_id)));
}

async function boot() {
  applyTheme();
  await loadLayouts();
  renderShell();
  const results = await Promise.allSettled([
    api.getSettings().then((settings) => {
      state.set("settings", settings);
      state.set("activeProfileId", settings.active_profile_id);
    }),
    api.getAppInfo().then((info) => state.set("appInfo", info)),
    refreshDevices(),
    refreshProfiles(),
    refreshAccessibility(),
  ]);
  results.filter((r) => r.status === "rejected").forEach((r) => reportError(r.reason));
  applyTheme();
  syncSelection();
  applyLayout();
  wireEvents();
  renderSidebar();
  renderView();
  await promptAccessibility();
}

boot().catch(reportError);
