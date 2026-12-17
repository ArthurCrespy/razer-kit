# razer-kit Architecture

razer-kit is a [Tauri](https://v2.tauri.app) app in three layers:

| Layer | Folder | Role |
|---|---|---|
| UI | `crates/ui` | Plain JavaScript and CSS, bundled by Vite. Calls the shell through `scripts/api.js`. |
| Shell | `src-tauri` | Tauri commands, tray, hotplug events and what runs as long as the app does. |
| Core | `crates/core` | Protocol, HID access, device database, profiles and key remapping. Does not depend on Tauri. |

## Core (`crates/core/src`)

- `protocol/`: builds and reads the 90-byte packets, see [PROTOCOL.md](PROTOCOL.md).
- `hid/`: finds and opens the devices, sends the packets with retries, watches the hotplug and keeps the packet log.
- `database/`: `devices.json` and its types, see [ADDING_DEVICES.md](ADDING_DEVICES.md).
- `features/`: lighting effects, animations, macros and key mappings. `key_engine.rs` decides what a key does, and
  `key_tap/` intercepts the keys, with one file for macOS and one for Linux.
- `profile/`: profiles, their storage, import and export.
- `storage/`: settings and known devices.
- `links.rs` and `udev.rs`: the pages the UI can open, and the Linux permissions.

## Shell (`src-tauri/src`)

- `commands.rs`: the commands the UI can call, and the shared `AppState`.
- `animator.rs`: streams the effects that the firmware cannot play at a chosen speed.
- `brightness.rs`: tells the brightness changes made with the keys of a device from the ones the app sends.
- `launch_at_login.rs`: registers the app with `SMAppService` on macOS, and with the Tauri plugin elsewhere.
- `release.rs`: leaves the devices in their saved state when the app quits.
- `tray.rs`: the menu bar icon and its menu.

## UI (`crates/ui`)

- `scripts/state.js` holds the state of the app, and `scripts/session.js` the profile and the device being edited, with
  their unsaved draft.
- `scripts/views/` has one file per page, and `scripts/components/` the shared parts.
- `design/tokens.json` is the source of the design tokens, run `npm run tokens` after changing it.

## Files on the disk

Everything is in `~/.config/razer-kit`, on macOS and Linux: `settings.json`, `devices.json` for the known devices, and
one JSON file per profile in `profiles/`.
