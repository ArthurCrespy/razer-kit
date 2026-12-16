import { api, reportError } from "../api.js";
import { pageHeaderHtml } from "../components/page-header.js";
import { batteryText, connectionHtml, groupHtml, segmentedRowHtml } from "../components/rows.js";
import { connectedDevice, currentPid, deviceName, isKeyboard, knownState } from "../session.js";
import { esc, onAction, setHtml } from "../utils/dom.js";

const LAYOUTS = [["ansi", "ANSI"], ["iso", "ISO"]];

export function mountDevice(root) {
  let battery = { pid: null, connected: false, value: null };

  // Only wireless devices answer.
  async function loadBattery(pid, connected) {
    const request = { pid, connected, value: null };
    battery = request;
    if (!connected) return;
    request.value = await api.getBattery(pid).catch(() => null);
    if (request.value && battery === request) render();
  }

  const factHtml = (label, value) => value ? `
    <div class="rk-row">
      <span class="rk-row-label">${label}</span>
      <span class="app-path app-value">${esc(value)}</span>
    </div>
  ` : "";

  function render() {
    const pid = currentPid();
    const known = knownState(pid);
    const connected = connectedDevice(pid) != null;
    if (battery.pid !== pid || battery.connected !== connected) loadBattery(pid, connected);
    setHtml(root, `
      <div class="app-settings">
        ${pageHeaderHtml(deviceName(pid))}
        ${groupHtml("Device", `
          <div class="rk-rows app-rows">
            <div class="rk-row">
              <span class="rk-row-label">Connection</span>
              ${connectionHtml(pid, known?.last_seen)}
            </div>
            ${factHtml("Firmware", known?.firmware)}
            ${factHtml("Serial number", known?.serial)}
            ${factHtml("Battery", battery.value && batteryText(battery.value))}
          </div>
        `)}
        ${isKeyboard(pid) && known ? groupHtml("Keyboard", `
          <div class="rk-rows app-rows">
            ${segmentedRowHtml("layout", "Layout", LAYOUTS, known.keyboard_layout)}
          </div>
        `) : ""}
      </div>
    `);
  }

  onAction(root, {
    layout: (el) => api.setKeyboardLayout(currentPid(), el.dataset.value).catch(reportError),
  });

  render();
  return {
    render,
    destroy: () => { battery = {}; },
  };
}
