# A5 Probe Protocol — Read-Only Inventory (protocol 5)

**Status:** A3 protocol 3 and A4 protocol 4 probes are verified on the V2440 (A4 captured
from CI run `51396246785`, see the on-device sections below). **A5 (protocol 5, daemon
0.3.0)** fixes the trailing NUL in `selinux_context` and adds read-only bridge-readiness
facts: `input_caps` (evdev multitouch axis queries via `EVIOCGABS`/`EVIOCGPROP` on an
`O_RDONLY|O_NONBLOCK` fd — no events read, nothing grabbed), `backlight_brightness`,
`battery_capacity`/`battery_status`, `thermal_zones` and `vintf_manifests`. A5 is tested
on the host/CI; on-device verification is recorded in `docs/app-milestone-a5.md`.

---

## Purpose

The `probe` command gives the launcher a one-shot, read-only inventory of the host
environment so it can decide what iOS features are viable **before** committing to a boot.
It runs on top of the A1 stub (no kernel loaded, no XNU, no image set).

---

## Safety Properties

- **No writes** of any kind. No file creation, no modification, no write to `/data`, no
  `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`.
- **Device nodes:** `stat(2)` only on the fixed `/dev` paths. A5 additionally opens
  `/dev/input/<event>` with `O_RDONLY | O_NONBLOCK | O_CLOEXEC` **only** to issue the
  passive capability ioctls `EVIOCGABS(ABS_MT_POSITION_X/Y, ABS_MT_SLOT,
  ABS_MT_TOUCH_MAJOR/MINOR)` and `EVIOCGPROP`. It never calls `read()` on the fd, never
  calls `EVIOCGRAB`, never writes, never `mmap`s and never touches DRM/KMS. In an
  unprivileged run the open fails with `EACCES` and the device is simply absent from
  `input_caps` (`[]`).
- **Text files read:** small files under `/proc/sys`, `/proc/bus/input/devices`,
  `/sys/class/leds/lcd-backlight/{max_brightness,brightness}`,
  `/sys/class/power_supply/battery/{capacity,status}`. Directory entry names are listed
  under fixed prefixes (including `/dev/input`, `/dev/dma_heap`, `/sys/class/thermal` and
  `/vendor/etc/vintf/manifest`). `stat(/vendor/etc/vintf/manifest.xml)` counts the main
  VINTF manifest. No KMS/DRM modeset.
- **No process spawns**, no network, no binder/IPC, no `su`, no capability elevation.
- **All errors are treated as "unavailable"** — `null` / `false` / empty list. The daemon
  never panics on missing or unreadable paths.
- **State machine unchanged**. `probe` works in `idle` and `running` and does not transition
  state.

---

## Command Schema

Request (newline-delimited JSON on stdin):

```json
{"id": 9, "cmd": "probe"}
```

- `id` is optional (echoed back for pairing).
- Matching is case/space-insensitive via `req.cmd.trim().to_ascii_lowercase()`.

---

## Reply Schema

The JSON below is an **illustrative placeholder** for the shape only; values are from an
A3-style example and must not be read as V2440 facts (see the on-device section below for
captured values).

```json
{
  "id": 9,
  "cmd": "probe",
  "ok": true,
  "state": "idle",
  "message": "probe complete (read-only; no writes, no event reads)",
  "data": {
    "read_only": true,
    "uid": 0,
    "root": true,
    "selinux_context": "u:r:su:s0",
    "kernel_release": "5.15.147-g4e2c1b2",
    "unprivileged_userfaultfd": "0",
    "present": {
      "mali0": true,
      "dri_card0": true,
      "dri_renderD128": false,
      "dma_heap_system": true,
      "udmabuf": false,
      "libvulkan": true,
      "vendor_libvulkan": false,
      "libGLESv2": true,
      "binder": true,
      "hwbinder": true,
      "vndbinder": true,
      "ashmem": true,
      "proc_config_gz": true
    },
    "dma_heap": ["system", "system-uncached"],
    "vulkan_icd": [],
    "vulkan_hal": ["/vendor/lib64/hw/vulkan.mali.so"],
    "input_nodes": ["event0", "event4"],
    "input_devices": [
      {
        "name": "vivo_ts",
        "handlers": ["event4", "idleexit", "perfmgr"],
        "event": "event4"
      }
    ],
    "input_caps": [
      {
        "event": "event4",
        "name": "vivo_ts",
        "direct": true,
        "slots": 10,
        "x_min": 0,
        "x_max": 10799,
        "y_min": 0,
        "y_max": 23999,
        "touch_major_max": 31,
        "touch_minor_max": 31
      }
    ],
    "backlight_max": "3515",
    "backlight_brightness": "1445",
    "battery_capacity": "61",
    "battery_status": "Charging",
    "thermal_zones": 37,
    "vintf_manifests": 36,
    "ios_data_dir": true,
    "ios_data_image": false
  }
}
```

### `data` Keys — Exact Set and Types

| Key | Type | Notes |
|-----|------|-------|
| `read_only` | `bool` | Always `true`. |
| `uid` | `number \| null` | From `/proc/self/status` `Uid:` field; `null` if unreadable. |
| `root` | `bool` | `uid == 0`. |
| `selinux_context` | `string \| null` | From `/proc/self/attr/current`, trimmed; `null` if empty/unreadable. |
| `kernel_release` | `string \| null` | `/proc/sys/kernel/osrelease`, trimmed; `null` if empty/unreadable. |
| `unprivileged_userfaultfd` | `string \| null` | `/proc/sys/vm/unprivileged_userfaultfd`, trimmed; `null` if empty/unreadable. |
| `present` | `object` | Exactly 13 boolean keys (see table below). |
| `dma_heap` | `array[string]` | Sorted entry names from `/dev/dma_heap`. `[]` if the dir or any entry is unreadable. |
| `vulkan_icd` | `array[string]` | Sorted **full paths** of regular `*.json` files in `/system/etc/vulkan/icd.d`, `/vendor/etc/vulkan/icd.d`, `/product/etc/vulkan/icd.d`. `[]` if none. |
| `vulkan_hal` | `array[string]` | Sorted **full paths** of regular files in `/system/lib64/hw`, `/vendor/lib64/hw` whose filename matches `vulkan.*.so`. `[]` if none. |
| `input_nodes` | `array[string]` | Sorted entry names from `/dev/input`. `[]` if unreadable. |
| `input_devices` | `array[object]` | Records parsed from `/proc/bus/input/devices`, in file order; `[]` if unreadable. |
| `input_caps` | `array[object]` | Multitouch capability facts for devices exposing `ABS_MT_POSITION_X/Y`; file order; `[]` if unreadable/unprivileged. |
| `backlight_max` | `string \| null` | Trimmed `/sys/class/leds/lcd-backlight/max_brightness`; `null` if unreadable/empty. |
| `backlight_brightness` | `string \| null` | Trimmed `/sys/class/leds/lcd-backlight/brightness` (current); `null` if unreadable/empty. |
| `battery_capacity` | `string \| null` | Trimmed `/sys/class/power_supply/battery/capacity`; `null` if unreadable/empty. |
| `battery_status` | `string \| null` | Trimmed `/sys/class/power_supply/battery/status`; `null` if unreadable/empty. |
| `thermal_zones` | `number \| null` | Count of `thermal_zone*` entries in `/sys/class/thermal`; `null` if the directory is unreadable. |
| `vintf_manifests` | `number \| null` | 1 if `/vendor/etc/vintf/manifest.xml` is a file + count of `*.xml` fragments in `/vendor/etc/vintf/manifest`; `null` if neither exists. |
| `ios_data_dir` | `bool` | `stat(/data/iOS_data)` is a directory. |
| `ios_data_image` | `bool` | `stat(/data/iOS_data/ios.img)` is a file. |

#### `input_devices[]` objects — exact keys

| Key | Type | Notes |
|-----|------|-------|
| `name` | `string` | Raw text between the outer double quotes of `N: Name="..."`; non-empty. No unescaping is applied (the kernel prints the name verbatim). Records without a name are skipped. |
| `handlers` | `array[string]` | `H: Handlers=` tokens split on whitespace, in file order. |
| `event` | `string \| null` | First handler matching `event<digits>` (e.g. `event4`), else `null`. |

#### `input_caps[]` objects — exact keys

| Key | Type | Notes |
|-----|------|-------|
| `event` | `string` | Node name (`event4`). |
| `name` | `string` | Device name from `/proc/bus/input/devices`. |
| `direct` | `bool` | `INPUT_PROP_DIRECT` bit from `EVIOCGPROP`. |
| `slots` | `number \| null` | `ABS_MT_SLOT` maximum + 1 (10 on `vivo_ts`); `null` if the axis is not reported. |
| `x_min`, `x_max` | `number` | `EVIOCGABS(ABS_MT_POSITION_X)` minimum/maximum (`0..10799` on V2440). |
| `y_min`, `y_max` | `number` | `EVIOCGABS(ABS_MT_POSITION_Y)` minimum/maximum (`0..23999` on V2440). |
| `touch_major_max` | `number \| null` | `EVIOCGABS(ABS_MT_TOUCH_MAJOR)` maximum, else `null`. |
| `touch_minor_max` | `number \| null` | `EVIOCGABS(ABS_MT_TOUCH_MINOR)` maximum, else `null`. |

#### `present` Sub-Keys (all `bool`)

| Key | Path checked |
|-----|--------------|
| `mali0` | `/dev/mali0` |
| `dri_card0` | `/dev/dri/card0` |
| `dri_renderD128` | `/dev/dri/renderD128` |
| `dma_heap_system` | `/dev/dma_heap/system` |
| `udmabuf` | `/dev/udmabuf` |
| `libvulkan` | `/system/lib64/libvulkan.so` (regular file) |
| `vendor_libvulkan` | `/vendor/lib64/libvulkan.so` (regular file) |
| `libGLESv2` | `/system/lib64/libGLESv2.so` (regular file) |
| `binder` | `/dev/binder` |
| `hwbinder` | `/dev/hwbinder` |
| `vndbinder` | `/dev/vndbinder` |
| `ashmem` | `/dev/ashmem` |
| `proc_config_gz` | `/proc/config.gz` (regular file) |

---

## Event Lines (Emitted Before the Reply)

The daemon emits nine `Event::info` lines (`event: "log", level: "info"`) in this exact
order. The launcher displays them in its log view.

```
probe: read-only inventory (no writes; evdev opened read-only for capability ioctls, no events read)
probe: uid=0 selinux=u:r:su:s0 kernel=5.15.147-g4e2c1b2
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[system,system-uncached] vulkan_icd=[] vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]
probe: libvulkan=yes vendor_libvulkan=no libGLESv2=yes ios_data_dir=yes ios_data_image=no
probe: input_nodes=[event0,event4] input_devices=[vivo_ts=event4]
probe: binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515
probe: input_caps=[event4:vivo_ts x=0..10799 y=0..23999 slots=10 direct=yes major_max=31 minor_max=31]
probe: backlight=1445/3515 battery=61% Charging thermal_zones=37 vintf_manifests=36
```

- Missing/unreadable values render as `?` (uid/selinux/kernel/backlight_max/device event/
  caps fields/counts) or `no`/`[]` (booleans/arrays).
- `input_devices` pairs are `name=event` joined by `;`. Names are emitted as read; the
  actual `input_devices` JSON array is authoritative if a device name ever contains `;` or
  `=`.
- `input_caps` entries are `event:name x=min..max y=min..max slots=N direct=yes|no
  major_max=N minor_max=N` joined by `;`; the JSON array is authoritative.

---

## On-device A3 probe output (protocol 3, captured 2026-12-23)

These lines were captured on the V2440 from the A3 APK (`0.2.0-a3`, protocol 3) before the
A4 additions. Unprivileged fallback daemon (`uid=10715`,
`u:r:untrusted_app:s0:c203,c258,c512,c768`):

```
probe: read-only inventory (no device nodes opened, nothing written)
probe: uid=10715 selinux=u:r:untrusted_app:s0:c203,c258,c512,c768 kernel=?
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[mtk_2d_fr_region,mtk_2d_fr_region-aligned,mtk_mm,mtk_mm-uncached,mtk_prot_page-uncached,mtk_prot_region,mtk_prot_region-aligned,mtk_svp_page-uncached,mtk_svp_region,mtk_svp_region-aligned,mtk_tui_region,mtk_tui_region-aligned,mtk_wfd_page-uncached,mtk_wfd_region,mtk_wfd_region-aligned,system,system-uncached] vulkan_icd=[] vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]
probe: libvulkan=yes vendor_libvulkan=no libGLESv2=yes ios_data_dir=yes ios_data_image=no
reply| probe: probe complete (read-only; nothing opened, nothing written)
```

Rooted daemon through KazeSU (`pid 16733`, `uid=0`, `context=u:r:ksu:s0`):

```
probe: read-only inventory (no device nodes opened, nothing written)
probe: uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[…same 17 entries…] vulkan_icd=[] vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]
probe: libvulkan=yes vendor_libvulkan=no libGLESv2=yes ios_data_dir=yes ios_data_image=no
reply| probe: probe complete (read-only; nothing opened, nothing written)
```

The A3 rooted screenshot also exposed the launcher bug fixed in A4: after `probe`, the
status line became `pid 0, uid=0 context=u:r:ksu:s0, root, stub` because the probe reply
has no `pid`. A4 keeps the `pid` from the last `hello`/`status` reply.

---

## What `probe` Does NOT Do

| Category | Specifics |
|----------|-----------|
| Writes | No file creation, no `/data` writes, no partition/NVRAM writes, no `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`. |
| Device nodes | Only `/dev/input/<event>` opened `O_RDONLY\|O_NONBLOCK` for `EVIOCGABS`/`EVIOCGPROP` capability queries (no `read()`, no `EVIOCGRAB`, no writes). No KMS/DRM modeset, no GBM/EGL surface creation, no GPU context, no evdev event reads. |
| Processes | No `spawn`, no `fork`, no `exec`, no `su`, no `adb`. |
| Network | No sockets, no `nl80211`, no binder. |
| Tracker / phone state | No tracker API calls, no git, no repo changes, no flashing, no unlock. |
| Kernel / XNU | No kernel load, no XNU bring-up, no `xnuhost`, no `xnuloader`, no onebridges. |

---

## Protocol Version

A3 added `probe` in protocol 3. A4 bumped to protocol 4. A5 bumped to **protocol 5**
(`PROTOCOL = 5` in `daemon/src/lib.rs`, daemon `0.3.0`): NUL-trimmed `selinux_context`
and the new `input_caps`/`backlight_brightness`/`battery_*`/`thermal_zones`/
`vintf_manifests` fields plus two extra event lines (9 total). `hello`/`status` replies
include `"protocol": 5`.

---

## Testing

All protocol logic lives in `daemon/src/lib.rs`. Tests run on the host; `probe` itself only
does fixed-path `stat`/`read_to_string`/`read_dir`/`/proc/bus/input/devices` parsing, with
no writes or spawns:

```powershell
Set-Location E:\ViOS\daemon
& "$env:USERPROFILE\.cargo\bin\cargo.exe" +stable-x86_64-pc-windows-gnu test
```

Tests included (A5):

- `probe_reports_read_only_inventory` — verifies exact top-level and `present` key sets,
  types, `read_only: true`, sorted string arrays, `input_devices` and `input_caps` object
  schemas, new scalar types, all nine exact event lines/order, and the exact reply message.
- `clean_proc_text_trims_whitespace_and_nul` — `"u:r:ksu:s0\0"` → `"u:r:ksu:s0"`, and the
  collected report's JSON never contains a serialized NUL.
- `input_caps_summary_and_json_shape` — synthetic caps formatting and JSON keys/values.
- `evdev_ioctl_numbers_and_struct_layout_are_stable` (Linux/Android builds) — pins
  `sizeof(input_absinfo)=24`, `EVIOCGABS` request numbers `0x8018_456f/70/71/75/76`
  (slot/touch major/touch minor/x/y) and `EVIOCGPROP(8)` = `0x8008_4509`.
- `probe_does_not_change_state` — starts daemon (`state=running`), runs `probe`, asserts state remains `running`.
- `probe_command_is_case_and_space_insensitive` — sends `"  PrObE  "`, expects normalized `probe` and 9 events.
- `parse_input_devices_*` — `/proc/bus/input/devices` parsing (event handler, nameless
  records, raw names between outer quotes).

**Result (host, 2026-12-23):** on the Linux CI runner 19 tests pass (16 lib + 3 main),
0 failed (Windows host: 18, because the evdev test module is only compiled for
Linux/Android); `viosd --self-test` PASS (16 checks);
`cargo check --target x86_64-unknown-linux-gnu` and
`cargo check --target aarch64-linux-android` compile the evdev module cleanly. The
first A5 CI build reported `input_caps=[]` on the phone because the module was gated on
`target_os = "linux"` while Rust reports `target_os = "android"` for the phone triple;
the gate is now `any(target_os = "linux", target_os = "android")`, and a unit test pins
the ioctl request numbers/`AbsInfo` layout. **On-device A4 probe verified** on the V2440
(see below); A5 on-device verification is recorded in `docs/app-milestone-a5.md`.

---

## On-device A4 probe output (protocol 4, captured 2026-12-23)

Rooted daemon in the A4 APK (`0.3.0-a4`, versionCode 4, CI run `51396246785`,
`pid 25547`, `uid=0`, `context=u:r:ksu:s0`), log view:

```
probe: read-only inventory (no device nodes opened, nothing written)
probe: uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[mtk_2d_fr_region,mtk_2d_fr_region-aligned,mtk_mm,mtk_mm-uncached,mtk_prot_page-uncached,mtk_prot_region,mtk_prot_region-aligned,mtk_svp_page-uncached,mtk_svp_region,mtk_svp_region-aligned,mtk_tui_region,mtk_tui_region-aligned,mtk_wfd_page-uncached,mtk_wfd_region,mtk_wfd_region-aligned,system,system-uncached] vulkan_icd=[] vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]
probe: libvulkan=yes vendor_libvulkan=no libGLESv2=yes ios_data_dir=yes ios_data_image=no
probe: input_nodes=[event0,event1,event2,event3,event4,event5,event6,event7] input_devices=[mtk-kpd=event0;mtk-pmic-keys=event1;mt6835-mt6377 Headset Jack=event2;vivo_ts_fp=event3;vivo_ts=event4;algo-prox=event5;goodixfp=event6;vivo_fp=event7]
probe: binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515
reply| probe: probe complete (read-only; nothing opened, nothing written)
```

The direct `libviosd.so --stdio` JSON capture (artifact
`artifacts/a4-direct-protocol4-output.txt`) matches the schema above, including 13
`present` booleans, 8 `input_devices` objects in file order, `backlight_max: "3515"`,
`unprivileged_userfaultfd: "0"`, `kernel_release`, and `read_only: true`.

**Known residue (A2):** the exact JSON has
`"selinux_context":"u:r:ksu:s0\u0000"` — `/proc/self/attr/current` includes a trailing
NUL and 0.2.0 only trims whitespace. The UI hides it, but JSON consumers see the NUL.
The next daemon revision should trim NUL bytes (and add a test asserting no NUL is
serialized).

---

## Future Notes

- This probe is intentionally read-only. A later milestone may extend it (e.g., GPU vendor
  string via `EGL`, codec list via `MediaCodecList`, read-only evdev capabilities via
  `EVIOCGBIT`) but only with the same safety guarantees.
- If any path in the fixed list becomes a write or a `/dev` open, it is a protocol
  violation and must be reverted.
