# ViOS

Running **iOS on a vivo V50 Lite 5G (V2440 / MediaTek MT6835 Dimensity 6300 / Mali-G57
MC2)** without unlocking the bootloader, without flashing anything, and with Android left
intact so a restart always comes back.

The approach is OneiOS-style **hosted XNU** (`xnuhost`): Apple's XNU is built as an
AArch64 binary and run as an ordinary Linux userspace process underneath Android, instead
of being flashed as a boot image or run in a software CPU emulator.

> **Status: no iOS boot yet.** Nothing in this repository has booted iOS, XNU, SpringBoard
> or Metal. What *is* proven is listed below, with links to the logs.

## Status

| Area | State | Proof |
|---|---|---|
| Android host GLES render + readback on the phone | **works** (test binary only) | [`docs/gles-test-v2440.md`](docs/gles-test-v2440.md) — `OpenGL ES 3.2 v1.r38p1`, `ARM`, `Mali-G57 MC2`, center pixel `[131,58,66,255]` vs background `[26,26,26,255]` |
| Read-only DRM probe (`diag-readonly`) | **built in CI; blocked on the phone** | [`docs/diag-readonly-v2440.md`](docs/diag-readonly-v2440.md) — `open /dev/dri/card0 O_RDONLY` → `errno=13 EACCES`, no root shell at the time |
| Android launcher + daemon stub (A1) | **works on the phone (stub only, unprivileged)** | [`docs/app-milestone-a1.md`](docs/app-milestone-a1.md) — Kotlin `com.vios.launcher` 0.1.0-a1 (arm64-v8a) installed on V2440; Start spawns `libviosd.so` → `daemon: running / stub` (pid, uid, hello/start replies), Ping answered, Stop → `daemon exited (code 0)`, no crash; 10 host tests + `--self-test` pass; loads no XNU, no image, no root |
| Launcher A2/A3 | **works on the phone (stub only; unprivileged and rooted)** | [`docs/app-milestone-a3.md`](docs/app-milestone-a3.md) — `0.2.0-a3` (CI run `51151713938`) installed on V2440; unprivileged fallback verified (`uid=10715`, `u:r:untrusted_app:s0:…`), rooted launch after KazeSU grant verified (`uid=0`, `u:r:ksu:s0`, pid 16733); read-only probe (5 lines), Copy log toast and clean Stop (`daemon exited (code 0)`, no orphan) captured |
| Launcher A4 | **works on the phone (stub only; rooted)** | [`docs/app-milestone-a4.md`](docs/app-milestone-a4.md) — `0.3.0-a4` (CI run `51396246785`, versionCode 4, sha256 `807587f9…445fd4`) installed in place; fixes A3 probe reply blanking pid to `0`; adds Status button; daemon 0.2.0 / protocol 4 extends read-only probe with `input_nodes`, parsed `input_devices` (8 devices), binder/ashmem/config presence, `backlight_max=3515` (7 probe lines); rooted start/Status/Probe/Stop verified, no orphan, no `FATAL EXCEPTION`. Residue (fixed in A5): `selinux_context` JSON had trailing `\u0000` |
| Launcher A5 | **works on the phone (stub only; rooted)** | [`docs/app-milestone-a5.md`](docs/app-milestone-a5.md) — `0.4.0-a5` (CI run `51400875652`, versionCode 5, sha256 `521c23eb…c5d92`) installed in place; daemon `0.3.0` / protocol 5: NUL-trimmed `selinux_context`, read-only `input_caps` (4 devices), `backlight_brightness`, `battery_capacity`/`battery_status`, `thermal_zones=37`, `vintf_manifests=36` (9 probe lines); rooted start/Probe/Stop verified, no orphan, no `FATAL EXCEPTION`; kernel `INPUT_PROP_DIRECT` discrepancy noted |
| Launcher A6 | **works on the phone (stub only; rooted)** | [`docs/app-milestone-a6.md`](docs/app-milestone-a6.md) — `0.4.0-a6` (CI run `51416152515`, versionCode 6, sha256 `d1977e4f…`, `lastUpdateTime=2026-12-23 21:18:52`) installed in place; auto-probe fired on start (`probed 21:19:27.772`), inventory panel populated (battery 72% Charging, bl 1124/3515, tz 37, vintf 36, `touch: event4 vivo_ts 10799x23999 slots=10`, `gpu: mali0 yes, card0 yes`, `ipc: dma_heap_system yes`); no daemon changes |
| Launcher A7 | **verified on the phone** | [`docs/app-milestone-a7.md`](docs/app-milestone-a7.md) — `0.5.0-a7` (versionCode 7, CI run `51422070515`, SHA256 `1c6b0720…29073a`) + daemon `0.4.0` / protocol 6: read-only multitouch stream (`touch.on`/`touch.off`/`touch`; background reader thread, Multitouch-protocol-B tracker, unsolicited `{"event":"touch"}` frames, no grab, clean stop/join); launcher Touch on/off buttons + live readout (frames never appended to log ring); **on-device (2026-12-23): physical taps streamed live `last seq=… s0=x,y`, Touch off `stopping event4 (70 frames, 478 events)`, Stop `code 0` no orphan** — [`artifacts/a7-evidence.md`](artifacts/a7-evidence.md) |
| Read-only hardware/bridge inventory (M0) | **captured as root (read-only)** | [`docs/hw-inventory-v2440.md`](docs/hw-inventory-v2440.md) — kernel/config flags, `/dev` nodes, DRM connector (`connected`, `enabled`, `dpms On`, modes `1080x2392`), 8 evdev input devices (`event4 vivo_ts`), backlight `lcd-backlight` max 3515, battery/thermal, VINTF HAL list |
| M3 bridge survey (read-only/passive) | **done with OneiOS 0.1.114 tools** | [`docs/m3-bridge-survey-v2440.md`](docs/m3-bridge-survey-v2440.md) — `bridgectl host/treble/cpu/gunyah`, `batteryctl` (works: AIDL health + sysfs), `thermalctl` (sysfs fallback, 12 zones), `brightctl inspect` (LEDs-path miss; no write test), `wifictl status/p2p` (AIDL supplicant works; HIDL `IWifi` lookup fails), haptics inspect only (AIDL v2 caps `0x0`), `gpuctl nodes` (no kgsl/udmabuf; dma_heap/system opens), `getevent -lp` `event4` (10 slots, X 0..10799, Y 0..23999, DIRECT); no hardware PAC, no Gunyah/KVM/QRTR; no HAL actuation, no KMS/evdev writes |
| XNU build / `xnuhost` bring-up | not started | — |
| Display takeover, touch, GPU, Wi-Fi, audio, storage | not started | — |
| iOS, Metal, CoreAnimation, SpringBoard | not proven | — |

Tracker: <https://hackios.appaiproxy.com/device/vivo-v50-lite-5g>

## The phone

- vivo V50 Lite 5G, model **V2440**
- MediaTek **MT6835** (Dimensity 6300): 2× Cortex-A76 + 6× Cortex-A55
- **Mali-G57 MC2** (Valhall), vendor GLES driver, `/dev/mali0`, `/dev/dri/card0`
- 8–12 GB RAM, Android 16
- Bootloader **locked**; temporary root only (DFRoot + KazeSU). Persistent `/data` state is
  limited to `/data/iOS_data` and the KazeSU allowlist entry for `com.vios.launcher`
  (granted through the manager UI); no partition/boot changes

## How it is meant to work

1. **Host** — a Kotlin Android app starts a privileged Rust daemon (temporary root), which
   prepares the iOS environment from `/data/iOS_data`.
2. **XNU** — the kernel runs as a userspace process (`vm-backend=xnuhost`), sharing the
   Android kernel rather than replacing it.
3. **Drivers** — display through DRM/KMS, GPU through GLES (Panfrost is a later option),
   touch through `evdev`.
4. **Return** — stopping the daemon (or a reboot) leaves Android exactly as it was. iOS
   data persists in `/data/iOS_data`; no partition is created or formatted.

No `fastboot`, no recovery, no `adb remount`, no repartitioning, no replaced vendor blobs.

## Getting the iOS image yourself

The app carries no Apple files and downloads none: the runtime and the iOS image set are built
from Apple's own IPSW with OneiOS's `oneios-tool`, then staged to the phone. The step-by-step
is in [`docs/getting-the-image.md`](docs/getting-the-image.md).

## Repository layout

```
app/                     Android launcher (Kotlin, com.vios.launcher, milestone A7)
daemon/                  viosd 0.4.0, the Rust daemon (A7: protocol 6 read-only stdio JSON inventory probe + read-only multitouch stream, KazeSU uid/context)
runtime/gles-test/       Rust EGL/GLES 3.1 render + readback test (host graphics sanity)
runtime/display-test/    Rust DRM test (display-test, diag) and the read-only C probe
                         src/diag-readonly.c — documented read-only DRM queries only
docs/                    evidence from real phone runs, plus tracker notes
tools/handoff.mjs        session handoff helper
HANDOFF.md, HANDOFF2.md  full project state and history
AGENTS.md, CLAUDE.md     rules for agents working in this repo
.github/workflows/       cross-compiles everything for aarch64-linux-android
```

## Build

Everything is cross-compiled by GitHub Actions for `aarch64-linux-android`; no local NDK
is required if you use CI.

- Workflow: [`.github/workflows/build-display-test.yml`](.github/workflows/build-display-test.yml)
- Artifacts: `display-test-aarch64-android`, `gles-test-aarch64-android`,
  `diag-readonly-aarch64-android` (30-day retention)
- Launcher workflow: [`.github/workflows/build-app-v2440.yml`](.github/workflows/build-app-v2440.yml)
  — artifact `vios-launcher-a7-debug-apk`, signed with a project debug key (`CN=ViOS debug`)
  so `adb install -r` updates install in place across CI runs; contains `libviosd.so`

Locally, with Rust and the Android NDK:

```sh
export CC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$CC

cd runtime/gles-test && cargo build --release --target aarch64-linux-android
cd ../display-test && cargo build --release --target aarch64-linux-android --bin display-test
cd ../display-test && $CC -std=c11 -O2 -Wall -Wextra -o diag-readonly src/diag-readonly.c
```

## Test on the phone

Temporary test binaries go to `/data/local/tmp` only:

```sh
adb push runtime/gles-test/target/aarch64-linux-android/release/gles-test /data/local/tmp/
adb shell /data/local/tmp/gles-test
```

The read-only DRM probe needs a root shell because `/dev/dri/card0` is `system:system`:

```sh
adb shell su -c /data/local/tmp/diag-readonly
```

**Do not run `display-test` or `diag` on a device you care about.** `display-test` attempts
a modeset and `diag` issues unsafe ioctls; both predate `diag-readonly` and are kept only
for reference.

## Safety rules

The project's hard rules are in [`AGENTS.md`](AGENTS.md). In short:

- The bootloader stays locked. No unlock, no `fastboot flash`/`boot`, no recovery, no
  repartitioning, no `adb remount`.
- **If anything has a chance of bricking the phone or losing data — files deleted,
  overwritten or lost on storage — stop immediately and ask first.** Transient in-memory /
  active-process state is not counted as data loss.
- Nothing is flashed. Anything that survives a reboot is treated as a data-loss/brick risk
  and is not done.
- Working components are never replaced in place; new behaviour is tested as a separate
  binary in `/data/local/tmp` first.
- Only what a log, capture or pushed document shows is claimed.

## Prior art and credits

- [OneiOS](https://github.com/akshaynexus/OneiOS) — hosted XNU, `xnuhost`, iOS runtime
  bridges (MIT)
- [UniXNU](https://github.com/LittleStar-OuO/UniXNU-tb365fc) — the lineage this port starts
  from on the tracker
- The Android, Mesa/Panfrost and XNU projects whose documentation the drivers follow

Not related to, and deliberately not built on, Open Mapple: that route needs an unlocked
bootloader.

## Tracker

The per-area status lives on iOSOnAnd:
<https://hackios.appaiproxy.com/device/vivo-v50-lite-5g>

## License

**GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [`LICENSE`](LICENSE).

Copyright (C) 2026 HelloGuyWhoSeesThis.

You may fork, modify and redistribute this project, including commercially, but a
distributed derivative must stay under the GPL and ship its source. It cannot be taken
closed-source.

Third-party work keeps its own license and is not relicensed by the above:

- crates.io dependencies (`libc`, `nix`, `thiserror`, `libloading`, `bitflags`) — MIT or
  Apache-2.0, both compatible with the GPL
- [OneiOS](https://github.com/akshaynexus/OneiOS) — MIT; its notices stay with any code
  taken from it
- XNU / Apple source — APSL-2.0; only relevant once kernel code is actually distributed
- MediaTek, ARM and vivo blobs and firmware — their own terms; none are included here
