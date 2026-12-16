import { state } from "../state.js";
import { api } from "../api.js";
import { renderLightingPanel } from "./lighting-panel.js";
import { renderRemapView } from "./remap-view.js";
import { renderMacroEditor } from "./macro-editor.js";
import { relativeTime } from "../utils/time.js";
import { esc, setInfoSidebar, clearInfoSidebar } from "../utils/dom.js";

const TYPE_ICONS = {
  keyboard: "⌨",
  mouse: "🖱",
};

// ─── Info sidebar ─────────────────────────────────────────────────────────────

function renderDeviceInfoSidebar(container, device) {
  const pid = device.product_id;
  const pidHex = `0x${pid.toString(16).padStart(4, "0")}`;
  const icon = TYPE_ICONS[device.device_type] || "●";
  const isConnected = (state.get("connectedDevices") ?? []).some(
    (d) => d.product_id === pid
  );

  container.innerHTML = "";

  // Title block
  const titleBlock = document.createElement("div");
  titleBlock.innerHTML = `
    <div style="font-size: 28px; margin-bottom: var(--sp-2);">${icon}</div>
    <h2 style="font-size: var(--fs-lg); margin-bottom: var(--sp-1);">${esc(device.name)}</h2>
    <div style="font-family: var(--font-mono); font-size: var(--fs-xs); color: var(--text-muted);">PID ${pidHex}</div>
  `;
  container.appendChild(titleBlock);

  // Status
  const statusSec = document.createElement("div");
  statusSec.className = "info-section";
  statusSec.innerHTML = `<div class="info-title">Status</div>`;
  const statusBadge = document.createElement("span");
  statusBadge.className = `status-badge ${isConnected ? "connected" : "disconnected"}`;
  statusBadge.textContent = isConnected ? "Connected" : "Disconnected";
  statusSec.appendChild(statusBadge);
  container.appendChild(statusSec);

  // Hardware info
  const hwSec = document.createElement("div");
  hwSec.className = "info-section";
  hwSec.innerHTML = `
    <div class="info-title">Hardware</div>
    <div class="info-kv">
      <span class="info-label">Firmware</span>
      <span class="info-value">${esc(device.firmware || "—")}</span>
    </div>
    <div class="info-kv">
      <span class="info-label">Serial</span>
      <span class="info-value">${esc(device.serial || "—")}</span>
    </div>
    <div class="info-kv">
      <span class="info-label">Type</span>
      <span class="info-value">${esc(device.device_type || "—")}</span>
    </div>
    ${device.last_seen ? `<div class="info-kv">
      <span class="info-label">Last seen</span>
      <span class="info-value">${relativeTime(device.last_seen)}</span>
    </div>` : ""}
  `;
  container.appendChild(hwSec);

  // Battery (mouse only)
  if (device.device_type === "mouse") {
    const batSec = document.createElement("div");
    batSec.className = "info-section";
    batSec.id = "info-battery-section";
    batSec.innerHTML = `<div class="info-title">Battery</div>`;
    const batKv = document.createElement("div");
    batKv.className = "info-kv";
    batKv.innerHTML = `
      <span class="info-label">Level</span>
      <span class="info-value" id="info-bat-level">—</span>
    `;
    const chargeKv = document.createElement("div");
    chargeKv.className = "info-kv";
    chargeKv.innerHTML = `
      <span class="info-label">Charging</span>
      <span class="info-value" id="info-bat-charge">—</span>
    `;
    batSec.appendChild(batKv);
    batSec.appendChild(chargeKv);
    container.appendChild(batSec);

    // Populate battery asynchronously
    const cachedStates = state.get("knownDeviceStates") ?? [];
    const ds = cachedStates.find((s) => s.product_id === pid || s.pid === pid);
    const bat = (ds && ds.battery != null) ? ds.battery : device.battery;
    if (bat != null) {
      const lvlEl = container.querySelector("#info-bat-level");
      const chgEl = container.querySelector("#info-bat-charge");
      // DeviceInfoDto carries `battery` as a bare level with a separate
      // `charging` flag; a BatteryDto-shaped value carries both.
      const charging = bat.charging ?? device.charging;
      if (lvlEl) lvlEl.textContent = `${bat.level ?? bat}%`;
      if (chgEl) chgEl.textContent = charging ? "Yes" : "No";
    } else {
      api.getBattery(pid).then((b) => {
        const lvlEl = container.querySelector("#info-bat-level");
        const chgEl = container.querySelector("#info-bat-charge");
        if (b && lvlEl) lvlEl.textContent = `${b.level}%`;
        if (b && chgEl) chgEl.textContent = b.charging ? "Yes" : "No";
      }).catch(() => {});
    }
  }
}

/**
 * Re-render the info sidebar of the device shown in detail mode, merged with
 * its latest known state. Called when `knownDeviceStates` changes.
 */
export function refreshDeviceInfoSidebar() {
  const device = state.get("activeDevice");
  const sidebar = document.getElementById("info-sidebar");
  if (!device || !sidebar) return;
  const ds = (state.get("knownDeviceStates") ?? []).find(
    (s) => (s.product_id ?? s.pid) === device.product_id
  );
  renderDeviceInfoSidebar(sidebar, ds ? { ...device, ...ds, product_id: device.product_id } : device);
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

function mergeDevices() {
  const connected = state.get("connectedDevices") ?? [];
  const known = state.get("knownDeviceStates") ?? [];
  const result = [...connected];
  for (const ds of known) {
    const pid = ds.product_id ?? ds.pid;
    if (!result.find((d) => d.product_id === pid)) {
      result.push({ ...ds, product_id: pid, _disconnected: true });
    }
  }
  return result;
}

// ─── Tab body renderers ───────────────────────────────────────────────────────

function renderTabBody(tabId, container, device) {
  container.innerHTML = "";
  const pid = device.product_id;
  if (tabId === "color") {
    renderLightingPanel(container, null, { mode: "device" });
  } else if (tabId === "remap") {
    renderRemapView(container, { pid });
  } else if (tabId === "macro") {
    renderMacroEditor(container, { mode: "device", pid });
  }
}

// Last open tab, so a re-render of the same device's detail keeps it.
let lastTab = { pid: null, tab: "color" };

// ─── Detail mode ─────────────────────────────────────────────────────────────

function renderDeviceDetail(container, device) {
  // Live device-state updates reach the sidebar through the
  // `knownDeviceStates` subscription in app.js (refreshDeviceInfoSidebar).
  setInfoSidebar(renderDeviceInfoSidebar, device);
  refreshDeviceInfoSidebar();

  container.innerHTML = "";

  // Back button
  const header = document.createElement("div");
  header.className = "device-detail-header";

  const back = document.createElement("button");
  back.className = "device-detail-back btn btn-ghost btn-sm";
  back.innerHTML = `← Back`;
  back.onclick = () => {
    state.set("activeDevice", null);
    clearInfoSidebar();
  };

  const titleEl = document.createElement("div");
  titleEl.className = "col";
  titleEl.style.gap = "2px";
  titleEl.innerHTML = `
    <div class="card-title">${esc(device.name)}</div>
    <div class="card-subtitle">PID 0x${device.product_id.toString(16).padStart(4, "0")} · ${esc(device.device_type)}</div>
  `;

  header.appendChild(back);
  header.appendChild(titleEl);
  container.appendChild(header);

  // Tab bar
  const TABS = [
    { id: "color", label: "Color" },
    { id: "remap", label: "Remap" },
    { id: "macro", label: "Macro" },
  ];

  let activeTab = lastTab.pid === device.product_id ? lastTab.tab : "color";

  const tabBar = document.createElement("div");
  tabBar.className = "tabs";

  const tabBody = document.createElement("div");
  tabBody.className = "col";
  tabBody.style.flex = "1";

  function switchTab(id) {
    activeTab = id;
    lastTab = { pid: device.product_id, tab: id };
    tabBar.querySelectorAll(".tab").forEach((t) => {
      t.classList.toggle("active", t.dataset.tab === id);
    });
    renderTabBody(id, tabBody, device);
  }

  TABS.forEach((t) => {
    const btn = document.createElement("button");
    btn.className = "tab" + (t.id === activeTab ? " active" : "");
    btn.dataset.tab = t.id;
    btn.textContent = t.label;
    btn.onclick = () => switchTab(t.id);
    tabBar.appendChild(btn);
  });

  container.appendChild(tabBar);
  container.appendChild(tabBody);

  renderTabBody(activeTab, tabBody, device);
}

// ─── List mode ────────────────────────────────────────────────────────────────

function renderDeviceListGrid(container) {
  clearInfoSidebar();
  const all = mergeDevices();

  if (all.length === 0) {
    container.innerHTML = `
      <div class="empty-state">
        <h3>No Razer peripheral detected</h3>
        <p>Connect a supported device — it will appear here automatically.</p>
      </div>
    `;
    return;
  }

  const grid = document.createElement("div");
  grid.className = "grid grid-devices";

  all.forEach((d) => {
    const isConnected = !d._disconnected;
    const card = document.createElement("div");
    card.className = "card card-hover device-card";
    const icon = TYPE_ICONS[d.device_type] || "●";
    const fw = d.firmware ? `· fw ${esc(d.firmware)}` : "";
    card.innerHTML = `
      <div class="row" style="justify-content: space-between;">
        <span class="device-type">${esc(d.device_type || "")}</span>
        <span class="status-badge ${isConnected ? "connected" : "disconnected"}">
          ${isConnected ? "Connected" : "Disconnected"}
        </span>
      </div>
      <div class="row" style="gap: var(--sp-3);">
        <div style="font-size: 28px;">${icon}</div>
        <div class="col" style="gap: 2px;">
          <div class="card-title">${esc(d.name)}</div>
          <div class="card-subtitle">PID 0x${d.product_id.toString(16).padStart(4, "0")} ${fw}</div>
        </div>
      </div>
    `;
    card.onclick = () => {
      state.set("activeDevice", d);
    };
    grid.appendChild(card);
  });

  container.appendChild(grid);
}

// ─── Public entry point ───────────────────────────────────────────────────────

export function renderDeviceList(container) {
  const device = state.get("activeDevice");
  if (device) {
    renderDeviceDetail(container, device);
  } else {
    renderDeviceListGrid(container);
  }
}
