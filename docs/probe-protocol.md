# A3 Probe Protocol — Read-Only Inventory

**Status:** Local host tests only. On-device output is **unverified** until tested on V2440.

---

## Purpose

The `probe` command gives the launcher a one-shot, read-only inventory of the host environment so it can decide what iOS features are viable **before** committing to a boot. It is Milestone A3's only new daemon command and it runs on top of the A1 stub (no kernel loaded, no XNU, no image set).

---

## Safety Properties

- **No writes** of any kind. No file creation, no modification, no write to `/data`, no `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`.
- **No device node opens**. Only `stat(2)` (via `std::fs::metadata`) on a fixed list of paths, plus reading small text files under `/proc/sys` and listing directory entry names under fixed prefixes. No `open(O_RDWR)`, no `ioctl`, no `mmap`, no KMS/DRM modeset.
- **No process spawns**, no network, no binder/IPC, no `su`, no capability elevation.
- **All errors are treated as "unavailable"** — `null` / `false` / empty list. The daemon never panics on missing or unreadable paths.
- **State machine unchanged**. `probe` works in `idle` and `running` and does not transition state.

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

The JSON below is an **illustrative placeholder** for the shape only; its values are not
captured from any phone and must not be read as V2440 facts.

```json
{
  "id": 9,
  "cmd": "probe",
  "ok": true,
  "state": "idle",
  "message": "probe complete (read-only; nothing opened, nothing written)",
  "data": {
    "read_only": true,
    "uid": 0,
    "root": true,
    "selinux_context": "u:r:magisk:s0",
    "kernel_release": "5.15.147-g4e2c1b2",
    "unprivileged_userfaultfd": "1",
    "present": {
      "mali0": true,
      "dri_card0": false,
      "dri_renderD128": true,
      "dma_heap_system": true,
      "udmabuf": false,
      "libvulkan": true,
      "vendor_libvulkan": true,
      "libGLESv2": true
    },
    "dma_heap": ["system", "cma", "system-uncached"],
    "vulkan_icd": [
      "/vendor/etc/vulkan/icd.d/Adreno.json",
      "/vendor/etc/vulkan/icd.d/Mali.json"
    ],
    "vulkan_hal": [
      "/vendor/lib64/hw/vulkan.mt6835.so"
    ],
    "ios_data_dir": false,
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
| `present` | `object` | Exactly 8 boolean keys (see table below). |
| `dma_heap` | `array[string]` | Sorted entry names from `/dev/dma_heap`. `[]` if the dir or any entry is unreadable. |
| `vulkan_icd` | `array[string]` | Sorted **full paths** of regular `*.json` files in `/system/etc/vulkan/icd.d`, `/vendor/etc/vulkan/icd.d`, `/product/etc/vulkan/icd.d`. `[]` if none. |
| `vulkan_hal` | `array[string]` | Sorted **full paths** of regular files in `/system/lib64/hw`, `/vendor/lib64/hw` whose filename matches `vulkan.*.so`. `[]` if none. |
| `ios_data_dir` | `bool` | `stat(/data/iOS_data)` is a directory. |
| `ios_data_image` | `bool` | `stat(/data/iOS_data/ios.img)` is a file. |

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

---

## Event Lines (Emitted Before the Reply)

The daemon emits five `Event::info` lines (`event: "log", level: "info"`) in this exact order. The launcher displays them in its log view.

```
probe: read-only inventory (no device nodes opened, nothing written)
probe: uid=0 selinux=u:r:magisk:s0 kernel=5.15.147-g4e2c1b2
probe: mali0=yes card0=no renderD128=yes dma_heap_system=yes udmabuf=no
probe: dma_heap=[system,cma,system-uncached] vulkan_icd=[/vendor/etc/vulkan/icd.d/Adreno.json,/vendor/etc/vulkan/icd.d/Mali.json] vulkan_hal=[/vendor/lib64/hw/vulkan.mt6835.so]
probe: libvulkan=yes vendor_libvulkan=yes libGLESv2=yes ios_data_dir=no ios_data_image=no
```

- Missing/unreadable values render as `?` (uid/selinux/kernel) or `no`/`[]` (booleans/arrays).

---

## What `probe` Does NOT Do

| Category | Specifics |
|----------|-----------|
| Writes | No file creation, no `/data` writes, no partition/NVRAM writes, no `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`. |
| Device nodes | No `open()` on `/dev/*`, no `ioctl`, no KMS/DRM modeset, no GBM/EGL surface creation, no GPU context. |
| Processes | No `spawn`, no `fork`, no `exec`, no `su`, no `adb`. |
| Network | No sockets, no `nl80211`, no binder. |
| Tracker / phone state | No tracker API calls, no git, no repo changes, no flashing, no unlock. |
| Kernel / XNU | No kernel load, no XNU bring-up, no `xnuhost`, no `xnuloader`, no onebridges. |

---

## Protocol Version

This command was added in **protocol 3** (`PROTOCOL = 3` in `daemon/src/lib.rs`). The `hello` and `status` replies include `"protocol": 3`.

---

## Testing

All protocol logic lives in `daemon/src/lib.rs`. Tests run on the host; `probe` itself only
does fixed-path `stat`/`read_to_string`/`read_dir`, with no writes or spawns:

```bash
cd E:\ViOS\daemon
/c/Users/hamza/.cargo/bin/cargo.exe +stable-x86_64-pc-windows-gnu test
```

Tests included:

- `probe_reports_read_only_inventory` — verifies exact top-level and `present` key sets,
  types, `read_only: true`, sorted string arrays, all five exact event lines/order, and
  the exact reply message.
- `probe_does_not_change_state` — starts daemon (`state=running`), runs `probe`, asserts state remains `running`.
- `probe_command_is_case_and_space_insensitive` — sends `"  PrObE  "`, expects normalized `probe` and 5 events.

**Result:** 13 tests pass (10 lib + 3 main) on Windows host. **On-device behavior is unverified** until the daemon is pushed to V2440 and exercised through the launcher.

---

## Future Notes

- This probe is intentionally minimal. A later milestone may extend it (e.g., GPU vendor string via `EGL`, codec list via `MediaCodecList`) but only with the same safety guarantees.
- If any path in the fixed list becomes a write or an open, it is a protocol violation and must be reverted.