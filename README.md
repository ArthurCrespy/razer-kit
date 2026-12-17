# razer-kit

> Open-source, cross-platform Razer device manager.

![Lighting page with the Wave effect on a Huntsman Mini](docs/screenshots/lighting.png)

| Remap | Macros |
|---|---|
| ![Remap page with the Hypershift layer](docs/screenshots/remap.png) | ![Macros page with a recorded sequence](docs/screenshots/macros.png) |

## The story

Razer makes some of the best gaming peripherals on the market, but their Synapse software is a constant source of frustration:

- Synapse is a Razer distributed closed-software that used to be login-dependent, which saves in cloud, creates a lot of system overhead and asks for admin privileges too much to my liking
- Synapse 2 was... what it was... and not available for Linux
- Synapse 3 was completely abandoned for MacOS, no Linux support either
- Synapse 4 runs only on Apple Silicon Macs, and still nothing for Linux
- The OpenRazer project fills this gap with a kernel module and daemon, but installation and maintainability remains complex
- The 1kc razer-macos project was a promising alternative, but it hasn't been updated and suffers from bugs and a lack of functionalities

razer-kit was born from this observation: there is no solution that is simultaneously native, lightweight, offline, cross-platform, and open-source for configuring Razer peripherals.

## Functionalities

razer-kit communicates directly with your Razer peripherals via the USB HID protocol, without a kernel module, without a system daemon, without a cloud account.
It speaks the same language as Synapse (90-byte packets sent via HID feature reports) but does so from userspace, on macOS and Linux.

- **Full RGB control**: Static, Breathing, Wave, Spectrum, Reactive, Starlight, Custom per-key.
- **Key remapping**: remap any key, create Hypershift layers, assign shortcuts, macros, or app launchers.
- **Local profiles**: stored as JSON in your config directory, versionable, exportable, shareable.
- **System tray**: quick control from the menu bar without opening the window.
- **Extensible device database**: the Razer Huntsman Mini for now, other keyboards and mice are planned.

This list is not exhaustive and will grow as the project evolves!

## What about Windows ?

Windows is not (yet) on the roadmap, Synapse 4 works there and the immediate focus is Linux and macOS. That said, the architecture is designed with portability in mind: `hidapi` supports Windows natively and most of `razer-kit-core` does not depend on the OS, so a future port would mainly require a key interception backend next to the macOS and Linux ones (`crates/core/src/features/key_tap/`) and a Tauri build target.


## Supported devices

> The razer-kit is still in beta so it's gonna focus on my peripherals, then continuing with the most popular ones, before extending the list to the OpenRazer supported products

The status of every device, supported or planned, is tracked in the [device roadmap](https://github.com/users/ArthurCrespy/projects/5).

## Installation

The bundles are published on [GitHub Releases](https://github.com/ArthurCrespy/razer-kit/releases).

### macOS

Requires macOS 13 or later. Download the `.dmg` and drag the app into Applications. The `.dmg` of a release is signed and notarized. The one you build yourself is not, unless you have a Developer ID certificate: see `scripts/build-macos.sh`.

### Linux

Download the AppImage or the `.deb`, then install the udev rule that gives the user of the active session access to the devices. The app shows a command that does it, or from a clone of this repository:

```bash
sudo cp resources/linux/71-razer-kit.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## Build from source

Requirements: Rust (1.94+), Node.js (22.12+) and, on Linux, the [system dependencies of Tauri](https://v2.tauri.app/start/prerequisites/)

```bash
git clone https://github.com/ArthurCrespy/razer-kit.git
cd razer-kit
npm install
npm run tauri
```

Run the tests with `cargo test --all` and `npm test`. The UI tokens live in `crates/ui/design/tokens.json`: run `npm run tokens` after changing them. After a change of the Rust dependencies, update their licenses with `npm run licenses`, which needs [cargo-about](https://github.com/EmbarkStudios/cargo-about).

The website lives in `site/` and shares the styles of the app: run it with `npm run site`. A push on `master` deploys it to GitHub Pages.

## Credits & Acknowledgments

This project would not exist without the remarkable work of Open-Source community:

- Honorable mention to **[OpenRazer](https://github.com/openrazer/openrazer)**
- Thanks to **[razer-macos](https://github.com/1kc/razer-macos) (1kc)**, **[razer-macos-control](https://github.com/scka-de/razer-macos-control) (scka-de)**, **[OpenMacOSRazer](https://github.com/szymonglowka/OpenMacOSRazer) (szymonglowka)**, and to all the R&D done by many around peripherals, protocols and Razer products

## License

Copyright (C) 2026 Arthur Crespy

razer-kit is free software, under the GNU General Public License version 3 or later (`GPL-3.0-or-later`). See [LICENSE](LICENSE).

The app bundles the Inter and JetBrains Mono fonts, under the SIL Open Font License 1.1, and Rust crates under their own licenses. See [resources/licenses](resources/licenses).

## Disclaimer

razer-kit is not affiliated with Razer Inc.
All product names and trademarks are the property of their respective owners.
