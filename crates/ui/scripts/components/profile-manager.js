import { api, reportError, toast } from "../api.js";
import { state } from "../state.js";
import { currentDraft } from "./lighting-panel.js";
import { renderLightingPanel } from "./lighting-panel.js";
import { renderRemapView } from "./remap-view.js";
import { renderMacroEditor } from "./macro-editor.js";
import { relativeTime } from "../utils/time.js";
import { esc, setInfoSidebar, clearInfoSidebar } from "../utils/dom.js";
import { defaultDeviceProfile, draftToLighting, newId } from "../utils/lighting.js";

// The profile open in detail mode is `editingProfileId`; `activeProfileId` is
// the profile applied to the hardware and must not change by merely viewing.

// ─── Profile info sidebar ─────────────────────────────────────────────────────

function renderProfileInfoSidebar(container, profile, onProfileUpdate) {
  container.innerHTML = "";

  // Editable name
  const nameBlock = document.createElement("div");
  nameBlock.className = "info-section";
  nameBlock.innerHTML = `<div class="info-title">Profile</div>`;

  const nameRow = document.createElement("div");
  nameRow.className = "info-kv";
  const nameLabel = document.createElement("span");
  nameLabel.className = "info-label";
  nameLabel.textContent = "Name";
  const nameValue = document.createElement("span");
  nameValue.className = "info-value";
  nameValue.style.cursor = "pointer";
  nameValue.style.textDecoration = "underline dotted";
  nameValue.style.fontFamily = "inherit";
  nameValue.textContent = profile.name;
  nameValue.title = "Click to rename";
  nameValue.onclick = () => {
    const input = document.createElement("input");
    input.className = "input";
    input.style.fontSize = "var(--fs-xs)";
    input.style.padding = "2px var(--sp-2)";
    input.value = profile.name;
    nameRow.replaceChild(input, nameValue);
    input.focus();
    input.select();
    const commit = async () => {
      const newName = input.value.trim();
      if (newName && newName !== profile.name) {
        const updated = { ...profile, name: newName, updated_at: new Date().toISOString() };
        try {
          await api.saveProfile(updated);
          const profiles = state.get("profiles") ?? [];
          state.set("profiles", profiles.map((p) => p.id === updated.id ? updated : p));
          if (onProfileUpdate) onProfileUpdate(updated);
          nameValue.textContent = newName;
          profile = updated;
        } catch (err) { reportError(err); }
      }
      nameRow.replaceChild(nameValue, input);
    };
    input.onblur = commit;
    input.onkeydown = (e) => {
      if (e.key === "Enter") { e.preventDefault(); input.blur(); }
      if (e.key === "Escape") { nameRow.replaceChild(nameValue, input); }
    };
  };

  nameRow.appendChild(nameLabel);
  nameRow.appendChild(nameValue);
  nameBlock.appendChild(nameRow);

  const modRow = document.createElement("div");
  modRow.className = "info-kv";
  modRow.innerHTML = `
    <span class="info-label">Modified</span>
    <span class="info-value">${relativeTime(profile.updated_at)}</span>
  `;
  nameBlock.appendChild(modRow);
  container.appendChild(nameBlock);

  // Enrolled devices
  const devSection = document.createElement("div");
  devSection.className = "info-section";
  devSection.innerHTML = `<div class="info-title">Devices</div>`;

  const devList = document.createElement("div");
  devList.className = "col";
  devList.style.gap = "var(--sp-2)";

  const knownStates = state.get("knownDeviceStates") ?? [];
  const connected = state.get("connectedDevices") ?? [];

  function allKnown() {
    const all = [...connected];
    for (const ds of knownStates) {
      const pid = ds.product_id ?? ds.pid;
      if (!all.find((d) => d.product_id === pid)) {
        all.push({ ...ds, product_id: pid });
      }
    }
    return all;
  }

  function rebuildDeviceList(currentProfile) {
    devList.innerHTML = "";
    const pids = Object.keys(currentProfile.devices ?? {});
    if (pids.length === 0) {
      devList.innerHTML = `<div class="info-empty">No devices enrolled</div>`;
    } else {
      pids.forEach((pidKey) => {
        const pid = parseInt(pidKey, 10);
        const known = allKnown().find((d) => d.product_id === pid);
        const name = known?.name ?? `PID 0x${pid.toString(16).padStart(4, "0")}`;
        const row = document.createElement("div");
        row.className = "row";
        row.style.justifyContent = "space-between";
        row.style.fontSize = "var(--fs-sm)";
        const label = document.createElement("span");
        label.style.color = "var(--text-secondary)";
        label.textContent = name;
        const removeBtn = document.createElement("button");
        removeBtn.className = "btn btn-ghost btn-sm";
        removeBtn.textContent = "×";
        removeBtn.title = "Remove from profile";
        removeBtn.onclick = async () => {
          const updatedDevices = { ...currentProfile.devices };
          delete updatedDevices[pidKey];
          const updated = { ...currentProfile, devices: updatedDevices, updated_at: new Date().toISOString() };
          try {
            await api.saveProfile(updated);
            const profiles = state.get("profiles") ?? [];
            state.set("profiles", profiles.map((p) => p.id === updated.id ? updated : p));
            if (onProfileUpdate) onProfileUpdate(updated);
            rebuildDeviceList(updated);
          } catch (err) { reportError(err); }
        };
        row.appendChild(label);
        row.appendChild(removeBtn);
        devList.appendChild(row);
      });
    }
  }

  rebuildDeviceList(profile);
  devSection.appendChild(devList);

  // Add device dropdown
  const addRow = document.createElement("div");
  addRow.className = "row";
  addRow.style.marginTop = "var(--sp-2)";
  const allDevices = allKnown();
  const enrolledPids = new Set(Object.keys(profile.devices ?? {}).map(Number));
  const available = allDevices.filter((d) => !enrolledPids.has(d.product_id));
  if (available.length > 0) {
    const sel = document.createElement("select");
    sel.className = "select";
    sel.style.flex = "1";
    sel.style.fontSize = "var(--fs-sm)";
    available.forEach((d) => {
      const opt = document.createElement("option");
      opt.value = String(d.product_id);
      opt.textContent = d.name ?? `PID 0x${d.product_id.toString(16).padStart(4, "0")}`;
      sel.appendChild(opt);
    });
    const addBtn = document.createElement("button");
    addBtn.className = "btn btn-secondary btn-sm";
    addBtn.textContent = "+ Add";
    addBtn.onclick = async () => {
      const pid = parseInt(sel.value, 10);
      const ds = knownStates.find((d) => (d.product_id ?? d.pid) === pid);
      const updated = {
        ...profile,
        devices: { ...profile.devices, [String(pid)]: defaultDeviceProfile(pid, ds) },
        updated_at: new Date().toISOString(),
      };
      try {
        await api.saveProfile(updated);
        const profiles = state.get("profiles") ?? [];
        state.set("profiles", profiles.map((p) => p.id === updated.id ? updated : p));
        if (onProfileUpdate) onProfileUpdate(updated);
        rebuildDeviceList(updated);
        addRow.remove();
      } catch (err) { reportError(err); }
    };
    addRow.appendChild(sel);
    addRow.appendChild(addBtn);
    devSection.appendChild(addRow);
  }

  container.appendChild(devSection);
}

// ─── Profile detail mode ──────────────────────────────────────────────────────

// Tab and device chip of the open profile, kept across re-renders (every
// profile save re-renders the Profiles view).
let detailUi = { profileId: null, tab: "color", pid: null };

function renderProfileDetail(container, initialProfile) {
  let profile = initialProfile;

  function onProfileUpdate(updated) {
    profile = updated;
  }

  setInfoSidebar(renderProfileInfoSidebar, profile, onProfileUpdate);

  container.innerHTML = "";

  const header = document.createElement("div");
  header.className = "device-detail-header";

  const back = document.createElement("button");
  back.className = "device-detail-back btn btn-ghost btn-sm";
  back.textContent = "← Back";
  back.onclick = () => {
    clearInfoSidebar();
    state.set("editingProfileId", null);
  };

  const titleEl = document.createElement("div");
  titleEl.className = "col";
  titleEl.style.gap = "2px";
  titleEl.innerHTML = `
    <div class="card-title">${esc(profile.name)}</div>
    <div class="card-subtitle">${Object.keys(profile.devices ?? {}).length} device(s) · updated ${relativeTime(profile.updated_at)}</div>
  `;

  header.appendChild(back);
  header.appendChild(titleEl);
  container.appendChild(header);

  // Enrolled device chips
  const chipRow = document.createElement("div");
  chipRow.className = "chip-row";

  const pids = Object.keys(profile.devices ?? {}).map(Number);
  const sameProfile = detailUi.profileId === profile.id;
  let selectedPid = sameProfile && pids.includes(detailUi.pid) ? detailUi.pid : (pids[0] ?? null);
  const remember = () => { detailUi = { profileId: profile.id, tab: activeTab, pid: selectedPid }; };

  const knownDevices = [
    ...(state.get("connectedDevices") ?? []),
    ...(state.get("knownDeviceStates") ?? []).map((ds) => ({
      ...ds,
      product_id: ds.product_id ?? ds.pid,
    })),
  ];

  function buildChips() {
    chipRow.innerHTML = "";
    pids.forEach((pid) => {
      const known = knownDevices.find((d) => d.product_id === pid);
      const name = known?.name ?? `PID 0x${pid.toString(16).padStart(4, "0")}`;
      const chip = document.createElement("button");
      chip.className = "chip" + (pid === selectedPid ? " active" : "");
      chip.textContent = name;
      chip.onclick = () => {
        selectedPid = pid;
        remember();
        buildChips();
        renderTabBody(activeTab, tabBody);
      };
      chipRow.appendChild(chip);
    });
    if (pids.length === 0) {
      chipRow.innerHTML = `<span style="color: var(--text-muted); font-size: var(--fs-sm);">No devices enrolled — add one from the sidebar.</span>`;
    }
  }

  container.appendChild(chipRow);
  buildChips();

  const TABS = [
    { id: "color",  label: "Color" },
    { id: "remap",  label: "Remap" },
    { id: "macro",  label: "Macro" },
  ];
  let activeTab = sameProfile ? detailUi.tab : "color";
  remember();

  const tabBar = document.createElement("div");
  tabBar.className = "tabs";

  const tabBody = document.createElement("div");
  tabBody.className = "col";
  tabBody.style.flex = "1";

  function renderTabBody(tabId, body) {
    body.innerHTML = "";
    if (selectedPid == null) {
      body.innerHTML = `<div class="empty-state"><p>Select a device chip above.</p></div>`;
      return;
    }

    if (tabId === "color") {
      renderLightingPanel(body, null, {
        mode: "profile",
        profile,
        pid: selectedPid,
        onUpdate: (updated) => { profile = updated; onProfileUpdate(updated); },
      });
    } else if (tabId === "remap") {
      renderRemapView(body, { profileId: profile.id, pid: selectedPid });
    } else if (tabId === "macro") {
      renderMacroEditor(body, { mode: "profile", profile, pid: selectedPid });
    }
  }

  TABS.forEach((t) => {
    const btn = document.createElement("button");
    btn.className = "tab" + (t.id === activeTab ? " active" : "");
    btn.dataset.tab = t.id;
    btn.textContent = t.label;
    btn.onclick = () => {
      activeTab = t.id;
      remember();
      tabBar.querySelectorAll(".tab").forEach((b) => b.classList.toggle("active", b.dataset.tab === t.id));
      renderTabBody(t.id, tabBody);
    };
    tabBar.appendChild(btn);
  });

  container.appendChild(tabBar);
  container.appendChild(tabBody);

  renderTabBody(activeTab, tabBody);
}

// ─── Profile list mode ────────────────────────────────────────────────────────

function renderProfileList(container, actions) {
  clearInfoSidebar();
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
    const isActive = activeId === p.id;
    const card = document.createElement("div");
    card.className = "card card-hover profile-card" + (isActive ? " selected" : "");

    const deviceCount = Object.keys(p.devices ?? {}).length;
    const swatchBg = "var(--bg-tertiary)";

    card.innerHTML = `
      ${isActive ? '<div class="profile-active"></div>' : ""}
      <div class="row" style="gap: var(--sp-3);">
        <div class="color-swatch" style="background: ${swatchBg};"></div>
        <div class="col" style="gap: 2px;">
          <div class="card-title">${esc(p.name)}</div>
          <div class="card-subtitle">${deviceCount} device${deviceCount !== 1 ? "s" : ""} · ${relativeTime(p.updated_at)}</div>
        </div>
      </div>
      <div class="profile-actions">
        <button class="btn btn-primary btn-sm" data-action="apply">Apply</button>
        <button class="btn btn-secondary btn-sm" data-action="edit">Edit</button>
        <button class="btn btn-ghost btn-sm" data-action="rename">Rename</button>
        <button class="btn btn-ghost btn-sm" data-action="duplicate">Duplicate</button>
        <button class="btn btn-danger btn-sm" data-action="delete">Delete</button>
      </div>
    `;
    card.querySelectorAll("button[data-action]").forEach((btn) => {
      btn.onclick = (ev) => {
        ev.stopPropagation();
        const action = btn.dataset.action;
        if (action === "apply") applyProfile(p.id);
        else if (action === "edit") state.set("editingProfileId", p.id);
        else if (action === "rename") renameProfile(p);
        else if (action === "duplicate") duplicateProfile(p);
        else if (action === "delete") deleteProfile(p);
      };
    });
    card.onclick = () => state.set("editingProfileId", p.id);
    grid.appendChild(card);
  });

  container.appendChild(grid);
}

// ─── Public entry point ───────────────────────────────────────────────────────

export function renderProfileManager(container, actions) {
  const editingId = state.get("editingProfileId");
  if (editingId) {
    const profiles = state.get("profiles") ?? [];
    const profile = profiles.find((p) => p.id === editingId);
    if (profile) {
      renderProfileDetail(container, profile);
      return;
    }
  }
  renderProfileList(container, actions);
}

// ─── CRUD helpers ─────────────────────────────────────────────────────────────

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
    id: newId(),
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
    if (state.get("editingProfileId") === p.id) state.set("editingProfileId", null);
    state.set("profiles", await api.getProfiles());
  } catch (err) { reportError(err); }
}

function promptDialog({ title, label, initial = "", confirmLabel = "OK" }) {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";
    backdrop.innerHTML = `
      <div class="modal" role="dialog">
        <div class="modal-header"><h3>${esc(title)}</h3></div>
        <div class="modal-body">
          <div class="field">
            <label>${esc(label)}</label>
            <input class="input" id="pd-input" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="pd-cancel">Cancel</button>
          <button class="btn btn-primary" id="pd-ok">${esc(confirmLabel)}</button>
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
        <div class="modal-header"><h3>${esc(title)}</h3></div>
        <div class="modal-body"><p>${esc(message)}</p></div>
        <div class="modal-footer">
          <button class="btn btn-ghost" id="cd-cancel">Cancel</button>
          <button class="btn ${danger ? "btn-danger" : "btn-primary"}" id="cd-ok">${esc(confirmLabel)}</button>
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
              `<option value="${d.product_id}" ${d.product_id === defaultPid ? "selected" : ""}>${esc(d.name)}</option>`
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
    const d = currentDraft();
    const profile = {
      id: newId(),
      name,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      devices: {
        [String(pid)]: {
          ...defaultDeviceProfile(pid),
          lighting: draftToLighting(d),
          brightness: state.get("brightness") ?? 255,
        },
      },
    };
    try {
      await api.saveProfile(profile);
      state.set("profiles", await api.getProfiles());
      close();
      toast("Profile created");
    } catch (err) { reportError(err); }
  };
}
