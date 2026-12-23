# App Milestone A5 — Protocol 5: NUL Fix + Read-Only Bridge-Readiness Probe

**Status:** source + local host checks complete (2026-12-23). CI build and on-device
verification on the V2440 are pending (section at the end).

A4 was verified on the phone first; see [`docs/app-milestone-a4.md`](app-milestone-a4.md).
A5 fixes the one residue A4's direct JSON capture exposed (`selinux_context` ending in
`\u0000`) and folds the read-only results of the M3 bridge survey
([`docs/m3-bridge-survey-v2440.md`](m3-bridge-survey-v2440.md)) into the probe so the app
itself can show them.

## What A5 adds

### Daemon (`viosd` `0.3.0`, protocol 5)

- **SELinux NUL fix.** `/proc/self/attr/current` on Android carries a trailing NUL
  (`u:r:ksu:s0\0`); `str::trim()` kept it, so 0.2.0 serialized
  `"selinux_context":"u:r:ksu:s0\u0000"`. `clean_proc_text()` now trims whitespace **and**
  NUL bytes, used for `selinux_context` and every small procfs/sysfs text read.
- **`input_caps` (read-only evdev capability query).** For each input device with an
  `eventN` node in `/proc/bus/input/devices`, the daemon opens
  `/dev/input/eventN` with `O_RDONLY | O_NONBLOCK | O_CLOEXEC` and calls only
  `EVIOCGABS(ABS_MT_POSITION_X/Y, ABS_MT_SLOT, ABS_MT_TOUCH_MAJOR/MINOR)` and
  `EVIOCGPROP`. It never `read()`s the fd, never calls `EVIOCGRAB`, never writes. Devices
  that do not expose `ABS_MT_POSITION_X/Y` are skipped; unprivileged runs get `EACCES`
  and report `input_caps: []`. Expected on V2440 (from M3 `getevent -lp`): `event3`
  `vivo_ts_fp`, `event4` `vivo_ts` (`direct=true`, `slots=10`, `x=0..10799`,
  `y=0..23999`, `touch_major_max=31`, `touch_minor_max=31`) and `event7` `vivo_fp` if it
  exposes the same axes.
- **Bridge-readiness sysfs facts** (read-only): `backlight_brightness` (current
  `/sys/class/leds/lcd-backlight/brightness`, next to `backlight_max` 3515),
  `battery_capacity` + `battery_status` (`/sys/class/power_supply/battery/{capacity,status}`),
  `thermal_zones` (count of `thermal_zone*` entries in `/sys/class/thermal`, 37 on V2440),
  `vintf_manifests` (`/vendor/etc/vintf/manifest.xml` + `*.xml` fragments in
  `/vendor/etc/vintf/manifest`, 36 on V2440 matching `bridgectl treble`).
- **Probe events now 9 lines** (were 7): line 0 wording is now accurate about the
  read-only evdev open (`no writes; evdev opened read-only for capability ioctls, no
  events read`); new line 8 `input_caps=[…]`; new line 9
  `backlight=<cur>/<max> battery=<cap>% <status> thermal_zones=<n> vintf_manifests=<n>`.
  Reply message: `probe complete (read-only; no writes, no event reads)`.
- `main.rs` self-test adds a "selinux context carries no NUL" check (16 checks total).

### Launcher (`com.vios.launcher`, `0.4.0-a5`, versionCode 5)

- Version/subtitle/labels bumped to `0.4.0-a5` / milestone A5; the 4 button rows and log
  view are unchanged (the log view automatically shows the two new probe lines).

### Workflow

- Comment updated to A5; artifact renamed `vios-launcher-a5-debug-apk` (same build,
  tests, NDK aarch64 build, keystore signing and APK verification steps).

## Local host checks (2026-12-23)

- `cargo test` in `E:\ViOS\daemon`: Windows host **18 tests pass** (15 lib + 3 main),
  0 failed; the Linux CI runner runs one extra Linux/Android-only test
  (`evdev_ioctl_numbers_and_struct_layout_are_stable`), 19 total. New tests:
  `clean_proc_text_trims_whitespace_and_nul`, `input_caps_summary_and_json_shape`;
  schema/event-line tests updated to 9 lines and new keys.
- `cargo run -- --self-test`: **PASS** (16 checks).
- `cargo check --target x86_64-unknown-linux-gnu` and
  `cargo check --target aarch64-linux-android`: compile the Android evdev module cleanly
  (no warnings, exit 0).
- Android: `:launcher:assembleDebug --offline` → `BUILD SUCCESSFUL`.

### First CI build issue found on the phone (fixed)

CI run `51399630829` built and installed `0.4.0-a5` in place (APK sha256
`92e1b0a18f57b87288b52845bb249158f7edaf3d42f46f6615328f676eba55d3`, `libviosd.so`
498,248 bytes). Rooted start (pid 31012, `uid=0 context=u:r:ksu:s0`), the SELinux NUL fix and
the new probe lines worked (`backlight=1445/3515 battery=63% Charging thermal_zones=37
vintf_manifests=36`), but `input_caps=[]` even as root. Cause: the evdev module was gated
`#[cfg(target_os = "linux")]`, while Rust reports `target_os = "android"` for the phone
triple, so the empty fallback was compiled in. Fixed by gating on
`any(target_os = "linux", target_os = "android")`; the ioctl numbers and
`sizeof(input_absinfo)=24` are pinned by a Linux/Android-only unit test, and
`cargo check --target aarch64-linux-android` verifies the module compiles for the phone.

## CI / On-device verification (pending)

1. Push to `master`, let `.github/workflows/build-app-v2440.yml` build the signed
   `vios-launcher-a5-debug-apk`, and record the run id, APK sha256 and `libviosd.so` size.
2. Install in place (`adb install -r`), confirm `versionName=0.4.0-a5`, `versionCode=5`.
3. Start (rooted via KazeSU) → expect `viosd 0.3.0 starting (protocol 5, pid …, uid 0,
   stub)`, `identity| rooted uid=0 context=u:r:ksu:s0` (no visible change), status line.
4. Press `Probe (read-only)` → expect 9 `probe:` lines:
   `probe: uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-…`,
   `probe: input_caps=[…]` with the 3 multitouch devices,
   `probe: backlight=<cur>/3515 battery=<cap>% Charging thermal_zones=37 vintf_manifests=36`;
   status line keeps the real pid.
5. Direct `libviosd.so --stdio` JSON capture: confirm `protocol: 5`, version `0.3.0`,
   `selinux_context` has **no** `\u0000`, `input_caps` entries with numeric ranges,
   `battery_capacity`/`battery_status`, `thermal_zones: 37`, `vintf_manifests: 36`.
6. Stop → `daemon exited (code 0)`, no orphan, no `FATAL EXCEPTION`.

## Limits

- Still a stub: no XNU, no image set, no device access beyond read-only evdev capability
  queries and procfs/sysfs reads. `probe` never reads evdev events, never grabs a device,
  never writes any file or attribute and never touches DRM/KMS.
- The battery/thermal/backlight numbers are the sysfs readings at probe time, not the
  OneiOS bridge outputs (the M3 survey shows the OneiOS tools' own results; a later
  revision can call the bridge binaries if they are staged).
- `input_caps` is empty in an unprivileged run (`/dev/input/event*` is `root:input`
  0660); that is expected, not an error.
