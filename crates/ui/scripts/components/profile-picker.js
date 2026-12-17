import { applyProfile, currentProfile } from "../session.js";
import { state } from "../state.js";
import { openMenu, pickerHtml } from "./menu.js";

export function profilePickerHtml() {
  const profile = currentProfile();
  const inactive = profile && profile.id !== state.get("activeProfileId");
  return pickerHtml({
    action: "pick-profile",
    label: "Profile",
    text: profile?.name ?? "No profile",
    note: inactive ? "not active" : "",
    className: "app-profile-picker",
  });
}

// Without any profile there is nothing to pick: go where one can be created
export function openProfileMenu(button) {
  if (!state.get("profiles").length) {
    state.set("currentView", "profiles");
    return;
  }
  openMenu(button, {
    label: "Profile",
    options: state.get("profiles").map((p) => [p.id, p.name]),
    current: state.get("activeProfileId"),
    onPick: applyProfile,
  });
}
