import { api, reportError } from "../api.js";
import { silhouetteHtml } from "../components/deck.js";
import { icon } from "../icons.js";
import { syncSelection } from "../session.js";
import { state } from "../state.js";
import { copyFrom } from "../utils/clipboard.js";
import { esc, onAction, setHtml } from "../utils/dom.js";

export function mountNoDevice(root) {
  function udevHtml() {
    const command = state.get("appInfo")?.udev_command;
    if (!command) return "";
    return `
      <section class="rk-card app-udev" aria-label="Linux permissions">
        <div class="app-inline">
          <span class="rk-tag">Linux</span>
          <b>Device plugged in but not listed?</b>
        </div>
        <div class="rk-code">
          <code>${esc(command)}</code>
          <button type="button" class="app-code-copy" data-action="copy" data-focus="copy" aria-label="Copy command">${icon("copy", 14)}</button>
        </div>
      </section>
    `;
  }

  function render() {
    setHtml(root, `
      <div class="app-no-device">
        ${silhouetteHtml()}
        <div class="rk-empty app-empty-flat">
          <h1>Plug in a Razer device</h1>
          <p>razer-kit talks to it directly over USB. No driver or daemon required.</p>
          <div class="rk-actions">
            <button type="button" class="rk-btn rk-btn-primary rk-btn-lg" data-action="scan" data-focus="scan">Scan again</button>
            <button type="button" class="rk-btn rk-btn-lg" data-action="devices" data-focus="devices">Supported devices</button>
          </div>
        </div>
        ${udevHtml()}
      </div>
    `);
  }

  onAction(root, {
    scan: async () => {
      try {
        state.set("connectedDevices", await api.getDevices());
        syncSelection();
      } catch (err) {
        reportError(err);
      }
    },
    devices: () => api.openLink("devices").catch(reportError),
    copy: (el) => copyFrom(el, state.get("appInfo").udev_command, icon("check", 14)),
  });

  render();
  return { render, destroy() {} };
}
