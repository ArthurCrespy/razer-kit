# razer-kit

> Open-source, cross-platform Razer device manager.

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
- **Multi-device**: keyboards, mice, with an extensible database.

This list is not exhaustive and will grow as the project evolves!

## What about Windows ?

Windows is not (yet) on the roadmap, Synapse 4 works there and the immediate focus is Linux and macOS. That said, the architecture is designed with portability in mind: `razer-kit-core` is pure Rust with no OS-specific code, and `hidapi` supports Windows natively, so a future port would mainly require a Tauri build target and udev-equivalent permission handling.


## Supported devices

> The razer-kit is still in beta so it's gonna focus on my peripherals, then continuing with the most popular ones, before extending the list to the OpenRazer supported products

### Keyboards

| Device | PID | Status |
|--------|-----|--------|
| Razer Huntsman Mini | 0x0257 / 0x0269 | ✅ Priority |
| Razer Huntsman V3 Pro | 0x02A6 | 🔄 Planned |
| Razer BlackWidow V4 | 0x0287 | 🔄 Planned |

### Mice

| Device | PID | Status |
|--------|-----|--------|
| Razer Viper V3 Pro | 0x00C0 / 0x00C1 | 🔄 Planned |
| Razer Basilisk V3 Pro | 0x00AA / 0x00AB | 🔄 Planned |
| Razer Naga V2 HyperSpeed | 0x00B4 | 🔄 Planned |

## Installation

### macOS

Download the `.dmg` from GitHub Releases, drag it into Applications. The `.dmg` is only signed and notarized when it is built with a Developer ID certificate, see `scripts/build-macos.sh`.

### Linux

Download the AppImage or `.deb` from GitHub Releases. Install the udev rule for HID permissions:

```bash
sudo cp resources/linux/71-razer-kit.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

## Build from source

Requirements: Rust (1.75+), Node.js (18+), Tauri CLI v2

```bash
git clone https://github.com/ArthurCrespy/razer-kit.git
cd razer-kit
npm install
cargo tauri dev
```

Run the tests with `cargo test --all` and `npm test` (Node.js 21+). The UI tokens live in `crates/ui/design/tokens.json`: run `npm run tokens` after changing them.

## Credits & Acknowledgments

This project would not exist without the remarkable work of Open-Source community:

- Honorable mention to **[OpenRazer](https://github.com/openrazer/openrazer)**
- Thanks to **[razer-macos](https://github.com/1kc/razer-macos) (1kc)**, **[razer-macos-control](https://github.com/scka-de/razer-macos-control) (scka-de)**, **[OpenMacOSRazer](https://github.com/szymonglowka/OpenMacOSRazer) (szymonglowka)**, and to all the R&D done by many around peripherals, protocols and Razer products

## License

GPLv3 — See [LICENSE](LICENSE)

## Disclaimer

razer-kit is not affiliated with Razer Inc.
All product names and trademarks are the property of their respective owners.
