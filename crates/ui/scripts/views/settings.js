import { api, reportError } from "../api.js";
import { confirmDialog } from "../components/dialog.js";
import { pageHeaderHtml } from "../components/page-header.js";
import { connectedDevice, deviceName } from "../session.js";
import { state } from "../state.js";
import { copyFrom } from "../utils/clipboard.js";
import { esc, onAction, pressed, setHtml } from "../utils/dom.js";
import { relativeTime } from "../utils/time.js";

const THEMES = [["system", "System"], ["light", "Light"], ["dark", "Dark"]];
const LAYOUTS = [["ansi", "ANSI"], ["iso", "ISO"]];
const LOG_REFRESH_MS = 1000;

const hex4 = (n) => `0x${n.toString(16).toUpperCase().padStart(4, "0")}`;

function logLine({ at, direction, pid, hex }) {
  const time = new Date(at).toISOString().slice(11, 23);
  return `${time}  ${direction.toUpperCase()}  ${hex4(pid)}  ${hex}`;
}

export function mountSettings(root) {
  let launchAtLogin = false;
  let batteries = {};
  let log = [];
  let logTimer = null;

  const settings = () => state.get("settings");

  // ─── Markup ────────────────────────────────────────────────────────────────

  const groupHtml = (title, body) => `
    <section class="app-group">
      <h2 class="rk-overline app-overline">${title}</h2>
      ${body}
    </section>
  `;

  const switchRow = (id, label, checked, disabled = false) => `
    <div class="rk-row">
      <span class="rk-row-label">${label}</span>
      <button type="button" class="rk-switch" role="switch" data-action="toggle" data-value="${id}" data-focus="${id}" aria-checked="${checked}" aria-label="${label}"${disabled ? " disabled" : ""}></button>
    </div>
  `;

  const statusHtml = (ok, yes, no) =>
    `<span class="rk-status ${ok ? "rk-status-success" : "rk-status-warning"}"><span class="rk-dot ${ok ? "" : "rk-dot-warning"}" aria-hidden="true"></span>${ok ? yes : no}</span>`;

  function knownDevicesHtml() {
    const devices = state.get("knownDeviceStates");
    if (!devices.length) return "";
    return groupHtml("Known devices", `
      <div class="rk-rows app-rows">
        ${devices.map((d) => {
          const connected = connectedDevice(d.pid) != null;
          const battery = batteries[d.pid];
          const facts = [
            d.firmware && `Firmware ${d.firmware}`,
            d.serial,
            battery && `Battery ${battery.level}%${battery.charging ? ", charging" : ""}`,
          ].filter(Boolean);
          return `
            <div class="rk-row">
              <span class="rk-row-label">${esc(deviceName(d.pid))}</span>
              <span class="app-path">${esc(facts.join(" · "))}</span>
              ${connected
                ? '<span class="rk-status rk-status-success"><span class="rk-dot" aria-hidden="true"></span>Connected</span>'
                : `<span class="app-muted">Last seen ${esc(relativeTime(d.last_seen))}</span>`}
            </div>`;
        }).join("")}
      </div>
    `);
  }

  function permissionsHtml() {
    const info = state.get("appInfo");
    if (info?.os === "macos") {
      return groupHtml("Permissions", `
        <div class="rk-rows app-rows">
          <div class="rk-row">
            <span class="rk-row-label app-inline">Accessibility <span class="rk-tag">macOS</span></span>
            ${statusHtml(state.get("accessibilityGranted"), "Granted", "Not granted")}
            <button type="button" class="rk-btn rk-btn-sm" data-action="accessibility" data-focus="accessibility">Open System Settings</button>
          </div>
        </div>
      `);
    }
    if (info?.os === "linux") {
      return groupHtml("Permissions", `
        <div class="rk-rows app-rows">
          <div class="rk-row">
            <span class="rk-row-label app-inline">udev rules <span class="rk-tag">Linux</span></span>
            <span class="app-path">71-razer-kit.rules</span>
            ${statusHtml(info.udev_installed, "Installed", "Not installed")}
            ${info.udev_installed ? "" : '<button type="button" class="rk-btn rk-btn-sm rk-btn-primary" data-action="copy-udev" data-focus="copy-udev">Copy install command</button>'}
          </div>
        </div>
      `);
    }
    return "";
  }

  function logHtml() {
    if (!settings().hid_log) return "";
    return `
      <div class="app-log">
        <pre tabindex="0" aria-label="HID packet log" data-log>${esc(log.map(logLine).join("\n"))}</pre>
        <button type="button" class="rk-btn rk-btn-sm" data-action="copy-log" data-focus="copy-log">Copy log</button>
      </div>
    `;
  }

  function render() {
    const s = settings();
    const info = state.get("appInfo");
    const scroll = root.querySelector("[data-log]")?.scrollTop;
    setHtml(root, `
      ${pageHeaderHtml("Settings")}
      <div class="app-settings">
        ${groupHtml("General", `
          <div class="rk-rows app-rows">
            ${switchRow("launch_at_login", "Launch at login", launchAtLogin)}
            ${switchRow("show_in_menu_bar", "Show in menu bar", s.show_in_menu_bar)}
            ${switchRow("start_minimized", "Start in menu bar only", s.show_in_menu_bar && s.start_minimized, !s.show_in_menu_bar)}
          </div>
        `)}
        ${groupHtml("Devices", `
          <div class="rk-rows app-rows">
            ${switchRow("ask_new_device", "Ask to add new devices to the active profile", !s.dont_ask_save_new_device)}
            ${switchRow("apply_on_connect", "Apply the active profile when a device connects", s.apply_on_connect)}
            <div class="rk-row">
              <span class="rk-row-label">Keyboard layout</span>
              <span class="app-muted">ISO has a tall Enter and a short left Shift</span>
              <div class="rk-segmented" role="group" aria-label="Keyboard layout">
                ${LAYOUTS.map(([id, label]) => `<button type="button" class="rk-segment" data-action="layout" data-value="${id}" data-focus="layout-${id}" ${pressed(id === s.keyboard_layout)}>${label}</button>`).join("")}
              </div>
            </div>
          </div>
        `)}
        ${knownDevicesHtml()}
        ${groupHtml("Appearance", `
          <div class="rk-rows app-rows">
            <div class="rk-row">
              <span class="rk-row-label">Theme</span>
              <div class="rk-segmented" role="group" aria-label="Theme">
                ${THEMES.map(([id, label]) => `<button type="button" class="rk-segment" data-action="theme" data-value="${id}" data-focus="theme-${id}" ${pressed(id === s.theme)}>${label}</button>`).join("")}
              </div>
            </div>
          </div>
        `)}
        ${permissionsHtml()}
        ${groupHtml("Storage", `
          <div class="rk-rows app-rows">
            <div class="rk-row">
              <span class="rk-row-label">Config folder</span>
              <span class="app-path">${esc(info?.config_dir ?? "")}</span>
              <button type="button" class="rk-btn rk-btn-sm" data-action="reveal" data-focus="reveal">Reveal</button>
            </div>
            <div class="rk-row">
              <span class="rk-row-label">Back up all profiles</span>
              <button type="button" class="rk-btn rk-btn-sm" data-action="export-all" data-focus="export-all"${state.get("profiles").length ? "" : " disabled"}>Export .zip</button>
            </div>
            <div class="rk-row">
              <span class="rk-row-label">Reset razer-kit</span>
              <button type="button" class="rk-btn rk-btn-sm rk-btn-danger-outline" data-action="reset" data-focus="reset">Reset settings</button>
            </div>
          </div>
        `)}
        ${groupHtml("Advanced", `
          <div class="rk-rows app-rows">
            ${switchRow("hid_log", "Show HID packet log", s.hid_log)}
            ${logHtml()}
          </div>
        `)}
        <section class="rk-rows app-rows">
          <div class="rk-row app-about">
            <span class="rk-wordmark">razer<b>·</b>kit</span>
            <span class="app-path">v${esc(info?.version ?? "")} · ${esc(info?.license ?? "")}</span>
            <span class="app-grow"></span>
            ${[["source", "Source code"], ["add_device", "Add a device"], ["report_bug", "Report a bug"]].map(([id, label]) => `<button type="button" class="app-link" data-action="link" data-value="${id}" data-focus="link-${id}">${label}</button>`).join("")}
          </div>
        </section>
      </div>
    `);
    const pre = root.querySelector("[data-log]");
    if (pre && scroll != null) pre.scrollTop = scroll;
    syncLogTimer();
  }

  // ─── HID log ───────────────────────────────────────────────────────────────

  async function refreshLog() {
    try {
      log = await api.getHidLog();
    } catch (err) {
      clearInterval(logTimer);
      reportError(err);
      return;
    }
    const pre = root.querySelector("[data-log]");
    if (!pre) return;
    const atEnd = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 4;
    pre.textContent = log.map(logLine).join("\n");
    if (atEnd) pre.scrollTop = pre.scrollHeight;
  }

  function syncLogTimer() {
    if (settings().hid_log && logTimer == null) {
      refreshLog();
      logTimer = setInterval(refreshLog, LOG_REFRESH_MS);
    } else if (!settings().hid_log && logTimer != null) {
      clearInterval(logTimer);
      logTimer = null;
      log = [];
    }
  }

  // ─── Interaction ───────────────────────────────────────────────────────────

  const guard = (fn) => async (el) => {
    try {
      await fn(el);
    } catch (err) {
      reportError(err);
    }
  };

  const update = async (patch) => state.set("settings", await api.updateSettings(patch));

  async function loadExtras() {
    launchAtLogin = await api.getLaunchAtLogin().catch(() => false);
    // Only wireless devices answer.
    const results = await Promise.all(state.get("connectedDevices").map(({ product_id: pid }) =>
      api.getBattery(pid).then((battery) => [pid, battery], () => null)));
    batteries = Object.fromEntries(results.filter(Boolean));
    render();
  }

  onAction(root, {
    toggle: guard(async (el) => {
      const on = el.getAttribute("aria-checked") !== "true";
      const id = el.dataset.value;
      if (id === "launch_at_login") {
        await api.setLaunchAtLogin(on);
        launchAtLogin = on;
        render();
      } else if (id === "ask_new_device") {
        await update({ dont_ask_save_new_device: !on });
      } else {
        await update({ [id]: on });
      }
    }),
    theme: guard((el) => update({ theme: el.dataset.value })),
    layout: guard((el) => update({ keyboard_layout: el.dataset.value })),
    accessibility: guard(() => api.openAccessibilitySettings()),
    "copy-udev": (el) => copyFrom(el, state.get("appInfo").udev_command, "Copied"),
    "copy-log": (el) => copyFrom(el, log.map(logLine).join("\n"), "Copied"),
    reveal: guard(() => api.revealConfigDir()),
    "export-all": guard(() => api.exportAllProfiles()),
    reset: guard(async () => {
      const ok = await confirmDialog({
        title: "Reset settings?",
        message: "Every setting goes back to its default. Your profiles are kept.",
        confirmLabel: "Reset settings",
        danger: true,
      });
      if (!ok) return;
      launchAtLogin = false;
      state.set("settings", await api.resetSettings());
    }),
    link: guard((el) => api.openLink(el.dataset.value)),
  });

  render();
  loadExtras();
  return {
    render,
    destroy: () => clearInterval(logTimer),
  };
}
