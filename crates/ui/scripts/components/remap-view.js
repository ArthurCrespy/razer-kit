import { state } from "../state.js";
import { api, reportError } from "../api.js";
import { renderKeyboardLayout } from "./keyboard-layout.js";
import { openKeyMapper } from "./key-mapper.js";
import { esc } from "../utils/dom.js";

let _layoutCache = null;
async function getLayout() {
  if (_layoutCache) return _layoutCache;
  const res = await fetch("/layouts/us-ansi-60.json");
  if (!res.ok) throw new Error(`Failed to load layout: ${res.status}`);
  _layoutCache = await res.json();
  return _layoutCache;
}

function buildLabelMap(layout) {
  const map = new Map();
  for (const key of layout.keys) {
    // Use a fallback if the label is just whitespace (e.g. Space bar)
    const label = key.label.trim() ? key.label : key.id;
    map.set(key.id, label);
  }
  return map;
}

/** Profile `profileId`, or the active profile when none is given. */
function findProfile(profileId) {
  const profiles = state.get("profiles") ?? [];
  const id = profileId ?? state.get("activeProfileId");
  if (!id) return null;
  return profiles.find((p) => p.id === id) ?? null;
}

function makeGetKeyColor(profile) {
  if (!profile) return () => null;
  if (profile.effect === "static") {
    const r = profile.r ?? 68;
    const g = profile.g ?? 214;
    const b = profile.b ?? 44;
    return () => ({ r, g, b });
  }
  return () => null;
}

/**
 * opts = { profileId?, pid? }
 * profileId: edit this profile instead of the active one.
 * pid: device whose mappings are edited (defaults to the selected device).
 */
export async function renderRemapView(container, opts = {}) {
  container.innerHTML = "";

  const getActiveProfile = () => findProfile(opts.profileId);
  const profile = getActiveProfile();
  const layout = await getLayout().catch((err) => {
    reportError(err);
    return null;
  });

  const wrapper = document.createElement("div");
  wrapper.className = "remap-view";

  const profileBar = document.createElement("div");
  profileBar.className = "remap-profile-info";

  if (profile) {
    profileBar.innerHTML = `
      <span>Editing mappings for:</span>
      <span class="remap-profile-name">${esc(profile.name)}</span>
    `;
  } else {
    profileBar.innerHTML = `
      <span style="color: var(--warning);">
        No profile selected
      </span>
    `;
  }
  wrapper.appendChild(profileBar);

  const hint = document.createElement("p");
  hint.className = "remap-hint";
  hint.textContent = "Click any key to remap it for the selected profile.";
  wrapper.appendChild(hint);

  if (!layout) {
    const err = document.createElement("div");
    err.className = "empty-state";
    err.innerHTML = "<h3>Layout unavailable</h3><p>Could not load the keyboard layout JSON.</p>";
    wrapper.appendChild(err);
    container.appendChild(wrapper);
    return;
  }

  const labelMap = buildLabelMap(layout);

  const kbContainer = document.createElement("div");
  kbContainer.id = "remap-kb-container";
  wrapper.appendChild(kbContainer);
  container.appendChild(wrapper);

  let kbHandle = null;

  async function mountKeyboard() {
    const currentProfile = getActiveProfile();
    const getKeyColor = makeGetKeyColor(currentProfile);

    kbHandle = await renderKeyboardLayout(kbContainer, {
      onKeyClick: (keyId) => {
        const p = getActiveProfile();
        const label = labelMap.get(keyId) || keyId;
        const activePid = opts.pid ?? state.get("activeDevice")?.product_id ?? null;
        openKeyMapper({
          keyId,
          keyLabel: label,
          profile: p,
          pid: activePid,
          onSave: async (updatedProfile) => {
            // Update state.profiles with the new profile data
            const profiles = state.get("profiles") ?? [];
            const updated = profiles.map((pr) =>
              pr.id === updatedProfile.id ? updatedProfile : pr
            );
            state.set("profiles", updated);
            // Re-render colors if effect changed
            if (kbHandle) {
              kbHandle.update({ getKeyColor: makeGetKeyColor(updatedProfile) });
            }
          },
        });
      },
      getKeyColor,
    });
  }

  await mountKeyboard().catch(reportError);

  const unsubProfile = state.subscribe("profiles", () => {
    if (kbHandle) {
      kbHandle.update({ getKeyColor: makeGetKeyColor(getActiveProfile()) });
    }
  });
  const unsubActiveId = state.subscribe("activeProfileId", async () => {
    if (opts.profileId) return; // pinned to a specific profile
    if (kbHandle) {
      kbHandle.destroy();
      kbHandle = null;
    }
    const newProfile = getActiveProfile();
    if (newProfile) {
      profileBar.innerHTML = `
        <span>Editing mappings for:</span>
        <span class="remap-profile-name">${esc(newProfile.name)}</span>
      `;
    } else {
      profileBar.innerHTML = `
        <span style="color: var(--warning);">
          No profile selected
        </span>
      `;
    }
    await mountKeyboard().catch(reportError);
  });

  // Tear down once the view leaves the document — including when an ancestor
  // (e.g. a detail view's tab body) is removed rather than `container` emptied.
  const teardown = () => {
    if (document.contains(wrapper)) return false;
    unsubProfile();
    unsubActiveId();
    observer.disconnect();
    return true;
  };
  const observer = new MutationObserver(teardown);
  if (!teardown()) observer.observe(document.body, { childList: true, subtree: true });
}

