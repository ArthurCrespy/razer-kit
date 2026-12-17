# Razer USB HID Protocol — Technical Reference

> This document describes the USB HID protocol used by razer-kit to communicate with
> Razer peripherals. It is intended as a reference for contributors adding new commands
> or new device support.
>
> All information is derived from the implemented Rust code in `crates/core/src/protocol/`
> and `crates/core/src/hid/`, cross-referenced with the OpenRazer kernel driver source.

---

## Table of Contents

1. [Overview](#1-overview)
2. [90-Byte Packet Structure](#2-90-byte-packet-structure)
3. [CRC Calculation](#3-crc-calculation)
4. [Standard vs Extended API](#4-standard-vs-extended-api)
5. [Transaction ID](#5-transaction-id)
6. [LED Constants](#6-led-constants)
7. [Command Reference](#7-command-reference)
   - [Device Info (class 0x00)](#71-device-info-command-class-0x00)
   - [Extended Lighting (class 0x0F)](#72-extended-lighting-command-class-0x0f)
   - [Mouse DPI (class 0x04)](#73-mouse-dpi-command-class-0x04)
   - [Scroll Wheel (class 0x02)](#74-scroll-wheel-command-class-0x02)
   - [Battery (class 0x07)](#75-battery-command-class-0x07)
8. [Send / Receive Flow](#8-send--receive-flow)
9. [Response Parsing](#9-response-parsing)
10. [Per-Device Timing](#10-per-device-timing)
11. [Known Quirks](#11-known-quirks)
12. [Capturing USB Traffic](#12-capturing-usb-traffic)

---

## 1. Overview

Razer peripherals communicate via the **USB HID Feature Report** mechanism. The host
sends a 90-byte command packet and reads back a 90-byte response packet — no kernel
driver, no daemon, no privileged socket required. All communication happens from
userspace via the `hidapi` library.

The protocol has been essentially unchanged since the BlackWidow Chroma (2014). The
same 90-byte structure, the same CRC, the same command classes are used across the
entire current Razer lineup, with only the specific command IDs and argument layouts
differing per feature.

**Vendor ID (VID)**: `0x1532` — all Razer USB devices.

---

## 2. 90-Byte Packet Structure

Every command sent to a device and every response received from it uses the same
fixed 90-byte layout:

```
Byte(s)  Size  Field               Description
───────  ────  ──────────────────  ────────────────────────────────────────────────
0x00       1   status              Command direction / response status (see below)
0x01       1   transaction_id      Device-specific session token. 0x1F for all
                                   currently supported devices.
0x02–0x03  2   remaining_packets   Big-endian u16. Always 0x0000 for single commands.
0x04       1   protocol_type       Always 0x00.
0x05       1   data_size           Number of meaningful bytes in arguments[].
                                   Trailing bytes are zero-padded but ignored by device.
0x06       1   command_class       Command category (see § 4 and § 7).
0x07       1   command_id          Specific command within the class.
                                   Read commands use command_id | 0x80 (top bit set).
0x08–0x57 80   arguments           Payload. Interpretation is command-specific.
                                   Unused bytes must be 0x00.
0x58       1   crc                 XOR checksum (see § 3).
0x59       1   reserved            Always 0x00.
```

### Status byte values

When **sending** a command, `status` is always `0x00` (new request).

When **receiving** a response, the device sets `status` to one of:

| Value  | Name        | Meaning                                       |
|--------|-------------|-----------------------------------------------|
| `0x00` | New         | Accepted as new command (transitional state)  |
| `0x01` | Busy        | Device is processing a previous command       |
| `0x02` | Ok          | Command executed successfully                 |
| `0x03` | Fail        | Command failed (unsupported parameter, etc.)  |
| `0x04` | Timeout     | Device did not complete in time               |
| `0x05` | Unsupported | Command not implemented for this device       |

In razer-kit, both `Ok` (0x02) and `New` (0x00) are treated as success. The `Busy`
status triggers an automatic retry with exponential backoff (see § 8).

### Rust representation

```rust
// crates/core/src/protocol/packet.rs
pub struct RazerPacket {
    pub status: u8,
    pub transaction_id: u8,
    pub remaining_packets: u16,
    pub protocol_type: u8,
    pub data_size: u8,
    pub command_class: u8,
    pub command_id: u8,
    pub arguments: [u8; 80],
    pub crc: u8,
    pub reserved: u8,
}
```

---

## 3. CRC Calculation

The CRC is a single byte computed as the XOR of bytes at indices **2 through 87**
(inclusive) of the serialised 90-byte buffer — i.e., everything from `remaining_packets`
through the last byte of `arguments`:

```
crc = buf[2] XOR buf[3] XOR buf[4] XOR ... XOR buf[87]
```

In Rust:

```rust
pub fn compute_crc(packet: &[u8; 90]) -> u8 {
    packet[2..88].iter().fold(0u8, |acc, &b| acc ^ b)
}
```

The CRC is placed at byte offset `0x58` (index 88). Byte `0x59` (reserved) is
excluded from the checksum.

On **send**, the CRC is computed at serialisation time from the fully assembled
buffer. The `crc` field of `RazerPacket` is ignored during serialisation.

On **receive**, the response CRC is recomputed and compared against the stored byte.
A mismatch results in a `RazerError::CrcMismatch` and the transaction is aborted.

---

## 4. Standard vs Extended API

Razer has shipped two incompatible lighting API families over the years. razer-kit
implements only the **Extended Matrix API**, which covers all currently supported
devices.

### Standard API (legacy — not implemented)

```
command_class = 0x03
Transaction ID: 0x3F or 0xFF
Used by: BlackWidow Chroma (2014), older Razer keyboards
```

The Standard API encodes the variable_storage and LED type differently and uses a
smaller command set. It is not used by any device in the razer-kit device database.

### Extended Matrix API (all supported devices)

```
command_class = 0x0F
Transaction ID: 0x1F
Used by: all Synapse 3+ devices (keyboards from ~2018 onward, all current mice)
```

The Extended API passes `variable_storage` (VARSTORE/NOSTORE) and `led_id`
explicitly as the first two bytes of `arguments[]`. This makes it flexible enough
to address any LED zone on any device with the same command structure.

The key distinguishing feature is the **command_class**: `0x0F` for extended lighting
vs `0x03` for standard. If a packet is sent to a device that expects the other API,
the device returns status `Unsupported` (0x05).

---

## 5. Transaction ID

The `transaction_id` field is a device-specific token that identifies the "session".
Its purpose is to allow the host to detect stale responses from a previous session.

For **all devices** in the current razer-kit database, the transaction ID is `0x1F`:

```rust
pub const DEFAULT_TRANSACTION_ID: u8 = 0x1F;
```

Historic Razer devices used `0x3F` or `0xFF` — these are only relevant for the
legacy Standard API which razer-kit does not implement.

The transaction ID is set once in `RazerPacket::new()` and never changes during
normal operation. If a device is found that requires a different value, it will
need to be added to the device database and applied before serialisation.

---

## 6. LED Constants

The `arguments[1]` byte in Extended lighting commands identifies which LED zone the
command targets. The following constants are defined in
`crates/core/src/protocol/command.rs`:

| Constant        | Value  | Description                                         |
|-----------------|--------|-----------------------------------------------------|
| `BACKLIGHT_LED` | `0x01` | Main keyboard backlight                             |
| `LOGO_LED`      | `0x01` | Razer logo LED on mice (same value as BACKLIGHT)    |
| `SCROLL_LED`    | `0x04` | Scroll wheel LED on mice                            |
| `SIDE_LED`      | `0x08` | Side strip LEDs (Naga side buttons, underglow)      |

The `arguments[0]` byte is the **storage target**:

| Constant   | Value  | Description                                          |
|------------|--------|------------------------------------------------------|
| `VARSTORE` | `0x01` | Persist the effect to device memory (survives reboot)|
| `NOSTORE`  | `0x00` | Apply the effect in RAM only (lost on device reboot) |

Custom frame row data always uses `NOSTORE` (0x00) since the frame is applied
transiently and re-sent by the driver on demand. When a custom effect is saved,
razer-kit first stores a static effect of its most used color with `VARSTORE`, so
that the device is not left with an older effect once unplugged.

---

## 7. Command Reference

The `command_id` convention: **read** (query) commands have the top bit set (`| 0x80`),
while **write** (set) commands do not. For example, `get_firmware_version` uses
command_id `0x81` which is `0x01 | 0x80`.

---

### 7.1 Device Info (command_class = 0x00)

These commands are common to all devices — keyboards and mice.

#### Get Firmware Version

| Field          | Value   |
|----------------|---------|
| command_class  | `0x00`  |
| command_id     | `0x81`  |
| data_size      | `0x02`  |
| arguments      | (none)  |

**Response**: `arguments[0]` = major version, `arguments[1]` = minor version.
Example: `0x01 0x03` = firmware v1.3.

#### Get Serial Number

| Field          | Value   |
|----------------|---------|
| command_class  | `0x00`  |
| command_id     | `0x82`  |
| data_size      | `0x16`  |
| arguments      | (none)  |

**Response**: `arguments[0..21]` = ASCII string, NUL-terminated and trimmed.
Example: `"PM2112L00000123"`.

#### Get Device Mode

| Field          | Value   |
|----------------|---------|
| command_class  | `0x00`  |
| command_id     | `0x84`  |
| data_size      | `0x02`  |
| arguments      | (none)  |

**Response**: `arguments[0]` = mode byte. `0x00` = normal mode, `0x03` = driver mode.

#### Set Device Mode

| Field             | Value         |
|-------------------|---------------|
| command_class     | `0x00`        |
| command_id        | `0x04`        |
| data_size         | `0x02`        |
| arguments[0]      | mode          |
| arguments[1]      | param         |

**Usage**: Set `mode = 0x03`, `param = 0x00` to put the device into driver mode.
Driver mode is required by some devices before custom frame commands will be accepted
(see `RequiresDriverMode` quirk in § 11).

#### Set Polling Rate

| Field          | Value         |
|----------------|---------------|
| command_class  | `0x00`        |
| command_id     | `0x05`        |
| data_size      | `0x01`        |
| arguments[0]   | rate byte     |

**Rate byte encoding**:

| Value  | Rate    | Notes                          |
|--------|---------|--------------------------------|
| `0x01` | 1000 Hz | Standard maximum               |
| `0x02` | 500 Hz  |                                |
| `0x04` | 250 Hz  |                                |
| `0x08` | 125 Hz  |                                |
| `0x10` | 2000 Hz | Extended — requires device support |
| `0x20` | 4000 Hz | Extended — requires device support |
| `0x40` | 8000 Hz | Extended — requires device support |

#### Get Polling Rate

| Field          | Value   |
|----------------|---------|
| command_class  | `0x00`  |
| command_id     | `0x85`  |
| data_size      | `0x01`  |
| arguments      | (none)  |

**Response**: `arguments[0]` = rate byte (same encoding as Set Polling Rate).

---

### 7.2 Extended Lighting (command_class = 0x0F)

All effect commands use `command_id = 0x02` with the effect type encoded inside
`arguments[2]`. Brightness uses `command_id = 0x04` / `0x84`. Custom frame row
upload uses `command_id = 0x03`.

The first two argument bytes are always:
- `arguments[0]` = store (VARSTORE / NOSTORE)
- `arguments[1]` = led (LED zone identifier)

#### Effect ID Map

| Effect       | arguments[2] |
|--------------|-------------|
| None (off)   | `0x00`      |
| Static       | `0x01`      |
| Breathing    | `0x02`      |
| Spectrum     | `0x03`      |
| Wave         | `0x04`      |
| Reactive     | `0x05`      |
| Custom Frame | `0x08` (apply) |
| Starlight    | `0x07`      |

#### Set Effect: Static

| Field          | Value                      |
|----------------|----------------------------|
| command_class  | `0x0F`                     |
| command_id     | `0x02`                     |
| data_size      | `0x09`                     |
| arguments[0]   | store                      |
| arguments[1]   | led                        |
| arguments[2]   | `0x01` (Static effect ID)  |
| arguments[3–4] | `0x00` (padding)           |
| arguments[5]   | `0x01` (colour count)      |
| arguments[6]   | R                          |
| arguments[7]   | G                          |
| arguments[8]   | B                          |

#### Set Effect: Breathing

data_size varies by breathing type:

| breath_type | data_size | Description                     |
|-------------|-----------|----------------------------------|
| `0x01`      | `0x09`    | Single colour                    |
| `0x02`      | `0x0C`    | Dual colour                      |
| `0x03`      | `0x06`    | Random (no colour bytes needed)  |

| Field          | Value                         |
|----------------|-------------------------------|
| command_class  | `0x0F`                        |
| command_id     | `0x02`                        |
| data_size      | see table above               |
| arguments[0]   | store                         |
| arguments[1]   | led                           |
| arguments[2]   | `0x02` (Breathing effect ID)  |
| arguments[3]   | breath_type (types 1 and 2; `0x00` for type 3) |
| arguments[4]   | `0x00` (reserved)             |
| arguments[5]   | colour count (`0x01` type 1, `0x02` type 2; `0x00` for type 3) |
| arguments[6]   | R1 (types 1 and 2)            |
| arguments[7]   | G1 (types 1 and 2)            |
| arguments[8]   | B1 (types 1 and 2)            |
| arguments[9]   | R2 (type 2 only)              |
| arguments[10]  | G2 (type 2 only)              |
| arguments[11]  | B2 (type 2 only)              |

#### Set Effect: Wave

| Field          | Value                      |
|----------------|----------------------------|
| command_class  | `0x0F`                     |
| command_id     | `0x02`                     |
| data_size      | `0x06`                     |
| arguments[0]   | store                      |
| arguments[1]   | led                        |
| arguments[2]   | `0x04` (Wave effect ID)    |
| arguments[3]   | direction: `0x01`=left→right, `0x02`=right→left |
| arguments[4]   | speed (1–255, lower = faster) |

#### Set Effect: Spectrum

| Field          | Value                         |
|----------------|-------------------------------|
| command_class  | `0x0F`                        |
| command_id     | `0x02`                        |
| data_size      | `0x06`                        |
| arguments[0]   | store                         |
| arguments[1]   | led                           |
| arguments[2]   | `0x03` (Spectrum effect ID)   |

#### Set Effect: Reactive

| Field          | Value                          |
|----------------|--------------------------------|
| command_class  | `0x0F`                         |
| command_id     | `0x02`                         |
| data_size      | `0x09`                         |
| arguments[0]   | store                          |
| arguments[1]   | led                            |
| arguments[2]   | `0x05` (Reactive effect ID)    |
| arguments[3]   | `0x00` (padding)               |
| arguments[4]   | speed: `0x01`=fast, `0x04`=slow |
| arguments[5]   | `0x01` (colour count)          |
| arguments[6]   | R                              |
| arguments[7]   | G                              |
| arguments[8]   | B                              |

#### Set Effect: Starlight

data_size varies by starlight type:

| starlight_type | data_size | Description   |
|----------------|-----------|---------------|
| `0x01`         | `0x09`    | Single colour |
| `0x02`         | `0x0C`    | Dual colour   |
| `0x03`         | `0x06`    | Random        |

| Field          | Value                           |
|----------------|---------------------------------|
| command_class  | `0x0F`                          |
| command_id     | `0x02`                          |
| data_size      | see table above                 |
| arguments[0]   | store                           |
| arguments[1]   | led                             |
| arguments[2]   | `0x07` (Starlight effect ID)    |
| arguments[3]   | `0x00` (reserved)               |
| arguments[4]   | speed                           |
| arguments[5]   | colour count (`0x01` type 1, `0x02` type 2; `0x00` for type 3) |
| arguments[6]   | R1 (types 1 and 2)              |
| arguments[7]   | G1 (types 1 and 2)              |
| arguments[8]   | B1 (types 1 and 2)              |
| arguments[9]   | R2 (type 2 only)                |
| arguments[10]  | G2 (type 2 only)                |
| arguments[11]  | B2 (type 2 only)                |

#### Set Effect: None (off)

| Field          | Value                    |
|----------------|--------------------------|
| command_class  | `0x0F`                   |
| command_id     | `0x02`                   |
| data_size      | `0x06`                   |
| arguments[0]   | store                    |
| arguments[1]   | led                      |
| arguments[2]   | `0x00` (None effect ID)  |

#### Set Brightness

| Field          | Value    |
|----------------|----------|
| command_class  | `0x0F`   |
| command_id     | `0x04`   |
| data_size      | `0x03`   |
| arguments[0]   | store    |
| arguments[1]   | led      |
| arguments[2]   | level (0–255) |

#### Get Brightness

| Field          | Value    |
|----------------|----------|
| command_class  | `0x0F`   |
| command_id     | `0x84`   |
| data_size      | `0x03`   |
| arguments[0]   | store    |
| arguments[1]   | led      |

**Response**: `arguments[2]` = current brightness level (0–255).

#### Send Custom Frame Row

This command uploads one row of per-key RGB data. Send one packet per row of the
device matrix (5 rows × 15 columns on the Huntsman Mini), then follow with
`ext_custom_frame_apply`.

| Field              | Value                                         |
|--------------------|-----------------------------------------------|
| command_class      | `0x0F`                                        |
| command_id         | `0x03`                                        |
| data_size          | `5 + (num_keys × 3)`                          |
| arguments[0]       | `0x00` (left at 0)                            |
| arguments[1]       | `0x00` (left at 0)                            |
| arguments[2]       | row index (0 to rows − 1)                     |
| arguments[3]       | start_col (first column index, inclusive)     |
| arguments[4]       | end_col (last column index, inclusive)        |
| arguments[5..]     | RGB bytes: [R, G, B, R, G, B, ...] per key   |

Maximum payload per row: 25 keys × 3 bytes = 75 bytes (fits within the 80-byte
arguments array with 5 bytes of header).

Wait at least **1 ms** between consecutive row packets to avoid the device dropping
packets.

#### Apply Custom Frame

Send this after all row data has been uploaded to activate the custom frame effect.

| Field          | Value                      |
|----------------|----------------------------|
| command_class  | `0x0F`                     |
| command_id     | `0x02`                     |
| data_size      | `0x0C`                     |
| arguments[0]   | `0x00` (left at 0)         |
| arguments[1]   | `0x00` (left at 0)         |
| arguments[2]   | `0x08` (Custom Frame effect ID) |

---

### 7.3 Mouse DPI (command_class = 0x04)

#### Set DPI (X/Y)

DPI values are encoded as big-endian 16-bit integers. For example, 16000 DPI =
`0x3E80` → bytes `[0x3E, 0x80]`.

| Field          | Value                       |
|----------------|-----------------------------|
| command_class  | `0x04`                      |
| command_id     | `0x05`                      |
| data_size      | `0x07`                      |
| arguments[0]   | `0x00` (variable_storage)   |
| arguments[1]   | dpi_x high byte             |
| arguments[2]   | dpi_x low byte              |
| arguments[3]   | dpi_y high byte             |
| arguments[4]   | dpi_y low byte              |
| arguments[5–6] | `0x00` (padding)            |

#### Get DPI (X/Y)

| Field          | Value                     |
|----------------|---------------------------|
| command_class  | `0x04`                    |
| command_id     | `0x85`                    |
| data_size      | `0x07`                    |
| arguments[0]   | `0x00` (variable_storage) |

**Response**: `arguments[1..2]` = dpi_x (big-endian), `arguments[3..4]` = dpi_y.

#### Set DPI Stages

Configures up to 5 programmable DPI stages. The active stage is 1-indexed in
the protocol (razer-kit converts from 0-indexed internally).

| Field                | Value                                        |
|----------------------|----------------------------------------------|
| command_class        | `0x04`                                       |
| command_id           | `0x06`                                       |
| data_size            | `2 + (count × 7)`                            |
| arguments[0]         | `0x00` (variable_storage)                    |
| arguments[1]         | active_stage (1-indexed)                     |
| arguments[2 + i×7]   | stage number (1-indexed)                     |
| arguments[3 + i×7]   | dpi_x high byte for stage i                  |
| arguments[4 + i×7]   | dpi_x low byte for stage i                   |
| arguments[5 + i×7]   | dpi_y high byte for stage i                  |
| arguments[6 + i×7]   | dpi_y low byte for stage i                   |
| arguments[7–8 + i×7] | `0x00` (padding)                             |

---

### 7.4 Scroll Wheel (command_class = 0x02)

These commands are specific to the Basilisk V3 Pro and Basilisk V3 Pro 35K.

#### Set Scroll Mode

| Field          | Value                                        |
|----------------|----------------------------------------------|
| command_class  | `0x02`                                       |
| command_id     | `0x14`                                       |
| data_size      | `0x02`                                       |
| arguments[0]   | `0x00`                                       |
| arguments[1]   | `0x00` = tactile (notched), `0x01` = free-spin |

#### Set Scroll Acceleration

| Field          | Value                              |
|----------------|------------------------------------|
| command_class  | `0x02`                             |
| command_id     | `0x16`                             |
| data_size      | `0x02`                             |
| arguments[0]   | `0x00`                             |
| arguments[1]   | `0x00` = disabled, `0x01` = enabled |

#### Set Smart Reel

Smart Reel automatically switches between tactile and free-spin modes based on
scroll speed.

| Field          | Value                              |
|----------------|------------------------------------|
| command_class  | `0x02`                             |
| command_id     | `0x18`                             |
| data_size      | `0x02`                             |
| arguments[0]   | `0x00`                             |
| arguments[1]   | `0x00` = disabled, `0x01` = enabled |

---

### 7.5 Battery (command_class = 0x07)

Applicable to wireless mice (Viper V3 Pro wireless, Basilisk V3 Pro wireless,
Basilisk V3 Pro 35K wireless, Naga V2 HyperSpeed).

#### Get Battery Level

| Field          | Value   |
|----------------|---------|
| command_class  | `0x07`  |
| command_id     | `0x80`  |
| data_size      | `0x02`  |
| arguments[0]   | `0x00`  |

**Response**: `arguments[1]` = battery level, 0–255.
To convert to percentage: `(level as f32 / 255.0 * 100.0) as u8`.

#### Get Charging Status

| Field          | Value   |
|----------------|---------|
| command_class  | `0x07`  |
| command_id     | `0x84`  |
| data_size      | `0x02`  |
| arguments[0]   | `0x00`  |

**Response**: `arguments[1]` = `0x00` (not charging) or `0x01` (charging).

---

## 8. Send / Receive Flow

The protocol uses the **HID Feature Report** mechanism, not interrupt or bulk
transfers. Both the command and the response use the same report ID (`0x00`).

### Report ID prefix

hidapi requires the first byte of every feature report buffer to be the Report ID.
Since Razer uses Report ID `0x00`, the actual on-wire buffer is 91 bytes
(1 byte Report ID + 90 bytes payload):

```
Wire buffer (91 bytes):
[0x00] [status] [transaction_id] [remaining_hi] [remaining_lo] [protocol_type]
[data_size] [command_class] [command_id] [arg0] ... [arg79] [crc] [reserved]
 ^ReportID  ^--- 90-byte RazerPacket payload starts here ---^
```

### Full send/receive sequence

```
1. Serialise RazerPacket → [u8; 90] (CRC is computed during serialisation)

2. Prepend Report ID 0x00 to get [u8; 91]

3. hid.send_feature_report(&send_buf[0..91])
   → OS writes the 91 bytes to the device's control endpoint

4. sleep(wait_us.0)          ← device-specific delay (see § 10)
   This gives the device time to process the command and prepare the response.
   Too short and get_feature_report returns the previous response or garbage.

5. recv_buf[0] = 0x00        ← Report ID must be pre-filled
   hid.get_feature_report(&mut recv_buf[0..91])
   → OS reads 91 bytes from the device's control endpoint

6. Extract bytes [1..91] → [u8; 90]

7. RazerPacket::from_bytes(&raw)

8. verify_crc() — abort with CrcMismatch if it fails

9. Inspect response.status:
   - Ok (0x02) or New (0x00) → success, extract response data
   - Busy (0x01)             → retry with exponential backoff
   - any other               → propagate as error
```

### Retry policy

When the device returns `Busy`, razer-kit retries up to `DEFAULT_MAX_RETRIES = 3`
times with exponential backoff starting at 100 ms:

```
Attempt 1 → wait 100 ms → Attempt 2 → wait 200 ms → Attempt 3 → wait 400 ms → fail
```

Any status other than `Busy` propagates immediately without retry.

---

## 9. Response Parsing

The response packet has the same 90-byte structure as the command. The `status`
field in the response reflects the outcome. The `arguments[]` array contains
the requested data for read commands.

### Extracted fields

| Method              | Source bytes                | Description                    |
|---------------------|-----------------------------|--------------------------------|
| `firmware_version`  | `arguments[0]`, `[1]`       | (major, minor)                 |
| `serial_number`     | `arguments[0..22]`          | ASCII, NUL-trimmed             |
| `dpi`               | `arguments[1..2]`, `[3..4]` | (dpi_x, dpi_y), big-endian u16 |
| `battery_level`     | `arguments[1]`              | 0–255                          |
| `brightness`        | `arguments[2]`              | 0–255 (ext_get_brightness)     |

Note the DPI response layout: byte `arguments[0]` is `variable_storage` (echoed
back), so the X axis starts at `arguments[1]`.

---

## 10. Per-Device Timing

The delay between `send_feature_report` and `get_feature_report` must be tuned per
device. Too short and the response is garbage or the previous packet is returned.
Too long wastes time.

Delays are stored in `crates/core/src/database/devices.json` as `wait_us: [min, max]`
(microseconds). The `min` value is what razer-kit actually sleeps for.

### Wired keyboards

| Device                    | PIDs                    | wait_us (min, max) |
|---------------------------|-------------------------|--------------------|
| Huntsman Mini             | `0x0257`, `0x0269`      | 600 µs, 800 µs     |
| Huntsman V3 Pro           | `0x02A6`                | 600 µs, 800 µs     |
| Huntsman V3 Pro TKL       | `0x02A7`                | 600 µs, 800 µs     |
| Huntsman V3 Pro Mini      | `0x02B0`                | 600 µs, 800 µs     |
| Huntsman V3 Pro 8KHz      | `0x02CF`                | 600 µs, 800 µs     |
| BlackWidow V4             | `0x0287`                | 600 µs, 800 µs     |
| BlackWidow V4 Pro         | `0x028D`                | 600 µs, 800 µs     |

### Mice (connection-dependent)

| Device                  | Wired PIDs          | Wired delay  | Wireless PIDs       | Wireless delay |
|-------------------------|---------------------|--------------|---------------------|----------------|
| Viper V3 Pro            | `0x00C0`            | 600/800 µs   | `0x00C1`            | 900/1000 µs    |
| Basilisk V3 Pro         | `0x00AA`            | 600/800 µs   | `0x00AB`            | 900/1000 µs    |
| Basilisk V3 Pro 35K     | `0x00CC`            | 600/800 µs   | `0x00CD`            | 900/1000 µs    |
| Naga V2 HyperSpeed      | n/a (receiver only) | —            | `0x00B4`            | 900/1000 µs    |

Wireless devices and USB receivers require longer delays because the HID command
must be relayed over the 2.4 GHz wireless link before the device can process it.

---

## 11. Known Quirks

Quirks are stored as string tags in `devices.json` and checked at runtime via
`DeviceDescriptor::has_quirk(name)`.

### `RequiresDriverMode`

**Affected devices**: Huntsman V3 Pro, Huntsman V3 Pro TKL, Huntsman V3 Pro Mini,
Huntsman V3 Pro 8KHz, BlackWidow V4 Pro.

These devices will not accept custom frame row packets until they have been placed
in driver mode. razer-kit sends this command automatically during device
initialisation:

```
set_device_mode(mode=0x03, param=0x00)
```

This sets the device to mode `0x03` (driver mode) as opposed to the default
`0x00` (normal/hardware mode). In normal mode the device runs its own internal
lighting engine; in driver mode it defers to the host for all lighting.

### `ExtendedPollingRate`

**Affected devices**: Huntsman V3 Pro 8KHz, Viper V3 Pro, Basilisk V3 Pro 35K.

These devices support polling rates beyond 1000 Hz (2000, 4000, 8000 Hz). The
extended polling rate codes (`0x10`, `0x20`, `0x40`) are sent via the same
`set_poll_rate` command. The device must be capable and the USB port must support
the required bandwidth.

### `WheelEffect`

**Affected devices**: BlackWidow V4, BlackWidow V4 Pro.

These keyboards have a media dial/wheel. The lighting for the wheel element is a
separate LED zone not present on other keyboards. The `wheel` feature tag in
`devices.json` indicates this zone is available.

### `ReceiverProxy`

**Affected devices**: Naga V2 HyperSpeed.

This device is wireless-only and communicates exclusively through its USB receiver
dongle. The host talks to the receiver (PID `0x00B4`) and the receiver relays
commands to the mouse over the air. This is transparent at the HID level but
contributes to higher latency, hence the `WirelessExtraDelay` quirk.

### `WirelessExtraDelay`

**Affected devices**: Naga V2 HyperSpeed.

Due to the receiver proxy, an extra inter-packet delay is necessary. The `wait_us`
for this device is `[900, 1000]` — the same as other wireless devices.

### HID interface selection

A Razer peripheral exposes multiple HID interfaces. The correct control interface
must be identified:

- **Keyboards**: interface 2 (the generic desktop / mouse usage page interface
  is the one that accepts control feature reports, even on a keyboard).
- **Mice**: interface 0 (the primary mouse interface also accepts feature reports).

The reliable method is to filter by HID Usage Page `0x0001` (Generic Desktop) and
Usage `0x0002` (Mouse). On Linux with `hidraw`, these fields are available. On
macOS or with the libusb backend, `usage_page()` may return `0` — fall back to
`interface_number == 2` for keyboards.

---

## 12. Capturing USB Traffic

To reverse-engineer a new command (e.g., a feature not yet implemented) or to
verify what Synapse sends to a specific device, capture the raw USB traffic.

### macOS — Wireshark + USBPcap

macOS does not natively expose USB pcap. The recommended approach is to use a
Linux VM or boot into Linux for capture.

### Linux — usbmon + Wireshark

1. Load the kernel module:
   ```
   sudo modprobe usbmon
   ```

2. Find the USB bus of your Razer device:
   ```
   lsusb | grep Razer
   # e.g. Bus 003 Device 007: ID 1532:0257 Razer USA, Ltd Huntsman Mini
   ```

3. Open Wireshark, select interface `usbmon3` (for bus 3).

4. Filter to your device (device address 7 in this example):
   ```
   usb.device_address == 7
   ```

5. Trigger the Synapse action you want to capture.

6. Look for URB_CONTROL packets (type `SET_REPORT` for commands, `GET_REPORT`
   for responses). The data payload is the 91-byte buffer (Report ID + 90-byte packet).

### Decoding a captured packet

Strip the first byte (Report ID `0x00`) and apply the layout from § 2:

```
Byte  0    = status (will be 0x00 for outgoing commands)
Byte  1    = transaction_id
Bytes 2–3  = remaining_packets (should be 0x0000)
Byte  4    = protocol_type (should be 0x00)
Byte  5    = data_size
Byte  6    = command_class
Byte  7    = command_id
Bytes 8–87 = arguments
Byte  88   = crc (verify with XOR of bytes 2..87)
Byte  89   = reserved
```

### Adding the command to razer-kit

Once you have identified the command class, command ID, data_size, and argument
layout from the capture:

1. Add a constructor method to `impl RazerPacket` in
   `crates/core/src/protocol/command.rs`, following the existing pattern.
2. Write unit tests in `tests/command_tests.rs` verifying the class, ID,
   data_size, argument positions, and CRC validity.
3. If the command requires a new response field, add an extraction method to
   `RazerResponse` in `crates/core/src/protocol/response.rs`.
4. Expose it through a Tauri command in `src-tauri/src/commands.rs` if user-facing.

See `docs/ADDING_DEVICES.md` for the full guide to adding a new device.

---

*This document reflects the state of the implementation as of razer-kit v0.1.
For the authoritative source, refer to the Rust code in `crates/core/src/protocol/`
and the OpenRazer project at https://github.com/openrazer/openrazer.*
