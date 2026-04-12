import { api, reportError, toast } from "../api.js";
import { state } from "../state.js";
import { currentDraft } from "./lighting-panel.js";

export function renderProfileManager(container, actions) {
  const profiles = state.get("profiles") ?? [];
  const activeId = state.get("activeProfileId");
  const devices = state.get("connectedDevices") ?? [];

  if (actions) {
    const btn = document.createElement("button");
    btn.className = "btn btn-primary";
    btn.textContent = "+ New profile";
    btn.onclick = () => openCreateDialog(devices);
    actions.appendChild(btn);
  }

  if (profiles.length === 0) {
    container.innerHTML = `
      <div class="empty-state">
        <h3>No profiles saved</h3>
        <p>Create a profile to persist lighting and device settings.</p>
      </div>
    `;
    return;
  }

  const grid = document.createElement("div");
  grid.className = "grid grid-profiles";

  profiles.forEach((p) => {
    const card = document.createElement("div");
    const isActive = activeId === p.id;
    card.className = "card card-hover profile-card" + (isActive ? " selected" : "");
    const deviceName =
      devices.find((d) => d.product_id === p.device_pid)?.name ||
      `PID 0x${(p.device_pid ?? 0).toString(16).padStart(4, "0")}`;
    const swatchBg = p.effect && p.effect !== "none"
      ? `rgb(${p.r ?? 0}, ${p.g ?? 0}, ${p.b ?? 0})`
      : "var(--bg-tertiary)";
    card.innerHTML = `
      ${isActive ? '<div class="profile-active"></div>' : ""}
      <div class="row" style="gap: var(--sp-3);">
        <div class="color-swatch" style="background: ${swatchBg};"></div>
        <div class="col" style="gap: 2px;">
          <div class="card-title">${escape(p.name)}</div>
          <div class="card-subtitle">${escape(deviceName)}</div>
        </div>
      </div>
      <div class="profile-actions">
        <button class="btn btn-secondary btn-sm" data-action="apply">Apply</button>
        <button class="btn btn-danger btn-sm" data-action="delete">Delete</button>
        <button class="btn btn-ghost btn-sm" data-action="rename">Rename</button>
        <button class="btn btn-ghost btn-sm" data-action="duplicate">Duplicate</button>
      </div>
    `;
    card.querySelectorAll("button[data-action]").forEach((btn) => {
      btn.onclick = (ev) => {
        ev.stopPropagation();
        const action = btn.dataset.action;
        if (action === "apply") applyProfile(p.id);
        else if (action === "rename") renameProfile(p);
        else if (action === "duplicate") duplicateProfile(p);
        else if (action === "delete") deleteProfile(p);
      };
    });
    grid.appendChild(card);
  });

  container.appendChild(grid);
}

async function applyProfile(id) {
  try {
    await api.applyProfile(id);
    state.set("activeProfileId", id);
    toast("Profile applied");
  } catch (err) { reportError(err); }
}

async function renameProfile(p) {
  const name = await promptDialog({
    title: "Rename profile",
    label: "Name",
    initial: p.name,
    confirmLabel: "Save",
  });
  if (!name || name === p.name) return;
  try {
    await api.saveProfile({ ...p, name });
    state.set("profiles", await api.getProfiles());
  } catch (err) { reportError(err); }
}

async function duplicateProfile(p) {
  const copy = {
    ...p,
    id: crypto.randomUUID ? crypto.randomUUID() : String(Date.now()),
    name: `${p.name} (copy)`,
  };
  try {
    await api.saveProfile(copy);
    state.set("profiles", await api.getProfiles());
  } catch (err) { reportError(err); }
}

async function deleteProfile(p) {
  const ok = await confirmDialog({
    title: "Delete profile",
    message: `Delete profile "${p.name}"? This cannot be undone.`,
    confirmLabel: "Delete",
    danger: true,
  });
  if (!ok) return;
  try {
    await api.deleteProfile(p.id);
    if (state.get("activeProfileId") === p.id) state.set("activeProfileId", null);
    state.set("profiles", await api.getProfiles());
  } catch (err) { reportError(err); }
}

function promptDialog({ title, label, initial = "", confirmLabel = "OK" }) {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";
    backdrop.innerHTML = `
      <div class="modal" role="dialog">
        <div class="modal-header"><h3>${escape(title)}</h3></div>
        <div class="modal-body">
          <div class="field">
            <label>${escape(label)}</label>
            <input class="input" id="pd-input" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="pd-cancel">Cancel</button>
          <button class="btn btn-primary" id="pd-ok">${escape(confirmLabel)}</button>
        </div>
      </div>
    `;
    const close = (v) => { backdrop.remove(); resolve(v); };
    backdrop.onclick = (e) => { if (e.target === backdrop) close(null); };
    document.body.appendChild(backdrop);
    const input = backdrop.querySelector("#pd-input");
    input.value = initial;
    input.focus();
    input.select();
    input.onkeydown = (e) => {
      if (e.key === "Enter") close(input.value.trim());
      if (e.key === "Escape") close(null);
    };
    backdrop.querySelector("#pd-cancel").onclick = () => close(null);
    backdrop.querySelector("#pd-ok").onclick = () => close(input.value.trim());
  });
}

function confirmDialog({ title, message, confirmLabel = "OK", danger = false }) {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";
    backdrop.innerHTML = `
      <div class="modal" role="dialog">
        <div class="modal-header"><h3>${escape(title)}</h3></div>
        <div class="modal-body"><p>${escape(message)}</p></div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="cd-cancel">Cancel</button>
          <button class="btn ${danger ? "btn-danger" : "btn-primary"}" id="cd-ok">${escape(confirmLabel)}</button>
        </div>
      </div>
    `;
    const close = (v) => { backdrop.remove(); resolve(v); };
    backdrop.onclick = (e) => { if (e.target === backdrop) close(false); };
    document.body.appendChild(backdrop);
    backdrop.querySelector("#cd-cancel").onclick = () => close(false);
    backdrop.querySelector("#cd-ok").onclick = () => close(true);
  });
}

function openCreateDialog(devices) {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const active = state.get("activeDevice");
  const defaultPid = active?.product_id ?? devices[0]?.product_id ?? 0;

  backdrop.innerHTML = `
    <div class="modal" role="dialog">
      <div class="modal-header">
        <h3>New profile</h3>
      </div>
      <div class="modal-body">
        <div class="field">
          <label>Name</label>
          <input class="input" id="pf-name" placeholder="My profile" />
        </div>
        <div class="field">
          <label>Target device</label>
          <select class="select" id="pf-device">
            ${devices.map((d) =>
              `<option value="${d.product_id}" ${d.product_id === defaultPid ? "selected" : ""}>${escape(d.name)}</option>`
            ).join("") || `<option value="${defaultPid}">No device detected</option>`}
          </select>
        </div>
      </div>
      <div class="modal-footer">
        <button class="btn btn-ghost" id="pf-cancel">Cancel</button>
        <button class="btn btn-primary" id="pf-save">Create</button>
      </div>
    </div>
  `;

  const close = () => backdrop.remove();
  backdrop.onclick = (e) => { if (e.target === backdrop) close(); };
  document.body.appendChild(backdrop);
  backdrop.querySelector("#pf-name").focus();

  backdrop.querySelector("#pf-cancel").onclick = close;
  backdrop.querySelector("#pf-save").onclick = async () => {
    const name = backdrop.querySelector("#pf-name").value.trim();
    if (!name) return;
    const pid = parseInt(backdrop.querySelector("#pf-device").value, 10);
    const draft = currentDraft();
    const profile = {
      id: crypto.randomUUID ? crypto.randomUUID() : String(Date.now()),
      name,
      device_pid: pid,
      effect: draft.effect,
      r: draft.color1[0],
      g: draft.color1[1],
      b: draft.color1[2],
      brightness: state.get("brightness") ?? 255,
    };
    try {
      await api.saveProfile(profile);
      state.set("profiles", await api.getProfiles());
      close();
      toast("Profile created");
    } catch (err) { reportError(err); }
  };
}

function escape(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}
