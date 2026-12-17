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

export const connectionHtml = (pid, lastSeen) => connectedDevice(pid)
  ? '<span class="rk-status rk-status-success"><span class="rk-dot" aria-hidden="true"></span>Connected</span>'
  : `<span class="app-muted">Last seen ${esc(relativeTime(lastSeen))}</span>`;

export const statusHtml = (ok, yes, no) =>
  `<span class="rk-status ${ok ? "rk-status-success" : "rk-status-warning"}"><span class="rk-dot ${ok ? "" : "rk-dot-warning"}" aria-hidden="true"></span>${ok ? yes : no}</span>`;

// The name macOS gives to the Accessibility permission
export const MACOS_PERMISSION = "System & App Protection Override";

export const macosPermissionHtml = () => groupHtml("Permissions", `
  <div class="rk-rows app-rows">
    <div class="rk-row">
      <span class="rk-row-label app-inline">${esc(MACOS_PERMISSION)} <span class="rk-tag">macOS</span></span>
      ${statusHtml(state.get("accessibilityGranted"), "Granted", "Not granted")}
      <button type="button" class="rk-btn rk-btn-sm" data-action="open-accessibility" data-focus="open-accessibility">Open System Settings</button>
    </div>
  </div>
`);

export const batteryText = ({ level, charging }) => `${level}%${charging ? ", charging" : ""}`;
