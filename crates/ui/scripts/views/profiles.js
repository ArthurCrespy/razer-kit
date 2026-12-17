import { api, reportError } from "../api.js";
import { confirmDialog, promptDialog } from "../components/dialog.js";
import { noProfileHtml, pageHeaderHtml } from "../components/page-header.js";
import { badgeHtml, factsHtml } from "../components/rows.js";
import { icon } from "../icons.js";
import {
  applyProfile, createProfile, deviceName, editProfile, findProfile, isKeyboard, knownState, refreshProfiles, storeProfile,
  syncDraft,
} from "../session.js";
import { state } from "../state.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { newId } from "../utils/id.js";
import { defaultDeviceProfile, effectById, levelToPercent } from "../utils/lighting.js";
import { ledStrip } from "../utils/preview.js";
import { relativeTime } from "../utils/time.js";

const deviceProfiles = (profile) => Object.values(profile.devices ?? {});

const counts = (devices) => {
  const total = (key) => devices.reduce((sum, d) => sum + d[key].length, 0);
  return [["Mappings", total("key_mappings")], ["Macros", total("macros")]];
};

export function mountProfiles(root) {
  let selectedId = state.get("editingProfileId") ?? state.get("activeProfileId");

  const selected = () => findProfile(selectedId) ?? findProfile(state.get("activeProfileId")) ?? state.get("profiles")[0] ?? null;

  function cardHtml(profile) {
    const devices = deviceProfiles(profile);
    const [main] = devices;
    const opacity = main ? (0.35 + levelToPercent(main.brightness) / 155).toFixed(2) : 1;
    return `
      <button type="button" class="rk-profile app-profile" data-action="select" data-value="${esc(profile.id)}" data-focus="profile-${esc(profile.id)}" ${pressed(profile.id === selected().id)}>
        <span class="rk-ledstrip" aria-hidden="true">
          ${ledStrip(main?.lighting).map((color) => `<span style="background: ${color ?? "var(--led-unlit)"}; opacity: ${color ? opacity : 1}"></span>`).join("")}
        </span>
        <span class="app-profile-name"><b>${esc(profile.name)}</b></span>
        ${factsHtml([["Effect", main ? effectById(main.lighting.type).label : ""], ...counts(devices)])}
      </button>
    `;
  }

  function deviceHtml(device) {
    return `
      <div class="app-profile-device">
        ${icon(isKeyboard(device.pid) ? "keyboard" : "mouse", 20)}
        <span class="app-profile-device-text">
          <b>${esc(deviceName(device.pid))}</b>
          ${factsHtml([
            ["Effect", effectById(device.lighting.type).label],
            ["Brightness", `${levelToPercent(device.brightness)}%`],
            ...counts([device]),
          ])}
        </span>
        <button type="button" class="rk-btn rk-btn-sm" data-action="edit" data-value="${device.pid}" data-focus="edit-${device.pid}">Edit</button>
        <button type="button" class="rk-btn rk-btn-sm rk-btn-danger-outline" data-action="remove-device" data-value="${device.pid}">Remove</button>
      </div>
    `;
  }

  function detailsHtml(profile) {
    const active = profile.id === state.get("activeProfileId");
    const missing = state.get("connectedDevices").filter((d) => !profile.devices?.[d.product_id]);
    const tool = (action, label, glyph, danger = "") =>
      `<button type="button" class="rk-icon-btn ${danger}" data-action="${action}" data-focus="${action}" aria-label="${label}">${icon(glyph)}</button>`;
    return `
      <section class="rk-card" aria-label="Profile details">
        <div class="rk-actions">
          <h2 class="app-section-title">${esc(profile.name)}</h2>
          <span class="app-grow"></span>
          ${tool("rename", "Rename", "pencil")}
          ${tool("duplicate", "Duplicate", "copy")}
          ${tool("export", "Export JSON", "export")}
          ${tool("delete", "Delete profile", "trash", "rk-icon-btn-danger")}
          <button type="button" class="rk-btn" data-action="apply" data-focus="apply"${active ? " disabled" : ""}>${active ? "Active" : "Apply"}</button>
        </div>
        <div class="app-control">
          <h3 class="rk-overline app-overline">Devices</h3>
          ${deviceProfiles(profile).map(deviceHtml).join("")}
          ${missing.map((d) => `
            <button type="button" class="rk-device rk-device-empty app-add-device" data-action="add-device" data-value="${d.product_id}">
              ${icon("plus")}Add ${esc(deviceName(d.product_id))}
            </button>`).join("")}
          ${deviceProfiles(profile).length || missing.length ? "" : '<p class="app-note">No device in this profile. Plug one in to add it.</p>'}
        </div>
        <div class="app-file">
          ${icon("file", 14)}
          <span class="app-path">${esc(profile.id)}.json</span>
          <span class="app-grow"></span>
          ${badgeHtml("neutral", `Modified ${relativeTime(profile.updated_at)}`)}
          <button type="button" class="rk-btn rk-btn-sm" data-action="reveal" data-focus="reveal">Reveal in files</button>
        </div>
      </section>
    `;
  }

  function render() {
    const profile = selected();
    setHtml(root, `
      ${pageHeaderHtml("Profiles", `
        <button type="button" class="rk-btn" data-action="import" data-focus="import">Import</button>
        <button type="button" class="rk-btn rk-btn-primary" data-action="export-all" data-focus="export-all"${profile ? "" : " disabled"}>Export</button>
      `, `<button type="button" class="rk-btn" data-action="new-profile" data-focus="new-profile">${icon("plus")}New profile</button>`)}
      ${profile ? `
        <div class="app-profiles">${state.get("profiles").map(cardHtml).join("")}</div>
        ${detailsHtml(profile)}
      ` : noProfileHtml("A profile keeps the lighting, mappings and macros of your devices.")}
    `);
  }

  const guard = (fn) => async (el) => {
    try {
      await fn(el, selected());
    } catch (err) {
      reportError(err);
    }
  };

  async function store(profile) {
    await storeProfile(profile);
    syncDraft();
  }

  onAction(root, {
    "new-profile": async () => {
      const id = await createProfile();
      if (!id) return;
      selectedId = id;
      render();
    },
    import: guard(async () => {
      const profile = await api.importProfile();
      if (!profile) return;
      selectedId = profile.id;
      await refreshProfiles();
    }),
    select: (el) => {
      selectedId = el.dataset.value;
      render();
    },
    rename: guard(async (_, profile) => {
      const name = await promptDialog({ title: "Rename profile", initial: profile.name, confirmLabel: "Rename" });
      if (name && name !== profile.name) await store({ ...profile, name });
    }),
    duplicate: guard(async (_, profile) => {
      const id = newId();
      selectedId = id;
      await store({ ...profile, id, name: `${profile.name} copy`, created_at: new Date().toISOString() });
    }),
    "export-all": guard(() => api.exportAllProfiles()),
    export: guard((_, profile) => api.exportProfile(profile.id)),
    delete: guard(async (_, profile) => {
      const ok = await confirmDialog({
        title: `Delete ${profile.name}?`,
        message: "Its file is removed from the config folder.",
        confirmLabel: "Delete profile",
        danger: true,
      });
      if (!ok) return;
      await api.deleteProfile(profile.id);
      if (state.get("editingProfileId") === profile.id) state.set("editingProfileId", null);
      if (state.get("activeProfileId") === profile.id) state.set("activeProfileId", null);
      await refreshProfiles();
      syncDraft();
    }),
    apply: (_el) => applyProfile(selected().id),
    edit: async (el) => {
      if (await editProfile(selected().id, Number(el.dataset.value))) state.set("currentView", "lighting");
    },
    "add-device": guard((el, profile) => {
      const pid = Number(el.dataset.value);
      return store({ ...profile, devices: { ...profile.devices, [pid]: defaultDeviceProfile(pid, knownState(pid)) } });
    }),
    "remove-device": guard(async (el, profile) => {
      const pid = Number(el.dataset.value);
      const ok = await confirmDialog({
        title: `Remove ${deviceName(pid)} from ${profile.name}?`,
        message: "Its lighting, mappings and macros in this profile are deleted.",
        confirmLabel: "Remove from profile",
        danger: true,
      });
      if (!ok) return;
      const { [pid]: _removed, ...devices } = profile.devices;
      await store({ ...profile, devices });
    }),
    reveal: guard((_, profile) => api.revealProfile(profile.id)),
  });

  render();
  return { render, destroy() {} };
}
