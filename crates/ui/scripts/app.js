import { api, reportError, toast } from "./api.js";
import { state } from "./state.js";
import { renderDeviceList, refreshDeviceInfoSidebar } from "./components/device-list.js";
import { renderLightingPanel, isDirty, discardDraft } from "./components/lighting-panel.js";
import { renderProfileManager } from "./components/profile-manager.js";
import { renderRemapView } from "./components/remap-view.js";
import { renderProfileSwitcher } from "./components/profile-switcher.js";
import { renderIcons } from "./icons.js";
import { modal } from "./components/modal.js";
import { esc, setInfoSidebar, clearInfoSidebar } from "./utils/dom.js";
import { defaultDeviceProfile } from "./utils/lighting.js";

const VIEWS = [
  { id: "devices",  label: "Devices",  icon: "keyboard" },
  { id: "lighting", label: "Lighting", icon: "lightbulb" },
  { id: "profiles", label: "Profiles", icon: "layers" },
  { id: "remap",    label: "Remap",    icon: "replace" },
];

const FOOTER_VIEWS = [
  { id: "settings", label: "Settings", icon: "settings" },
  { id: "debug",    label: "Debug",    icon: "bug" },
];

// ─── Confirm modal (thin wrapper over modal()) ───────────────────────────────

export function confirmModal({ title, message, confirmLabel = "OK", danger = false }) {
  return modal({
    title,
    body: `<p>${esc(message)}</p>`,
    buttons: [
      { label: "Cancel", variant: "ghost", value: false },
      { label: confirmLabel, variant: danger ? "danger" : "primary", value: true },
    ],
  });
}

// ─── Info sidebar helpers (used by views) ────────────────────────────────────

export { setInfoSidebar, clearInfoSidebar };

// ─── Shell ────────────────────────────────────────────────────────────────────

function renderShell() {
  const root = document.getElementById("app");
  root.innerHTML = `
    <div class="app-layout">
      <aside class="sidebar">
        <div class="sidebar-brand">razer-kit</div>
        <nav class="sidebar-nav" id="nav"></nav>
        <div class="sidebar-profile-slot" id="profile-switcher"></div>
        <nav class="sidebar-footer-nav" id="nav-footer"></nav>
      </aside>
      <main class="content">
        <header class="content-header" id="header"></header>
        <div class="content-body" id="view"></div>
      </main>
      <aside class="info-sidebar" id="info-sidebar"></aside>
    </div>
  `;
  renderNav();
  renderProfileSwitcher(document.getElementById("profile-switcher"));
}

function renderNav() {
  const nav = document.getElementById("nav");
  const footer = document.getElementById("nav-footer");
  if (!nav || !footer) return;
  const current = state.get("currentView");
  const build = (container, views) => {
    container.innerHTML = "";
    views.forEach((v) => {
      const btn = document.createElement("button");
      btn.className = "nav-item" + (current === v.id ? " active" : "");
      btn.innerHTML = `<i data-icon="${v.icon}"></i><span>${v.label}</span>`;
      btn.onclick = () => navigateTo(v.id);
      container.appendChild(btn);
    });
  };
  build(nav, VIEWS);
  build(footer, FOOTER_VIEWS);
  renderIcons();
}

// ─── Navigation with dirty guard ─────────────────────────────────────────────

let _pendingView = null;

async function navigateTo(viewId) {
  const current = state.get("currentView");
  if (current === viewId) return;

  if (isDirty()) {
    const ok = await confirmModal({
      title: "Unsaved changes",
      message: "You have unsaved lighting changes. Discard them?",
      confirmLabel: "Discard",
      danger: true,
    });
    if (!ok) {
      // Re-highlight the correct nav item without changing view
      renderNav();
      return;
    }
    discardDraft();
  }

  clearInfoSidebar();
  state.set("currentView", viewId);
}

// ─── View renderer ────────────────────────────────────────────────────────────

function renderView() {
  renderNav();
  const view = document.getElementById("view");
  const header = document.getElementById("header");
  if (!view || !header) return;
  view.innerHTML = "";
  header.innerHTML = "";

  const current = state.get("currentView");
  const meta = [...VIEWS, ...FOOTER_VIEWS].find((v) => v.id === current);
  header.innerHTML = `<h1>${meta?.label ?? ""}</h1><div id="header-actions"></div>`;
  const actions = document.getElementById("header-actions");

  switch (current) {
    case "devices":
      renderDeviceList(view);
      break;
    case "lighting":
      renderLightingPanel(view, actions);
      break;
    case "profiles":
      renderProfileManager(view, actions);
      break;
    case "remap":
      renderRemapView(view);
      break;
    case "settings":
      clearInfoSidebar();
      view.innerHTML = `<div class="empty-state"><h3>Settings</h3><p>Coming soon.</p></div>`;
      break;
    case "debug":
      clearInfoSidebar();
      view.innerHTML = `<div class="empty-state"><h3>Debug</h3><p>Coming soon.</p></div>`;
      break;
  }
}

// ─── Data loaders ─────────────────────────────────────────────────────────────

async function refreshDevices() {
  try {
    const devices = await api.getDevices();
    state.set("connectedDevices", devices);
    const active = state.get("activeDevice");
    if (active && !devices.find((d) => d.product_id === active.product_id)) {
      state.set("activeDevice", null);
    }
  } catch (err) {
    reportError(err);
  }
}

async function refreshKnownStates() {
  try {
    const all = await api.getAllDeviceStates();
    state.set("knownDeviceStates", all ?? []);
  } catch (_) {
    // Non-fatal — backend may not yet implement this command
  }
}

async function refreshProfiles() {
  try {
    const profiles = await api.getProfiles();
    state.set("profiles", profiles);
  } catch (err) {
    reportError(err);
  }
}

async function refreshSettings() {
  try {
    const settings = await api.getSettings();
    if (settings) state.set("settings", settings);
  } catch (_) {
    // Non-fatal
  }
}

// ─── Enroll prompt ───────────────────────────────────────────────────────────

async function handleEnrollPrompt(device) {
  // Skip if "don't ask" flag is set
  if (state.get("settings")?.dont_ask_save_new_device) return;

  // Need an active profile
  const activeId = state.get("activeProfileId");
  const profiles = state.get("profiles") ?? [];
  const profile = profiles.find((p) => p.id === activeId);
  if (!profile) return;

  const pid = device.product_id ?? device.pid;

  // Skip if device is already in the profile
  if (profile.devices && profile.devices[pid]) return;

  // Build the modal body with a "don't ask again" checkbox
  const bodyEl = document.createElement("div");
  bodyEl.innerHTML = `
    <p style="margin-bottom: var(--sp-3);">
      <strong>${esc(device.name || `Device 0x${pid?.toString(16).toUpperCase()}`)}</strong>
      just connected. Add it to profile <strong>${esc(profile.name)}</strong>?
    </p>
    <label style="display:flex;align-items:center;gap:var(--sp-2);font-size:var(--fs-sm);color:var(--text-secondary);">
      <input type="checkbox" id="enroll-dont-ask" style="accent-color:var(--accent);">
      Don't ask again
    </label>
  `;

  const result = await modal({
    title: "Enroll in profile?",
    body: bodyEl,
    buttons: [
      { label: "Skip", variant: "ghost", value: "skip" },
      { label: "Enroll", variant: "primary", value: "enroll" },
    ],
    dismissOnBackdrop: true,
  });

  const dontAsk = bodyEl.querySelector("#enroll-dont-ask")?.checked ?? false;

  if (dontAsk) {
    try {
      // Start from the backend's current settings: the cached copy holds the
      // boot-time active_profile_id and would overwrite a later Apply.
      const current = (await api.getSettings()) ?? state.get("settings") ?? {};
      const newSettings = { ...current, dont_ask_save_new_device: true };
      await api.setSettings(newSettings);
      state.set("settings", newSettings);
    } catch (err) {
      reportError(err);
    }
  }

  if (result !== "enroll") return;

  // The profile may have changed while the modal was open; build on the latest.
  const latest = (state.get("profiles") ?? []).find((p) => p.id === profile.id) ?? profile;

  // Build a DeviceProfile for this pid from knownDeviceStates if available
  const known = state.get("knownDeviceStates") ?? [];
  const ds = known.find((s) => (s.product_id ?? s.pid) === pid);
  const deviceProfile = defaultDeviceProfile(pid, ds);

  const updatedProfile = {
    ...latest,
    devices: { ...(latest.devices ?? {}), [pid]: deviceProfile },
    updated_at: new Date().toISOString(),
  };

  try {
    await api.saveProfile(updatedProfile);
    const updatedProfiles = (state.get("profiles") ?? []).map((p) =>
      p.id === updatedProfile.id ? updatedProfile : p
    );
    state.set("profiles", updatedProfiles);
    toast(`Device enrolled in profile "${profile.name}"`);
  } catch (err) {
    reportError(err);
  }
}

// ─── Event wiring ─────────────────────────────────────────────────────────────

function wireEvents() {
  state.subscribe("currentView", renderView);
  state.subscribe("connectedDevices", () => {
    if (state.get("currentView") === "devices") renderView();
  });
  state.subscribe("activeDevice", () => {
    const view = state.get("currentView");
    if (view === "devices" || view === "lighting") renderView();
  });
  state.subscribe("profiles", () => {
    const slot = document.getElementById("profile-switcher");
    if (slot) renderProfileSwitcher(slot);
    if (state.get("currentView") === "profiles") renderView();
  });
  state.subscribe("activeProfileId", () => {
    const slot = document.getElementById("profile-switcher");
    if (slot) renderProfileSwitcher(slot);
    const view = state.get("currentView");
    if (view === "profiles" || view === "remap") renderView();
  });
  state.subscribe("knownDeviceStates", () => {
    if (state.get("currentView") !== "devices") return;
    // In a device's detail view only the info sidebar shows this data;
    // re-rendering the whole view would reset the open tab and editors.
    if (state.get("activeDevice")) refreshDeviceInfoSidebar();
    else renderView();
  });
  state.subscribe("editingProfileId", () => {
    if (state.get("currentView") === "profiles") renderView();
  });

  api.listen("device-event", async (evt) => {
    await refreshDevices();
    await refreshKnownStates();
    const payload = evt?.payload;
    if (payload?.kind === "connected") {
      toast(`Connected: ${payload.name || "device"}`);
      await handleEnrollPrompt(payload);
    }
  });

  api.listen("device-state-changed", (evt) => {
    const payload = evt?.payload;
    if (!payload) return;
    const known = state.get("knownDeviceStates") ?? [];
    const pid = payload.product_id ?? payload.pid;
    const idx = known.findIndex((d) => (d.product_id ?? d.pid) === pid);
    if (idx >= 0) {
      const updated = [...known];
      updated[idx] = { ...updated[idx], ...payload };
      state.set("knownDeviceStates", updated);
    } else {
      state.set("knownDeviceStates", [...known, payload]);
    }
  });

  api.listen("lighting-changed", () => {
    // The tray also wrote the change into the active profile.
    refreshProfiles();
    if (state.get("currentView") === "lighting") renderView();
  });
}

// ─── Accessibility permission check ──────────────────────────────────────────

let _accessibilityCheckedThisSession = false;

async function checkAccessibility() {
  if (_accessibilityCheckedThisSession) return;
  _accessibilityCheckedThisSession = true;
  try {
    const granted = await api.checkAccessibilityPermission();
    if (!granted) {
      const bodyEl = document.createElement("div");
      bodyEl.innerHTML = `
        <p style="color:var(--text-secondary);font-size:var(--fs-md);">
          razer-kit needs Accessibility access to intercept remapped keys and
          play macros. Open
          <strong>System Settings → Privacy &amp; Security → Accessibility</strong>
          and enable razer-kit.
        </p>
      `;
      const result = await modal({
        title: "Accessibility permission required",
        body: bodyEl,
        buttons: [
          { label: "Later", variant: "ghost", value: "later" },
          { label: "Open Settings", variant: "primary", value: "open" },
        ],
      });
      if (result === "open") {
        api.openAccessibilitySettings().catch(() => {});
      }
    }
  } catch (_) {
    // Non-fatal — bridge may not be available in browser preview
  }
}

// ─── Boot ─────────────────────────────────────────────────────────────────────

async function boot() {
  renderShell();
  wireEvents();
  await Promise.all([
    refreshDevices(),
    refreshProfiles(),
    refreshKnownStates(),
    refreshSettings(),
  ]);
  // Restore the profile the backend auto-applied at startup.
  const savedActive = state.get("settings")?.active_profile_id;
  if (savedActive && !state.get("activeProfileId")) state.set("activeProfileId", savedActive);
  renderView();
  await checkAccessibility();
}


boot().catch(reportError);
