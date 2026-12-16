import { api, reportError, toast } from "./api.js";
import { state } from "./state.js";
import { renderDeviceList } from "./components/device-list.js";
import { renderLightingPanel } from "./components/lighting-panel.js";
import { renderProfileManager } from "./components/profile-manager.js";
import { renderRemapView } from "./components/remap-view.js";
import { renderProfileSwitcher } from "./components/profile-switcher.js";
import { renderIcons } from "./icons.js";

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
      btn.onclick = () => state.set("currentView", v.id);
      container.appendChild(btn);
    });
  };
  build(nav, VIEWS);
  build(footer, FOOTER_VIEWS);
  renderIcons();
}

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
      view.innerHTML = `<div class="empty-state"><h3>Settings</h3><p>Coming soon.</p></div>`;
      break;
    case "debug":
      view.innerHTML = `<div class="empty-state"><h3>Debug</h3><p>Coming soon.</p></div>`;
      break;
  }
}

async function refreshDevices() {
  try {
    const devices = await api.getDevices();
    state.set("connectedDevices", devices);
    const active = state.get("activeDevice");
    if (active && !devices.find((d) => d.product_id === active.product_id)) {
      state.set("activeDevice", null);
    } else if (!active && devices.length > 0) {
      state.set("activeDevice", devices[0]);
    }
  } catch (err) {
    reportError(err);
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

  api.listen("device-event", (evt) => {
    refreshDevices();
    if (evt && evt.payload && evt.payload.kind === "connected") {
      toast(`Connected: ${evt.payload.name || "device"}`);
    }
  });

  api.listen("lighting-changed", () => {
    if (state.get("currentView") === "lighting") renderView();
  });
}

async function boot() {
  renderShell();
  wireEvents();
  await Promise.all([refreshDevices(), refreshProfiles()]);
  renderView();
}

boot().catch(reportError);
