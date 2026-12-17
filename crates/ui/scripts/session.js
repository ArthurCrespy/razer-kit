// The editing session: which profile and device the Lighting, Remap and Macros pages work on, their shared draft,
// the live preview and "Save to device"
import { api, reportError } from "./api.js";
import { confirmDialog, promptDialog } from "./components/dialog.js";
import { state } from "./state.js";
import { createDraft } from "./utils/draft.js";
import { newId } from "./utils/id.js";
import { sendLatest } from "./utils/latest.js";
import { defaultDeviceProfile, lightingPatch } from "./utils/lighting.js";

export const draft = createDraft();

const pidOf = (device) => device.product_id ?? device.pid;

export const knownState = (pid) => state.get("knownDeviceStates").find((s) => pidOf(s) === pid) ?? null;

export const connectedDevice = (pid) => state.get("connectedDevices").find((d) => d.product_id === pid) ?? null;

// The maker is left out, every device is a Razer
export function deviceName(pid) {
  const name = (connectedDevice(pid) ?? knownState(pid))?.name;
  return name ? name.replace(/^Razer\s+/i, "") : `Device 0x${pid.toString(16).toUpperCase().padStart(4, "0")}`;
}

export const findProfile = (id) => state.get("profiles").find((p) => p.id === id) ?? null;

export const activeProfile = () => findProfile(state.get("activeProfileId"));

export const currentProfile = () => findProfile(state.get("editingProfileId")) ?? activeProfile();

export const currentPid = () => state.get("selectedPid");

export const isKeyboard = (pid) =>
  ((connectedDevice(pid) ?? knownState(pid))?.device_type ?? "keyboard").toLowerCase() === "keyboard";

// The connected devices first, then the unplugged ones of the active profile and the one being edited
export function listedPids() {
  const enrolled = Object.keys(activeProfile()?.devices ?? {}).map(Number);
  const selected = currentPid() == null ? [] : [currentPid()];
  return [...new Set([...state.get("connectedDevices").map((d) => d.product_id), ...enrolled, ...selected])];
}

// Keys whose presses the app never sees. rdev does not report Menu on Linux
export const unreachableKeys = (pid) =>
  [...(knownState(pid)?.firmware_keys ?? []), ...(state.get("appInfo")?.os === "linux" ? ["ContextMenu"] : [])];

// "Save to device" also enrolls the device and applies the edited profile
export function canSave() {
  if (!draft.get()) return false;
  const profile = currentProfile();
  if (!profile) return draft.isDirty();
  return draft.isDirty() || !profile.devices?.[currentPid()] || profile.id !== state.get("activeProfileId");
}

// Edits only reach the hardware when they belong to what it is showing
const isLive = () => connectedDevice(currentPid()) != null && currentProfile()?.id === activeProfile()?.id;

function storedDeviceProfile() {
  const pid = currentPid();
  if (pid == null) return null;
  return currentProfile()?.devices?.[pid] ?? defaultDeviceProfile(pid, knownState(pid));
}

export function reloadDraft() {
  previewLighting.cancel();
  previewBrightness.cancel();
  previewRemap.cancel();
  draft.load(storedDeviceProfile());
}

// Stored data changed behind the editor: follow it unless there are edits to keep
export function syncDraft() {
  if (!draft.isDirty()) reloadDraft();
}

// Keep a device selected as devices come and go, without dropping edits
export function syncSelection() {
  const keep = connectedDevice(currentPid()) || draft.isDirty() || state.get("editingProfileId") != null;
  if (!keep) state.set("selectedPid", state.get("connectedDevices")[0]?.product_id ?? null);
  syncDraft();
}

// The active profile changed outside of this window's control (tray, hotplug)
export function followActiveProfile(profileId) {
  const previous = state.get("activeProfileId");
  if (profileId === previous) return;
  if (draft.isDirty() && previous && state.get("editingProfileId") == null) state.set("editingProfileId", previous);
  state.set("activeProfileId", profileId);
  if (state.get("editingProfileId") === profileId) state.set("editingProfileId", null);
  syncDraft();
}

export async function refreshProfiles() {
  state.set("profiles", await api.getProfiles());
}

const previewLighting = sendLatest((pid, lighting) => api.setLighting(pid, lighting, false), reportError);

const previewBrightness = sendLatest((pid, level) => api.setBrightness(pid, level, false), reportError);

export async function refreshRemapError() {
  state.set("remapError", await api.getRemapError());
}

const previewRemap = sendLatest(async (pid, deviceProfile) => {
  await api.previewRemap(pid, deviceProfile);
  await refreshRemapError();
}, reportError);

// Wait for the previews to end, so that none lands after what is sent next
const stopPreviews = () => Promise.all([previewLighting, previewBrightness, previewRemap].map((p) => p.cancel()));

export function editLighting(lighting) {
  draft.update(lightingPatch(draft.get(), lighting));
  if (isLive()) previewLighting(currentPid(), lighting);
}

export function editBrightness(brightness) {
  draft.update({ brightness });
  if (isLive()) previewBrightness(currentPid(), brightness);
}

// `patch` holds any of `key_mappings`, `macros` and `hypershift_key`
export function editRemap(patch) {
  draft.update(patch);
  if (isLive()) previewRemap(currentPid(), draft.get());
}

let reading = false;

// Follow the brightness keys of the keyboard, as an edit that is already on the hardware
export async function followBrightnessKeys() {
  const pid = currentPid();
  if (reading || !isLive() || !isKeyboard(pid) || !draft.get()) return;
  reading = true;
  const before = draft.get().brightness;
  try {
    const brightness = await api.readBrightnessChange(pid);
    // The slider may have moved, or the page changed, during the read
    const current = pid === currentPid() && isLive() && draft.get()?.brightness === before;
    if (brightness != null && current) draft.update({ brightness });
  } catch (err) {
    console.debug("brightness read failed", err);
  } finally {
    reading = false;
  }
}

// Go back to the stored profile, on the hardware too when it shows the edits
export function discardDraft() {
  const live = isLive();
  reloadDraft();
  const stored = draft.get();
  if (!live || !stored) return;
  previewLighting(currentPid(), stored.lighting);
  previewBrightness(currentPid(), stored.brightness);
  previewRemap(currentPid(), stored);
}

// True when there is nothing to lose, or the user agreed to lose it
export async function confirmDiscard() {
  if (!draft.isDirty()) return true;
  const ok = await confirmDialog({
    title: "Unsaved changes",
    message: `Discard the changes made to ${deviceName(currentPid())}?`,
    dismissLabel: "Keep editing",
    confirmLabel: "Discard",
    danger: true,
  });
  if (ok) discardDraft();
  return ok;
}

export async function selectDevice(pid) {
  if (pid === currentPid() && state.get("editingProfileId") == null) return true;
  if (!(await confirmDiscard())) return false;
  state.set("editingProfileId", null);
  state.set("selectedPid", pid);
  reloadDraft();
  return true;
}

// Forget an unplugged device, in every profile too. Its unsaved edits go with it
export async function removeDevice(pid) {
  await api.deleteDevice(pid);
  state.set("knownDeviceStates", state.get("knownDeviceStates").filter((d) => d.pid !== pid));
  await refreshProfiles();
  await refreshRemapError();
  if (pid !== currentPid()) return;
  state.set("editingProfileId", null);
  state.set("selectedPid", state.get("connectedDevices")[0]?.product_id ?? null);
  reloadDraft();
}

// Open a profile's device in the editor without applying the profile
export async function editProfile(profileId, pid) {
  if (!(await confirmDiscard())) return false;
  state.set("editingProfileId", profileId === state.get("activeProfileId") ? null : profileId);
  state.set("selectedPid", pid);
  reloadDraft();
  return true;
}

export async function applyProfile(profileId) {
  if (!(await confirmDiscard())) return;
  try {
    await stopPreviews();
    await api.applyProfile(profileId);
    await refreshRemapError();
    state.set("activeProfileId", profileId);
    state.set("editingProfileId", null);
    reloadDraft();
  } catch (err) {
    reportError(err);
  }
}

export async function storeProfile(profile) {
  await api.saveProfile({ ...profile, updated_at: new Date().toISOString() });
  await refreshProfiles();
}

// Ask for a name and store a profile holding the connected devices. Resolves to its id, or null
export async function createProfile() {
  const name = await promptDialog({ title: "New profile", confirmLabel: "Create" });
  if (!name) return null;
  const devices = Object.fromEntries(state.get("connectedDevices").map(({ product_id: pid }) =>
    [pid, defaultDeviceProfile(pid, knownState(pid))]));
  // Without any profile, the edits in progress are what the new one is for
  const first = !currentProfile();
  if (first && draft.get()) devices[currentPid()] = JSON.parse(JSON.stringify(draft.get()));
  const id = newId();
  try {
    await storeProfile({ id, name, created_at: new Date().toISOString(), devices });
    if (first) {
      await stopPreviews();
      await api.applyProfile(id);
      state.set("activeProfileId", id);
      reloadDraft();
    }
    return id;
  } catch (err) {
    reportError(err);
    return null;
  }
}

export async function saveToDevice() {
  const pid = currentPid();
  const profile = currentProfile();
  const edited = JSON.parse(JSON.stringify(draft.get()));
  try {
    await stopPreviews();
    if (profile) {
      await storeProfile({ ...profile, devices: { ...profile.devices, [pid]: edited } });
      await api.applyProfile(profile.id);
      await refreshRemapError();
      state.set("activeProfileId", profile.id);
      state.set("editingProfileId", null);
    } else {
      await api.setLighting(pid, edited.lighting);
      await api.setBrightness(pid, edited.brightness);
    }
    draft.markSaved(edited);
  } catch (err) {
    reportError(err);
  }
}
