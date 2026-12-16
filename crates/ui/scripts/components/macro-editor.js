/**
 * Macro Editor component — Phase G.1
 * renderMacroEditor(container, context)
 * context = { mode: "device"|"profile", profile?, pid }
 * pid is required: macros are stored in profile.devices[pid].
 */
import { api, reportError, toast } from "../api.js";
import { state } from "../state.js";
import { modal } from "./modal.js";
import { esc } from "../utils/dom.js";
import { defaultDeviceProfile } from "../utils/lighting.js";

// ─── Public entry ─────────────────────────────────────────────────────────────

export function renderMacroEditor(container, context = {}) {
  const { pid } = context;

  // Resolve the profile to operate on
  let profile = context.profile ?? null;
  if (!profile) {
    const activeId = state.get("activeProfileId");
    const profiles = state.get("profiles") ?? [];
    profile = profiles.find((p) => p.id === activeId) ?? null;
  }

  if (!profile) {
    container.innerHTML = `
      <div class="empty-state" style="padding:var(--sp-8) 0;">
        <h3>No active profile</h3>
        <p>Select a profile first — macros are stored per-profile per-device.</p>
        <button class="btn btn-secondary btn-sm" id="go-profiles">Go to Profiles</button>
      </div>`;
    container.querySelector("#go-profiles")?.addEventListener("click", () => {
      state.set("currentView", "profiles");
    });
    return;
  }

  const devProfile = profile.devices?.[pid];
  if (!devProfile) {
    container.innerHTML = `
      <div class="empty-state" style="padding:var(--sp-8) 0;">
        <h3>Device not enrolled</h3>
        <p>This device is not part of the active profile.</p>
        <button class="btn btn-primary btn-sm" id="enroll-now">Enroll</button>
      </div>`;
    container.querySelector("#enroll-now")?.addEventListener("click", async () => {
      const known = state.get("knownDeviceStates") ?? [];
      const ds = known.find((s) => (s.product_id ?? s.pid) === pid);
      const deviceProfile = defaultDeviceProfile(pid, ds);
      const updated = {
        ...profile,
        devices: { ...(profile.devices ?? {}), [pid]: deviceProfile },
        updated_at: new Date().toISOString(),
      };
      try {
        await api.saveProfile(updated);
        const profiles = state.get("profiles") ?? [];
        state.set("profiles", profiles.map((p) => (p.id === updated.id ? updated : p)));
        renderMacroEditor(container, { ...context, profile: updated });
      } catch (err) {
        reportError(err);
      }
    });
    return;
  }

  // Deep-clone the macros array as our working copy
  const workingMacros = deepClone(devProfile.macros ?? []);
  const savedMacros = deepClone(workingMacros);

  const editor = new MacroEditorUI(container, {
    profile,
    pid,
    devProfile,
    workingMacros,
    savedMacros,
  });
  editor.render();
}

// ─── Editor UI class ──────────────────────────────────────────────────────────

class MacroEditorUI {
  constructor(container, { profile, pid, devProfile, workingMacros, savedMacros }) {
    this.container = container;
    this.profile = profile;
    this.pid = pid;
    this.devProfile = devProfile;
    this.workingMacros = workingMacros;
    this.savedMacros = savedMacros;
    this.selectedIndex = workingMacros.length > 0 ? 0 : null;
    this.recording = false;
    this._destroyed = false;
  }

  isDirty() {
    return JSON.stringify(this.workingMacros) !== JSON.stringify(this.savedMacros);
  }

  render() {
    this.container.innerHTML = `
      <div class="macro-editor">
        <div class="macro-list-pane">
          <div class="macro-list-header">
            <span class="macro-list-title">Macros</span>
            <button class="btn btn-sm btn-primary" id="macro-new">New</button>
          </div>
          <div class="macro-list" id="macro-list"></div>
        </div>
        <div class="macro-detail-pane" id="macro-detail"></div>
      </div>`;

    this.container.querySelector("#macro-new").addEventListener("click", () => this.newMacro());
    this.renderList();
    this.renderDetail();
  }

  renderList() {
    const list = this.container.querySelector("#macro-list");
    if (!list) return;
    list.innerHTML = "";
    if (this.workingMacros.length === 0) {
      list.innerHTML = `<div class="macro-empty-list">No macros yet.<br>Click <strong>New</strong> to record your first one.</div>`;
      return;
    }
    this.workingMacros.forEach((m, i) => {
      const row = document.createElement("div");
      row.className = "macro-list-row" + (i === this.selectedIndex ? " active" : "");
      row.innerHTML = `
        <div class="macro-list-row-info">
          <span class="macro-list-name">${esc(m.name)}</span>
          <span class="macro-list-count">${m.events.length} events</span>
        </div>
        <button class="btn btn-icon btn-ghost macro-delete-btn" title="Delete" data-i="${i}">✕</button>`;
      row.addEventListener("click", (e) => {
        if (e.target.closest(".macro-delete-btn")) return;
        this.selectMacro(i);
      });
      row.querySelector(".macro-delete-btn").addEventListener("click", (e) => {
        e.stopPropagation();
        this.deleteMacro(i);
      });
      list.appendChild(row);
    });
  }

  renderDetail() {
    const pane = this.container.querySelector("#macro-detail");
    if (!pane) return;
    if (this.selectedIndex === null || !this.workingMacros[this.selectedIndex]) {
      pane.innerHTML = `<div class="macro-detail-empty">Select a macro from the list, or create a new one.</div>`;
      return;
    }
    const macro = this.workingMacros[this.selectedIndex];

    pane.innerHTML = `
      <div class="macro-detail-header">
        <input class="input macro-name-input" id="macro-name" value="${esc(macro.name)}" placeholder="Macro name">
        <div class="macro-detail-actions">
          <button class="btn btn-sm btn-secondary" id="macro-dup" title="Duplicate">Duplicate</button>
          <button class="btn btn-sm btn-danger" id="macro-del" title="Delete">Delete</button>
        </div>
      </div>
      <div class="macro-record-bar">
        <button class="btn btn-sm record-btn${this.recording ? " recording" : ""}" id="macro-record">
          ${this.recording ? "⏹ Stop recording" : "⏺ Record"}
        </button>
        ${this.recording ? `<span class="macro-record-hint">Press any keys now. Click Stop when done.</span>` : ""}
      </div>
      <div class="macro-timeline" id="macro-timeline"></div>
      <div class="macro-timeline-actions">
        <button class="btn btn-sm btn-ghost" id="macro-add-delay">+ Add delay</button>
      </div>
      <div class="macro-action-bar">
        <button class="btn btn-sm btn-ghost" id="macro-play" title="Play in OS (focus another window first)">▶ Play preview</button>
        <span class="macro-play-hint">Focus another window first — playback simulates real keystrokes.</span>
        <div style="flex:1"></div>
        <button class="btn btn-sm btn-ghost" id="macro-discard">Discard changes</button>
        <button class="btn btn-sm btn-primary macro-save-btn" id="macro-save">
          Save${this.isDirty() ? `<span class="dirty-dot"></span>` : ""}
        </button>
      </div>`;

    // Name input
    pane.querySelector("#macro-name").addEventListener("input", (e) => {
      macro.name = e.target.value;
      this.renderList();
      this._refreshSaveDot();
    });

    // Duplicate
    pane.querySelector("#macro-dup").addEventListener("click", () => this.duplicateMacro(this.selectedIndex));

    // Delete (header button)
    pane.querySelector("#macro-del").addEventListener("click", () => this.deleteMacro(this.selectedIndex));

    // Record toggle
    pane.querySelector("#macro-record").addEventListener("click", () => this.toggleRecord(macro));

    // Add delay
    pane.querySelector("#macro-add-delay").addEventListener("click", () => {
      macro.events.push({ type: "delay", ms: 100 });
      this.renderTimeline(macro);
      this._refreshSaveDot();
    });

    // Play
    pane.querySelector("#macro-play").addEventListener("click", () => {
      api.playMacro(this.profile.id, this.pid, macro.id).catch(reportError);
    });

    // Discard
    pane.querySelector("#macro-discard").addEventListener("click", () => this.discardChanges());

    // Save
    pane.querySelector("#macro-save").addEventListener("click", () => this.save());

    this.renderTimeline(macro);
  }

  renderTimeline(macro) {
    const timeline = this.container.querySelector("#macro-timeline");
    if (!timeline) return;
    timeline.innerHTML = "";
    if (macro.events.length === 0) {
      timeline.innerHTML = `<div class="macro-timeline-empty">No events recorded. Use Record or Add delay.</div>`;
      return;
    }
    macro.events.forEach((ev, i) => {
      const row = document.createElement("div");
      row.className = "macro-event";
      row.draggable = true;

      let inner = "";
      if (ev.type === "key_down") {
        inner = `<span class="macro-event-icon">↓</span><span class="chip">${esc(ev.key)}</span>`;
      } else if (ev.type === "key_up") {
        inner = `<span class="macro-event-icon">↑</span><span class="chip">${esc(ev.key)}</span>`;
      } else if (ev.type === "delay") {
        inner = `<span class="macro-event-icon">⏱</span>
          <input class="input macro-delay-input" type="number" min="0" step="10" max="60000"
            value="${ev.ms}" data-ev="${i}">
          <span style="color:var(--text-muted);font-size:var(--fs-sm)">ms</span>`;
      }

      row.innerHTML = `
        <div class="macro-event-body">${inner}</div>
        <div class="macro-event-move">
          <button class="btn btn-icon btn-ghost btn-sm" data-move="up" data-i="${i}" title="Move up">↑</button>
          <button class="btn btn-icon btn-ghost btn-sm" data-move="down" data-i="${i}" title="Move down">↓</button>
        </div>
        <button class="btn btn-icon btn-ghost btn-sm macro-event-remove" data-i="${i}" title="Remove">✕</button>`;

      // Delay input change
      if (ev.type === "delay") {
        row.querySelector(".macro-delay-input").addEventListener("change", (e) => {
          macro.events[i].ms = Math.max(0, parseInt(e.target.value, 10) || 0);
          this._refreshSaveDot();
        });
      }

      // Move up/down
      row.querySelectorAll("[data-move]").forEach((btn) => {
        btn.addEventListener("click", () => {
          const idx = parseInt(btn.dataset.i, 10);
          const dir = btn.dataset.move === "up" ? -1 : 1;
          const target = idx + dir;
          if (target < 0 || target >= macro.events.length) return;
          [macro.events[idx], macro.events[target]] = [macro.events[target], macro.events[idx]];
          this.renderTimeline(macro);
          this._refreshSaveDot();
        });
      });

      // Remove
      row.querySelector(".macro-event-remove").addEventListener("click", () => {
        macro.events.splice(i, 1);
        this.renderTimeline(macro);
        this._refreshSaveDot();
      });

      timeline.appendChild(row);
    });
  }

  _refreshSaveDot() {
    const saveBtn = this.container.querySelector("#macro-save");
    if (!saveBtn) return;
    const dot = saveBtn.querySelector(".dirty-dot");
    if (this.isDirty() && !dot) {
      saveBtn.insertAdjacentHTML("beforeend", `<span class="dirty-dot"></span>`);
    } else if (!this.isDirty() && dot) {
      dot.remove();
    }
  }

  selectMacro(i) {
    this.selectedIndex = i;
    this.renderList();
    this.renderDetail();
  }

  newMacro() {
    const count = this.workingMacros.length;
    const m = {
      id: crypto.randomUUID(),
      name: `Macro ${count + 1}`,
      events: [],
    };
    this.workingMacros.push(m);
    this.selectedIndex = this.workingMacros.length - 1;
    this.renderList();
    this.renderDetail();
    this._refreshSaveDot();
  }

  duplicateMacro(i) {
    const src = this.workingMacros[i];
    const copy = {
      ...deepClone(src),
      id: crypto.randomUUID(),
      name: src.name + " copy",
    };
    this.workingMacros.splice(i + 1, 0, copy);
    this.selectedIndex = i + 1;
    this.renderList();
    this.renderDetail();
    this._refreshSaveDot();
  }

  async deleteMacro(i) {
    const m = this.workingMacros[i];
    const ok = await modal({
      title: "Delete macro?",
      body: `<p>Delete macro <strong>${esc(m.name)}</strong>? This cannot be undone.</p>`,
      buttons: [
        { label: "Cancel", variant: "ghost", value: false },
        { label: "Delete", variant: "danger", value: true },
      ],
    });
    if (!ok) return;
    this.workingMacros.splice(i, 1);
    if (this.selectedIndex >= this.workingMacros.length) {
      this.selectedIndex = this.workingMacros.length > 0 ? this.workingMacros.length - 1 : null;
    }
    this.renderList();
    this.renderDetail();
    this._refreshSaveDot();
  }

  async toggleRecord(macro) {
    if (!this.recording) {
      this.recording = true;
      this.renderDetail();
      try {
        await api.startMacroRecording();
      } catch (err) {
        this.recording = false;
        this.renderDetail();
        reportError(err);
      }
    } else {
      this.recording = false;
      try {
        const result = await api.stopMacroRecording();
        if (result && Array.isArray(result.events)) {
          // If the macro had no events yet, adopt the returned id
          if (macro.events.length === 0 && result.id) {
            macro.id = result.id;
          }
          macro.events.push(...result.events);
        }
      } catch (err) {
        reportError(err);
      }
      this.renderDetail();
      this._refreshSaveDot();
    }
  }

  async save() {
    const profiles = state.get("profiles") ?? [];
    const updatedDevProfile = {
      ...this.devProfile,
      macros: deepClone(this.workingMacros),
    };
    const updatedProfile = {
      ...this.profile,
      devices: {
        ...(this.profile.devices ?? {}),
        [this.pid]: updatedDevProfile,
      },
      updated_at: new Date().toISOString(),
    };
    try {
      await api.saveProfile(updatedProfile);
      this.profile = updatedProfile;
      this.devProfile = updatedDevProfile;
      this.savedMacros = deepClone(this.workingMacros);
      state.set("profiles", profiles.map((p) => (p.id === updatedProfile.id ? updatedProfile : p)));
      toast("Macros saved");
      this._refreshSaveDot();
    } catch (err) {
      reportError(err);
    }
  }

  async discardChanges() {
    if (!this.isDirty()) return;
    const ok = await modal({
      title: "Discard changes?",
      body: `<p>Revert all unsaved macro changes?</p>`,
      buttons: [
        { label: "Cancel", variant: "ghost", value: false },
        { label: "Discard", variant: "danger", value: true },
      ],
    });
    if (!ok) return;
    // Reset working copy from saved copy
    this.workingMacros.length = 0;
    deepClone(this.savedMacros).forEach((m) => this.workingMacros.push(m));
    if (this.selectedIndex !== null && this.selectedIndex >= this.workingMacros.length) {
      this.selectedIndex = this.workingMacros.length > 0 ? 0 : null;
    }
    this.renderList();
    this.renderDetail();
  }
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

function deepClone(obj) {
  return JSON.parse(JSON.stringify(obj));
}

