# Adding a New Device to razer-kit

This guide walks through every step required to add support for a Razer peripheral
that is not yet in the database. By the end you will have a working entry in
`devices.json`, passing tests, and a device that is discovered and controlled by
the app.

---

## Overview

"Adding a device" in razer-kit means three things:

1. **Adding a JSON entry** to `crates/core/src/database/devices.json` — the single
   source of truth for every supported device. The app will discover and open the
   device only if its USB PID is present there.
2. **Verifying the entry is correct** by running the existing test suite and, if
   possible, by connecting the physical device.
3. **Opening a pull request** with the new entry, and tests if it needs new code.

No Rust code changes are required for most devices. The protocol, the HID layer,
and the command set are already implemented. All you need to supply is the right
metadata for the new device.

---

## Step 1 — Find the USB Product ID (PID)

All Razer peripherals share the same USB Vendor ID: **`0x1532`**. The PID is
device-specific and is what razer-kit uses to identify a device.

### On macOS

Open **Apple menu > About This Mac > System Information**, then navigate to
**Hardware > USB**. Expand the USB tree until you find your Razer device. The
entry will show both the Vendor ID and the Product ID in hexadecimal.

Alternatively, run this in a terminal:

```sh
system_profiler SPUSBHostDataType | grep -A 10 "Razer"
```

Look for a line like `USB Product ID: 0x0257`. If the command prints nothing, which
happens on older versions of macOS, replace `SPUSBHostDataType` with `SPUSBDataType`.

### On Linux

```sh
lsusb | grep -i razer
```

Output example:

```
Bus 003 Device 004: ID 1532:0257 Razer USA, Ltd Huntsman Mini
```

The PID is the second half of the `1532:XXXX` pair — `0257` in the example above.

If you want more detail about the interfaces exposed by the device:

```sh
lsusb -d 1532:0257 -v 2>/dev/null | grep -E "idProduct|bInterfaceNumber|usage"
```

---

## Step 2 — Check OpenRazer

Before writing anything, check whether OpenRazer already supports the device.
OpenRazer is the most complete open-source reference for the Razer HID protocol
and is the primary source used when building razer-kit.

**OpenRazer repository**: https://github.com/openrazer/openrazer

### How to look up a device in OpenRazer

1. Search for the PID in the driver sources:

   ```sh
   git clone --depth 1 https://github.com/openrazer/openrazer.git /tmp/openrazer
   grep -r "0x0257" /tmp/openrazer/driver/
   ```

2. For keyboards, the relevant file is `driver/razerkbd_driver.c`.
   For mice, it is `driver/razermouse_driver.c`.

3. The `.h` file next to it gives the `USB_DEVICE_ID_RAZER_*` constant of the PID. The
   `case` lines that use this constant in the `.c` file will tell you:
   - The **transaction ID** (`0x1F` for most Synapse 3+ devices).
   - Which **LED zones** it exposes.
   - The **delay** before reading a response (`*_WAIT_US`).

4. Also check the Python daemon for the **key matrix dimensions** (`MATRIX_DIMS`), the
   **polling rates** (`POLL_RATES`) and the **driver mode** (`DRIVER_MODE`, on the class
   of the device or on its parent):

   ```sh
   grep -r -A 12 "0x0257" /tmp/openrazer/daemon/openrazer_daemon/hardware/
   ```

If the device is not in OpenRazer, you will need to capture USB traffic yourself.
See `docs/PROTOCOL.md` for guidance on using Wireshark/usbmon for that.

---

## Step 3 — Identify Device Capabilities

Before filling in the JSON, answer these questions about the device:

| Question | Where to find the answer |
|----------|--------------------------|
| Is it a keyboard or a mouse? | Physical inspection / Razer product page |
| Wired, wireless, or both? | Product page; wireless devices usually have two PIDs |
| Does it have per-key RGB? (keyboard) | Product page; look for "Chroma per-key" or a 6×22 matrix |
| What LED zones does it have? (mouse) | OpenRazer source; common zones: `logo`, `scroll` |
| Does it need driver mode? | OpenRazer daemon: `DRIVER_MODE` of the device class or of its parent |
| What DPI range and stages? (mouse) | Product page; OpenRazer for the exact max |
| What polling rates does it support? | Product page; OpenRazer for the list |
| Does it support battery queries? | Wireless devices almost always do |
| Does it have macro keys? | Physical keyboard layout |
| Does the firmware keep some keys for itself, such as Fn? (keyboard) | See [Firmware keys](#firmware-keys) below |
| Does it have a scroll mode / smart reel? | Basilisk family only |

### Lighting effect compatibility

All Synapse 3+ devices (transaction ID `0x1F`, Extended API) support at minimum:
`static`, `breathing`, `spectrum`, `none`.

Additional effects by device class:

- **Keyboards with per-key matrix**: add `wave`, `reactive`, `starlight`, `custom_frame`.
- **Keyboards without per-key matrix**: `wave`, `reactive`, and `starlight` still
  work at the zone level but `custom_frame` requires a matrix.
- **Mice**: typically `static`, `breathing`, `spectrum`, `reactive`, `none`.
  Wave and starlight are uncommon on mice.

### Firmware keys

Some keys never reach the operating system: the keyboard handles them alone. This is often the case of Fn on compact
keyboards, where it unlocks the second legends. razer-kit cannot remap such a key, nor use it as the Hypershift key.

To find out, press the key alone while watching the key events of the system:

- **macOS**: Karabiner-EventViewer, with no rule changing that key.
- **Linux**: `sudo evtest`, then pick the keyboard.

If nothing shows up, list the key in `firmware_keys`. The Remap page then disables it on the keyboard and leaves it out
of the Hypershift "Hold" menu. Do not list a key that does show up, even if razer-kit does not support it yet.

### Known quirks

Only `RequiresDriverMode` changes what razer-kit does for now, the other names are reserved.

| Quirk string | Meaning |
|---|---|
| `RequiresDriverMode` | The device must be put into driver mode (`0x03, 0x00`) before accepting lighting/custom-frame commands. |
| `WheelEffect` | The device exposes a dedicated scroll-wheel RGB zone addressable as a separate LED. BlackWidow V4 family. |
| `ExtendedPollingRate` | Supports polling rates above 1000 Hz (2000/4000/8000 Hz). |
| `ReceiverProxy` | The PID belongs to the USB receiver dongle, not the peripheral itself. Commands are proxied. Naga V2 HyperSpeed. |
| `WirelessExtraDelay` | Requires a larger inter-packet delay when operating wirelessly. |

---

## Step 4 — Determine the Correct HID Interface

A Razer device exposes multiple HID interfaces on the USB bus. razer-kit must
open the right one — the "control interface" — to send feature reports.

### Preferred method (all platforms when using hidraw on Linux)

The control interface advertises:
- **Usage Page**: `0x0001` (Generic Desktop)
- **Usage**: `0x0002` (Mouse)

Yes, even keyboards expose this on their control interface. This is a Razer
quirk and is consistent across the product line.

### Fallback method (Linux libusb backend or older kernels)

When the hidapi backend does not surface usage information (usage returns `0`),
razer-kit falls back to the interface number:

- **Keyboards**: interface number `2`
- **Mice**: interface number `0`

This fallback does not find the devices that use another interface, such as the
BlackWidow V4 (interface `3` in OpenRazer).

You do not need to configure this in `devices.json`. The manager (`crates/core/src/hid/manager.rs`)
handles both methods automatically. However, if your device uses a non-standard
interface number, open a discussion before proceeding.

### Verifying on Linux

```sh
lsusb -d 1532:XXXX -v 2>/dev/null | grep -E "bInterfaceNumber|Usage"
```

Pipe through `sudo` if the device requires elevated permissions for detailed
output.

---

## Step 5 — Add the `devices.json` Entry

The database lives at:

```
crates/core/src/database/devices.json
```

It is compiled directly into the binary with `include_str!`, so no runtime file
path is needed.

### Entry template — keyboard

```json
{
  "name": "Razer Example Keyboard",
  "pids": [
    { "pid": "0x0000", "variant": "US" }
  ],
  "type": "keyboard",
  "connection": "wired",
  "transaction_id": "0x1F",
  "api": "extended",
  "matrix": { "rows": 6, "cols": 22 },
  "layout": "full",
  "features": {
    "lighting": ["static", "breathing", "spectrum", "wave", "reactive", "starlight", "custom_frame", "none"],
    "brightness": true,
    "game_mode": true,
    "macro_keys": false,
    "key_remapping": true
  },
  "firmware_keys": ["Function"],
  "wait_us": [600, 800],
  "quirks": []
}
```

### Entry template — mouse (wired + wireless)

```json
{
  "name": "Razer Example Mouse",
  "pids": [
    { "pid": "0x0000", "variant": "Wired" },
    { "pid": "0x0001", "variant": "Wireless" }
  ],
  "type": "mouse",
  "connection": "dual",
  "transaction_id": "0x1F",
  "api": "extended",
  "led_zones": ["logo", "scroll"],
  "features": {
    "lighting": ["static", "breathing", "spectrum", "reactive", "none"],
    "brightness": true,
    "dpi": { "min": 100, "max": 30000, "stages": 5 },
    "poll_rate": [125, 250, 500, 1000],
    "battery": true,
    "scroll_mode": false
  },
  "wait_us": { "wired": [600, 800], "wireless": [31000, 31100] },
  "quirks": []
}
```

### Field reference

| Field | Type | Description |
|---|---|---|
| `name` | string | Human-readable display name. Match the official Razer marketing name exactly. |
| `pids` | array | One object per USB PID. `pid` is the hex string (e.g. `"0x0257"`). `variant` is a short label: `"US"`, `"JP"`, `"Wired"`, `"Wireless"`, `"Receiver"`, `"Full"`, `"TKL"`, `"Mini"`, etc. |
| `type` | `"keyboard"` or `"mouse"` | Physical device category. |
| `connection` | `"wired"`, `"wireless"`, or `"dual"` | Use `"dual"` when the device has both a wired PID and a wireless PID. |
| `transaction_id` | hex string | The transaction ID of the device in OpenRazer. Not used by the code yet, which always sends `0x1F`: a device that needs another value requires a code change. |
| `api` | `"extended"` or `"standard"` | Always `"extended"` for any device supported by Synapse 3 or later. The standard API is legacy and not actively maintained in razer-kit. |
| `matrix` | `{ "rows": N, "cols": N }` | Keyboard LED matrix dimensions. Omit for mice. Full-size and TKL: `6×22`. Huntsman Mini (60%): `5×15`. |
| `layout` | string | Keyboard form factor: `"full"`, `"tkl"`, `"60%"`. Omit for mice. |
| `led_zones` | string array | Mouse LED zone names: `"logo"` and `"scroll"`, any other is ignored. Omit for keyboards (the matrix covers all zones). |
| `features.lighting` | string array | Supported effect names. Valid values: `"static"`, `"breathing"`, `"spectrum"`, `"wave"`, `"reactive"`, `"starlight"`, `"custom_frame"`, `"wheel"`, `"none"`. |
| `features.brightness` | boolean | Whether brightness control is supported. |
| `features.game_mode` | boolean | Whether the Game Mode key (disables the Windows key) is present. Keyboards only. |
| `features.macro_keys` | boolean | Whether dedicated macro keys are present. |
| `features.key_remapping` | boolean | Whether per-key remapping is supported by razer-kit. |
| `features.dpi` | object | Mouse DPI configuration: `{ "min": 100, "max": 30000, "stages": 5 }`. Omit for keyboards. |
| `features.poll_rate` | integer array | Supported polling rates in Hz. Omit for keyboards. |
| `features.battery` | boolean | Whether the device reports battery level. Wireless devices only. |
| `features.scroll_mode` | boolean | Whether smart scroll wheel mode is supported. Basilisk family. |
| `features.scroll_acceleration` | boolean | Optional. Basilisk family. |
| `features.scroll_smart_reel` | boolean | Optional. Basilisk family. |
| `features.dial` | boolean | Optional. Whether the device has an analog dial (BlackWidow V4 Pro). |
| `features.side_buttons` | integer | Optional. Number of side buttons (Naga family). |
| `firmware_keys` | string array | Optional. Keys the firmware handles alone, so that they can be neither remapped nor used as the Hypershift key. Uses the key codes of `parse_keycode` in `crates/core/src/features/mapping.rs`, for example `"Function"` for Fn. Keyboards only. See [Firmware keys](#firmware-keys). |
| `wait_us` | array or object | Microsecond delay range between feature-report write and read. Use `[min, max]` for single-connection devices. Use `{ "wired": [min, max], "wireless": [min, max] }` for dual devices. razer-kit waits for the minimum: take it from the `*_WAIT_US` constant of the device in OpenRazer, from `600` for wired keyboards to `59900` for some wireless mice. |
| `quirks` | string array | Known quirks for this device. See the quirk table in Step 3. Empty array if none. |

### Adding a device with multiple regional variants

When the same physical keyboard is sold under different PIDs for different regions
(e.g. US ANSI and JP JIS), list all PIDs under the same device entry:

```json
"pids": [
  { "pid": "0x0257", "variant": "US" },
  { "pid": "0x0269", "variant": "JP" }
]
```

The database indexes every PID separately, so both will resolve to the same
`DeviceDescriptor` at runtime.

---

## Step 6 — Test the Entry

### 1. Validate JSON syntax

```sh
cd /path/to/razer-kit
python3 -m json.tool crates/core/src/database/devices.json > /dev/null && echo "JSON OK"
```

Or with `jq` if available:

```sh
jq empty crates/core/src/database/devices.json && echo "JSON OK"
```

### 2. Run the database unit tests

```sh
cargo test -p razer-kit-core --lib database
```

All existing tests must still pass. Those named `bundled_*` read the real
`devices.json` and check rules that hold for any device: no PID declared twice,
ordered delays, known key codes in `firmware_keys`. They cover your entry
without any change.

### 3. Add a test only for new behaviour

Do not write a test that repeats the values of your entry: it would only check
that the JSON was copied twice. A test is needed when the device brings
something new:

- **A new field, quirk or rule in the code**: test it in
  `crates/core/src/database/database.rs` on the made-up devices of `FIXTURE`.
- **A rule every device must follow**: add a `bundled_*` test that goes through
  all the entries, without naming any.

### 4. Verify device discovery with the physical hardware (optional but recommended)

If you have the device available, plug it in and check that it appears in the
app's device list, or temporarily add a quick test binary:

```sh
# Build and run in debug mode
cargo build -p razer-kit-core

# A quick way to verify discovery without a full UI: add a test binary or
# use `cargo run --example discover` if you create one in crates/core/examples/.
```

If the device does not appear, the most common causes are:

- **Wrong PID**: double-check with `lsusb` or System Information.
- **HID permissions** (Linux): make sure the udev rule is installed:
  ```sh
  sudo cp resources/linux/71-razer-kit.rules /etc/udev/rules.d/
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```
- **Wrong interface**: the usage-page/interface-number filter may not match.
  Run `lsusb -v` and compare the interfaces against the logic in
  `crates/core/src/hid/manager.rs`.

### 5. Run the full test suite

```sh
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

All three must pass before opening a PR.

---

## Step 7 — Submit a Pull Request

### PR checklist

Before opening the PR, verify:

- [ ] The JSON is valid (`jq empty devices.json`).
- [ ] `cargo test` passes with zero failures.
- [ ] `cargo clippy -- -D warnings` produces no warnings.
- [ ] `cargo fmt --check` shows no formatting issues.
- [ ] Any new behaviour is tested on the fixture of `database.rs`, not on the values of the entry.
- [ ] The device entry includes all known capabilities (lighting effects, DPI
      range, poll rates, quirks).
- [ ] The keys the firmware keeps for itself are listed in `firmware_keys` (keyboards).
- [ ] If the device has a regional variant (JP, DE, FR, etc.), all PIDs are listed.
- [ ] The PR description mentions the physical device you tested with (or notes
      that it is untested if you are working from OpenRazer data only).

### PR description template

```
## Add support for Razer <Device Name>

**PID(s)**: `0xXXXX` (Wired), `0xXXXX` (Wireless)
**Type**: keyboard / mouse
**API**: extended (transaction_id 0x1F)
**Source**: OpenRazer `razerkbd_driver.c` / physical testing

### What was added
- New entry in `devices.json`
- Tests for new behaviour, if any

### Testing
- [ ] Tested on physical hardware (macOS / Linux)
- [ ] Untested — entry based on OpenRazer source and Razer product page
```

---

## Appendix — Quick Reference

### All known transaction IDs

| Value | Devices |
|---|---|
| `0x1F` | Most Synapse 3+ devices |
| `0x9F` | Some recent keyboards, mostly wireless |
| `0x3F` | Legacy devices (BlackWidow Chroma 2016 and earlier) |
| `0xFF` | Very old devices (pre-2016) |

### LED zone identifiers used in `led_zones`

| String | LED ID byte | Description |
|---|---|---|
| `"logo"` | `0x04` | Logo LED |
| `"scroll"` | `0x01` | Scroll wheel LED |

### Keyboard matrix sizes by form factor

| Form factor | Rows | Cols | Notes |
|---|---|---|---|
| Full-size (100%) | 6 | 22 | Includes numpad |
| TKL (80%) | 6 | 22 | Sparse — numpad columns are absent |
| 60% (Huntsman Mini) | 5 | 15 | `MATRIX_DIMS = [5, 15]` in OpenRazer |

Use the `MATRIX_DIMS` of the device in OpenRazer: only the rows and columns of
the device matrix are sent in a custom frame.

### Useful external references

- OpenRazer driver sources: https://github.com/openrazer/openrazer/tree/master/driver
- Razer device PID list (community wiki): https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/
- Wireshark USB capture guide: https://wiki.wireshark.org/CaptureSetup/USB
- razer-kit protocol reference: `docs/PROTOCOL.md`
