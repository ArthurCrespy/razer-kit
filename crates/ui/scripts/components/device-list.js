import { state } from "../state.js";

const TYPE_ICONS = {
  keyboard: "⌨️",
  mouse: "🖱️",
};

export function renderDeviceList(container) {
  const devices = state.get("connectedDevices");
  const active = state.get("activeDevice");

  if (!devices || devices.length === 0) {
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

  devices.forEach((d) => {
    const card = document.createElement("div");
    const selected = active && active.product_id === d.product_id;
    card.className = "card card-hover device-card" + (selected ? " selected" : "");
    const icon = TYPE_ICONS[d.device_type] || "●";
    const fw = d.firmware ? `· fw ${d.firmware}` : "";
    card.innerHTML = `
      <div class="row" style="justify-content: space-between;">
        <span class="device-type">${d.device_type}</span>
        <span class="status-badge connected">Connected</span>
      </div>
      <div class="row" style="gap: var(--sp-3);">
        <div style="font-size: 28px;">${icon}</div>
        <div class="col" style="gap: 2px;">
          <div class="card-title">${escapeHtml(d.name)}</div>
          <div class="card-subtitle">PID 0x${d.product_id.toString(16).padStart(4, "0")} ${fw}</div>
        </div>
      </div>
    `;
    card.onclick = () => {
      state.set("activeDevice", d);
      state.set("currentView", "lighting");
    };
    grid.appendChild(card);
  });

  container.appendChild(grid);
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}
