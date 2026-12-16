import { connectedDevice } from "../session.js";
import { esc, pressed } from "../utils/dom.js";
import { relativeTime } from "../utils/time.js";

export const groupHtml = (title, body) => `
  <section class="app-group">
    <h2 class="rk-overline app-overline">${title}</h2>
    ${body}
  </section>
`;

/** A row holding a segmented control. `options` are `[id, label]` pairs. */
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

export const batteryText = ({ level, charging }) => `${level}%${charging ? ", charging" : ""}`;
