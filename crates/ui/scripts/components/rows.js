import { connectedDevice } from "../session.js";
import { state } from "../state.js";
import { esc, pressed } from "../utils/dom.js";
import { relativeTime } from "../utils/time.js";

export const groupHtml = (title, body) => `
  <section class="app-group">
    <h2 class="rk-overline app-overline">${title}</h2>
    ${body}
  </section>
`;

// `options` are `[id, label]` pairs
export const segmentedRowHtml = (action, label, options, selected) => `
  <div class="rk-row">
    <span class="rk-row-label">${label}</span>
    <div class="rk-segmented" role="group" aria-label="${label}">
      ${options.map(([id, text]) => `<button type="button" class="rk-segment" data-action="${action}" data-value="${id}" data-focus="${action}-${id}" ${pressed(id === selected)}>${text}</button>`).join("")}
    </div>
  </div>
`;

const BADGE_CLASSES = { success: "rk-badge-success", warning: "app-badge-warning", neutral: "app-badge-neutral" };

export const badgeHtml = (kind, text) =>
  `<span class="rk-badge ${BADGE_CLASSES[kind]}"><span class="rk-dot" aria-hidden="true"></span>${esc(text)}</span>`;

export const connectionHtml = (pid, lastSeen) => connectedDevice(pid)
  ? badgeHtml("success", "Connected")
  : badgeHtml("neutral", `Last seen ${relativeTime(lastSeen)}`);

export const statusHtml = (ok, yes, no) => badgeHtml(ok ? "success" : "warning", ok ? yes : no);

// The name macOS gives to the Accessibility permission
export const MACOS_PERMISSION = "System & App Protection Override";

export const macosPermissionHtml = () => `
  <div class="rk-rows app-rows">
    <div class="rk-row">
      <span class="rk-row-label app-inline">${esc(MACOS_PERMISSION)} <span class="rk-tag">macOS</span></span>
      ${statusHtml(state.get("accessibilityGranted"), "Granted", "Not granted")}
      <button type="button" class="rk-btn rk-btn-sm" data-action="open-accessibility" data-focus="open-accessibility">Open System Settings</button>
    </div>
  </div>
`;

// `facts` are `[label, value]` pairs
export const factsHtml = (facts) => `
  <span class="app-facts">
    ${facts.map(([label, value]) => `<span>${label} ${value === "" ? "none" : `<b>${esc(value)}</b>`}</span>`).join("")}
  </span>
`;

export const batteryText = ({ level, charging }) => `${level}%${charging ? ", charging" : ""}`;
