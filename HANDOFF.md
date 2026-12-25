# HANDOFF.md â€” viOS Project State
*Last updated: 12/25/2026, 2:22 PM local time*

---

## 0. Safety Rule (highest priority â€” user rule, 2026-12-12; clarified 2026-12-18)
**If anything has a chance of bricking the phone or losing data (files deleted, overwritten or lost on storage), stop immediately.**
- "Chance" is enough to stop, not just "likely." Stop immediately, ask the user, and wait for an explicit yes when any risk exists.
- **What "data loss" means (user clarification, 2026-12-18):** files deleted/overwritten/lost on storage. Transient in-memory / active-process state (running processes, RAM) is excluded â€” do not count it as data loss. The concern is bricking the phone or losing persistent files/data.
- **Persistence test (user's wording): if an action leaves nothing behind after a reboot, it is allowed â€” but still ask first.** Anything that survives a reboot (partition/NVRAM writes, flashed images, installed system apps, lasting `/data` changes) is treated as a brick/data-loss risk and needs an explicit yes.
- Assume non-zero risk unless a read-only, unprivileged, reversible test proves otherwise.
- Never modeset/write DRM/KMS state, never write MTK partitions or `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`, never reflash, never unlock, never `adb remount`, never repartition, never format/wipe `/data`.
- Never overwrite or delete a working component (`diag`, vendor blobs, boot assets) in place; test a copy in memory / `/data/local/tmp` only.
- `/data` is user data: no destructive writes, no unbounded allocations that could trigger LMKD/panic or fill storage.
- Prefer plans that survive a full phone restart with Android fully intact.
- Full wording: `AGENTS.md` at repo root.

---

## 1. Project Goal & Device Specifications
- **Goal:** Port Apple's iOS to run on an Android phone as a phone-native, launchable environment.
- **Target Device:** vivo V50 Lite 5G (`V2440`, codename `V2440`)
- **SoC:** MediaTek Dimensity 6300 (`MT6835T`) â€” 2Ã— Cortex-A76 @ 2.4 GHz + 6Ã— Cortex-A55 @ 2.0 GHz
- **GPU:** Mali-G57 MC2 (Valhall v9)
- **RAM / Storage:** 8-12 GB / UFS 2.2
- **Display:** 6.77" 1080Ã—2392 120Hz OLED (panel: `pd2435,tm,nt37703a,vdo`)
- **Android OS:** Android 16 (API 36), kernel 5.15.197, SELinux Enforcing, AVB green
- **Root Setup:** DFRoot + KazeSU (KernelSU-based) â€” verified working (`uid=0 context=u:r:ksu:s0`); temporary, not persistent across reboot

---

## 2. Hard Requirements & Constraints
- **LOCKED BOOTLOADER IS NON-NEGOTIABLE:**
  - Bootloader MUST remain locked (`ro.boot.flash.locked=1`).
  - No custom recovery, no repartitioning, no flashing stock/custom partitions.
  - No native boot/fastboot approaches that require bootloader unlocking.
- **PHONE-NATIVE LAUNCHING:**
  - Must be launchable via a dedicated Android App (Kotlin UI + Rust privileged daemon under KazeSU).
  - One-tap Start / Stop / Return to Android.
  - Persistent iOS data preserved across sessions.
- **PERMISSIONS & APPROVALS:**
  - Ask before external downloads, file deletions, reboots, flashing, or out-of-scope operations.
  - Always show file + caption before uploading any image/video to the tracker.
  - Keep all project files inside `E:\ViOS` (repo: `https://github.com/HelloGuyWhoSeesThis/viOS`).
  - Only claim what a log, capture or pushed document shows; unproven stays unknown.

---

## 3. Current Architecture: Hosted XNU + host GLES

The device has **no** `panfrost.ko` (stock `mali_kbase_mt6835` only). What is verified on the
phone so far is the **Android host** vendor Mali GLES 3.2 render/readback and the app/daemon
lifecycle stub. A GPU bridge to iOS/Metal is still open (vendor GLES bridge vs. Panfrost kmod
bring-up; not decided).

```
â”Œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”
â”‚                    Android App (Kotlin)                     â”‚
â”‚   â€¢ One-tap Start/Stop  â€¢ Progress/Logs  â€¢ IPC (stdio JSON) â”‚
â”‚   â€¢ Device facts (model, API, abi, page size, /data/iOS_data)â”‚
â””â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”¬â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”˜
                           â”‚ newline-delimited JSON over stdin/stdout
â”Œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â–¼â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”
â”‚              Privileged Root Daemon (Rust, viosd)           â”‚
â”‚   â€¢ Manages xnuhost lifecycle  â€¢ /data/iOS_data/ios.img      â”‚
â”‚   â€¢ Managed under KazeSU (KernelSU) â€” target for A2         â”‚
â””â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”¬â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”˜
                           â”‚
â”Œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â–¼â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”
â”‚                   xnuhost (Rust, adapted)                   â”‚
â”‚   â€¢ XNU kernel as Linux userspace process                   â”‚
â”‚   â€¢ xh-core: syscall trapping, AArch64 page tables          â”‚
â”‚   â€¢ xnuloader: loads prelinked iOS Mach-O image             â”‚
â”‚   â€¢ onebridges MediaTek backends:                           â”‚
â”‚      - Display/GPU: DRM/KMS + host GLES bridge (open)       â”‚
â”‚      - Video: MediaCodec HEVC/H264 (VideoToolbox bridge)    â”‚
â”‚      - Audio: AAudio                                        â”‚
â”‚      - Input: evdev touch â†’ IOHID                           â”‚
â””â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”˜
```

---

## 4. Verified Hardware & Compatibility Findings

### Verified Facts
- **Android vendor GLES:** `gles-test` on V2440 verified **OpenGL ES renderer `ARM Mali-G57 MC2`**, runtime **OpenGL ES 3.2 v1.r38p1**, GLES 3.1 shader compilation/linking, triangle rendering, and `glReadPixels` readback. Center RGBA `[131, 58, 66, 255]` vs background `[26, 26, 26, 255]`. This is **not** Panfrost, iOS, Metal, or CoreAnimation proof. See `docs/gles-test-v2440.md`.
- **Device Root:** DFRoot + KazeSU grants functional `su` (`uid=0(root)` `context=u:r:ksu:s0`). `com.vios.launcher` was granted root through the KazeSU manager App Profile on 2026-12-23; `/data/adb/ksu/.allowlist` now contains `com.vios.launcher` with `u:r:ksu:s0` (persistent `/data` entry; file mtime 2026-12-23 19:19). KazeSU root itself remains temporary per boot.
- **A3 launcher verified on V2440 (2026-12-23):** CI APK `0.2.0-a3` (run `51151713938`, versionCode 3) installed in place. Unprivileged fallback verified (`uid=10715`, `u:r:untrusted_app:s0:c203,c258,c512,c768`), rooted launch verified after KazeSU grant (`uid=0`, `u:r:ksu:s0`, pid 16733), read-only probe (5 lines, `kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564` when rooted, `kernel=?` unprivileged), Stop exits code 0 with no orphan, Copy log toast shown, no `FATAL EXCEPTION`. A3 status-line bug found (probe reply showed `pid 0`) and fixed in A4.
- **A4 launcher verified on V2440 (2026-12-23):** CI APK `0.3.0-a4` (run `51396246785`, versionCode 4, APK sha256 `807587f9bb1bc772610df415ce5f4e540db9f0c80eca63736aa76c92f5445fd4`, `CN=ViOS debug`) installed in place (`lastUpdateTime=2026-12-23 19:40:23`). Rooted start: `viosd 0.2.0 starting (protocol 4, pid 25547, uid 0, stub)`, `identity| rooted uid=0 context=u:r:ksu:s0`, status `pid 25547, uid=0 context=u:r:ksu:s0, root, stub`. Status button: `reply| status: state=running` + identity. Probe: 7 lines with `input_nodes=[event0..event7]`, parsed `input_devices=[mtk-kpd=event0;mtk-pmic-keys=event1;mt6835-mt6377 Headset Jack=event2;vivo_ts_fp=event3;vivo_ts=event4;algo-prox=event5;goodixfp=event6;vivo_fp=event7]`, `binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515`; status kept `pid 25547` (A3 bug fixed). Stop: `shutdown (#5)` â†’ `daemon exited (code 0)`, no orphan, no `FATAL EXCEPTION`. Direct `libviosd.so --stdio` JSON capture confirms schema; exposed A2 residue `selinux_context` trailing NUL (`"u:r:ksu:s0\u0000"`), fix next. Screenshots `artifacts/a4-shot-*.png`, JSON `artifacts/a4-direct-protocol4-output.txt` (untracked).
- **M0/early M3 read-only inventory (2026-12-23):** `docs/hw-inventory-v2440.md` â€” kernel config (`ARM64_VA_BITS=39`, `USERFAULTFD=y` with `unprivileged_userfaultfd=0`, `MEMFD_CREATE=y`, binder/binderfs, ashmem, DMABUF_HEAPS, DRM, INPUT_EVDEV; no `CONFIG_UDMABUF`/`ION`/`PANFROST`/`DRM_MALI` line), nodes (`/dev/dri/card0` only, no renderD128, no udmabuf, 17 dma_heap entries, `/dev/mali0`, binder symlinks, ashmem, `/dev/input/event0..7`), DRM `card0-DSI-1` connected/enabled/dpms On with 4Ã— `1080x2392` modes, 8 input devices (`event4` = `vivo_ts`, `event3` = `vivo_ts_fp`), backlight is `/sys/class/leds/lcd-backlight` (max 3515, no `/sys/class/backlight`), battery 61% Charging/Good, 37 thermal zones, 70 `<hal>` entries in `manifest.xml` + 35 fragments (HIDL-heavy audio 7.1/thermal/graphics 4.0/wifi 1.6 + AIDL composer3/light v2/vibrator v2/sensors v1/health/power v3). M3 bridge survey was then run with OneiOS 0.1.114 tools (read-only/passive); see `docs/m3-bridge-survey-v2440.md`.
- **M3 bridge survey on V2440 (2026-12-23, read-only/passive, OneiOS runtime 0.1.114 tools, scratch dir removed):** `bridgectl host` detects the row (`backend=treble haptics=treble panel=1080x2392 ram-mib=11630 isa=armv8.1/8.2-nopac soc=MT6835 backlight=lcd-backlight:3515 wifi=wlan0 touch=goodixfp`); `bridgectl treble` → `recommended hw-backend=treble (gpu=2d)`, 36 manifests/107 HAL declarations, `host-hal ready`; `bridgectl cpu` → 8 vCPUs (6 E `0xd05` 650–2000 MHz + 2 P `0xd0b` 700–2400 MHz), **no hardware PAC** → needs arm64 iOS or PAC-lowered userland; `bridgectl gunyah` → unavailable, use `xnuhost`, no `/dev/kvm`/`/dev/gunyah`/`/dev/udmabuf`; `batteryctl` works in treble (AIDL `health` v1) and sysfs modes (`63% … temp=221 voltage=4011 mV cycles=215`); `thermalctl` AIDL lookup misses (HIDL 1.0/2.0 declared) and falls back to sysfs (`12 treble zones`, `soc 26.8 C`, `battery 22.1 C`, nominal); `brightctl inspect` → no readable named backlight nodes (it looks in empty `/sys/class/backlight`; V2440 uses `/sys/class/leds/lcd-backlight` max 3515); `sensorctl qrtr` → `AF_QIPCRTR` unsupported; `wifictl status`/`p2p` work via AIDL supplicant (wlan0 `de:8c:79:fc:10:91`, no Wonder/monitor, AWDL vendor action frames send/receive yes, Wi-Fi Direct yes, NAN no), `wifictl chip status` fails HIDL `IWifi` lookup; haptics inspect-only (AIDL v2 `capabilities 0x0`, no amplitude/compose, FF none, 0 effects played); `gpuctl nodes` → `/dev/kgsl-3d0` & `/dev/udmabuf` missing, `/dev/dma_heap/system` opens; `getevent -lp event4` → `vivo_ts`, `INPUT_PROP_DIRECT`, `ABS_MT_SLOT` 0..9, `ABS_MT_POSITION_X` 0..10799, `ABS_MT_POSITION_Y` 0..23999, TOUCH_MAJOR/MINOR 0..31; `event3` (`vivo_ts_fp`) same digitizer range. No HAL actuation (no `brightctl info`, no haptic click, no `wifictl join`), no KMS/evdev event read/grab, no GPU context. Raw outputs in `artifacts/m3/` (untracked).
- **Persistent Data Directory:** `/data/iOS_data` exists on device (mode `0777`); **no `ios.img` yet**. The launcher's read-only check reports `iOS data present` / `no ios.img`.
- **DRM Node:** `/dev/dri/card0` exists (`14000000.dispsys_config`), mapped to display system.
- **GPU Node:** `/dev/mali0` exists (Mali closed driver node, `mali_kbase_mt6835` module loaded).
- **Display Controller:** MediaTek MMSYS (`mediatek,mt6835-mmsys`), base `0x14000000`, status `okay`.
- **DSI Panel:** `pd2435,tm,nt37703a,vdo` at DSI@14017000 panel1@0, 1080Ã—2392.
- **Touch Controller:** `vivo_ts` (virtual input device, `event4`, candidate primary touchscreen) and `vivo_ts_fp` (`event3`) + `goodixfp` (`event6`), `vivo_fp` (`event7`); DT names `goodix_sidefp` / `goodix_udfp` / `focaltech_sidefp`. Nodes exist (`root:input 0660`) but were not opened; evdev capability/event read is still pending.
- **Open-source Mali Driver Status:**
  - Panfrost supports OpenGL ES 3.1 / GL 3.1 on Mali-G57 (Valhall v9).
  - PanVK (Vulkan) is **NOT conformant** on Valhall v9 (G57). Metal-over-Vulkan is NOT viable.
  - Panfrost kernel driver (`panfrost.ko`) **NOT present** in stock vendor kernel modules. Only `mali_kbase_mt6835` (closed Mali) is loaded.
- **Qualcomm Non-Portability:**
  - `OneiOS` (`akshaynexus/OneiOS`) is heavily tied to Qualcomm/Adreno (`drm2kgsl`, `/dev/kgsl-3d0`). Cannot be used as a direct base without full bridge rewrite.
- **MediaTek Tracker Prior Art:**
  - Lenovo Xiaoxin Pad 12.1 2025 (`MT6835` / Mali-G57) tracked in `UniXNU` family (`LittleStar-OuO/UniXNU-tb365fc`).
- **Hosted-XNU gate (CI, M1):** `.github/workflows/build-xnuhost-v2440.yml` cross-compiles upstream `xnuhost` + synthetic test kernel for `aarch64-linux-android` (static, no Apple content); `tools/xnuhost-gate{.sh,.ps1}` / `xnuhost-gate-phone.sh` run the upstream five-boot check on the phone (test-only, `/data/local/tmp`). Earlier session recorded boots 1, 2b, 3, 4 passing and boot 5 failing on 28 KiB VmPTE under the 64 KiB trim floor (test-only); re-verify logs before quoting numbers.

### Unverified / Pending Research
- Whether a mainline Panfrost `.ko` can be built for kernel 5.15.197 and loaded via KernelSU.
- GPU bridge decision: vendor Mali GLES 3.2 bridge vs. Panfrost kmod vs. software fallback.
- Exact display timings (need panel driver source or EDID).
- Whether `vivo_ts` (event4) is the primary touch device or just a wrapper.

---

## 5. Important Decisions & Reasoning
1. **Hosted XNU over Native Boot:** Selected because bootloader MUST remain locked. Native UEFI/bootloader hacks are impossible without unlocking.
2. **Host GLES over Vulkan/Metal:** Mali-G57 (v9) lacks conformant Vulkan in PanVK; the vendor GLES 3.2 stack is what is verified on the phone. CoreAnimation composition path is still open.
3. **Dedicated Data Folder (`/data/iOS_data`):** Holds `ios.img` loop mount to avoid repartitioning stock Android storage.
4. **Display Bridge Strategy:** Use MediaTek MMSYS DRM/KMS (`/dev/dri/card0`) for framebuffer control; GPU path open (vendor GLES bridge / Panfrost if a kmod can be built / software fallback).
5. **App â†” daemon IPC (A1, 2026-12-18; A2 protocol v2; A3 protocol v3; A4 protocol v4):** newline-delimited JSON over the child's stdin/stdout pipes â€” no socket, port, permission or SELinux file needed; pipe EOF makes the daemon exit, so it cannot orphan; works unchanged under `su -c` (`exec '<path>' --stdio`). A2 adds read-only `uid` + `selinux_context` (`/proc/self/attr/current`) facts and falls back to a direct unprivileged spawn with an explicit log if `su` is missing/denied/no handshake; A3 adds read-only `probe`; A4 extends `probe` with input devices/binder/backlight and fixes pid clobbering in the launcher status.
6. **APK packaging (A1):** `viosd` is built by CI with NDK r28c and packaged as `jniLibs/arm64-v8a/libviosd.so` (`useLegacyPackaging = true`), extracted to `nativeLibraryDir` as an executable, spawned by the Kotlin app. Package `com.vios.launcher`, `0.1.0-a1`, minSdk 29, targetSdk 36.
7. **CI debug signing (A1, commit `19aaf23`):** CI signs with a project debug key stored in repo secrets `VIOS_KEYSTORE_B64` / `VIOS_KEYSTORE_PASSWORD` (RSA 2048, alias `vios`, `CN=ViOS debug`, cert SHA-256 `8b1d941aâ€¦09cbc4`), so `adb install -r` updates in place across CI runs. `*.keystore`/`*.jks` gitignored; local builds without `-Pvios.keystore` keep `~/.android/debug.keystore`.

---

## 6. Implemented Features & Changed Files
- Repository `E:\ViOS`, branch `master` â†’ `https://github.com/HelloGuyWhoSeesThis/viOS` (private; renamed 2026-12-12 from `hamzaphone34861-ship-it/viOS` for privacy).
- Tracker: `vivo-v50-lite-5g` at `https://hackios.appaiproxy.com/device/vivo-v50-lite-5g`; fork **864** (`HelloGuyWhoSeesThis/viOS`) is the tracked/main fork since 2026-12-22 (old forks 797/778 were deleted by admin; claim 106 reclaimed); GPU area updated to vendor GLES findings. Tracker prefs (`~/.config/iosonand/agent-prefs.json`): `updates: ask`, `posts: ask` (asked 2026-12-12).
- **A1 app + daemon** (HEAD `a6f1cdc`, 2026-12-18):
  - `app/` â€” Gradle project: `launcher/` Kotlin `com.vios.launcher` (`MainActivity.kt`: spawns daemon, JSON protocol, Start/Ping/Stop, read-only device facts, log view), manifest, layout/strings/theme/icon; `build.gradle.kts` optional `-Pvios.keystore` signing.
  - `daemon/` â€” Rust crate `viosd` 0.1.0: `src/lib.rs` (protocol structs, state machine, facts, 7 tests), `src/main.rs` (stdio loop, bounded line reader with 64 KiB drain, `--self-test`, 3 tests), `Cargo.lock`.
  - `.github/workflows/build-app-v2440.yml` â€” NDK daemon build, Gradle APK build with project keystore, `apksigner` cert print, APK artifact `vios-launcher-a1-debug-apk`.
  - `docs/app-milestone-a1.md` â€” protocol, safety, signing, and on-phone evidence; A2 section (KazeSU launch, identity, fallback, pending device checks).
  - **A2 app + daemon (local source, 2026-12-18; CI green run `50389828896`; device verification pending):** `MainActivity.kt` launches `libviosd.so` via `su -c` with shell-quoted path, logs actual `uid` + `selinux_context`, only claims rooted when `uid=0` + `root=true`, falls back unprivileged (A1) if `su` fails/exits before handshake; `daemon/src/lib.rs` protocol v2 adds read-only `selinux_context` + test; local cargo + Gradle checks pass.
  - **A3 app + daemon (2026-12-22; CI green run `51151713938`; installed and verified on V2440 2026-12-23):** `daemon/src/lib.rs` protocol 3 adds read-only `probe` (fixed-path stat/read_dir + two `/proc/sys` text reads, five info events, exact JSON schema; 3 new tests -> 13 total); `MainActivity.kt` adds Probe (read-only) + Copy log buttons, three button rows, A3 labels; version `0.2.0-a3` / versionCode 3; `docs/probe-protocol.md`, `docs/app-milestone-a3.md`; workflow artifact `vios-launcher-a3-debug-apk`. On-device evidence (unprivileged fallback, rooted KazeSU launch, probe, Copy log toast, clean Stop) is recorded in `docs/app-milestone-a3.md`; screenshots `artifacts/a3-shot-*.png` (untracked).
  - **A4 app + daemon (2026-12-23; CI green run `51396246785`, commit `446c43a`; installed and verified on V2440):** `daemon/src/lib.rs` protocol 4 extends read-only `probe` with `input_nodes` (`/dev/input` listing), parsed `input_devices` (`/proc/bus/input/devices` name/handlers/event), `present.{binder,hwbinder,vndbinder,ashmem,proc_config_gz}`, `backlight_max` (`/sys/class/leds/lcd-backlight/max_brightness`), 7 `probe:` events, 3 new parser tests -> 16 total; daemon version `0.2.0`; `main.rs` self-test checks probe read-only/idle; `MainActivity.kt` fixes probe reply blanking pid (keeps identity from hello/status), adds `Status` button, 4 button rows, version `0.3.0-a4` / versionCode 4; `docs/app-milestone-a4.md`, `docs/probe-protocol.md` updated to protocol 4; workflow artifact `vios-launcher-a4-debug-apk`. On-device evidence in `docs/app-milestone-a4.md`; screenshots `artifacts/a4-shot-*.png`, direct JSON `artifacts/a4-direct-protocol4-output.txt` (untracked).
  - **A5 daemon (2026-12-23; daemon `0.3.0`, protocol 5; CI run `51416152515`, commit `47f3aaa`; installed and verified on V2440):** `daemon/src/lib.rs` fixes the trailing NUL in `selinux_context` (and other NUL-terminated proc text reads); adds `input_caps` (read-only evdev capability query via `EVIOCGABS`/`EVIOCGPROP` on an `O_RDONLY|O_NONBLOCK` fd — no grab, no writes), `backlight_brightness`, `battery_capacity`/`battery_status`, `thermal_zones`, `vintf_manifests`; 9 `probe:` event lines; 18 host tests; self-test 16 checks; `main.rs` self-test extended; `MainActivity.kt` auto-probe on start; version `0.4.0-a5` / versionCode 5; `docs/app-milestone-a5.md`, `docs/probe-protocol.md` updated to protocol 5; workflow artifact `vios-launcher-a5-debug-apk`. On-device evidence in `docs/app-milestone-a5.md`.
  - **A6 launcher (2026-12-23; CI run `51416152515`, commit `47f3aaa`; installed and verified on V2440):** daemon unchanged `0.3.0` protocol 5; `MainActivity.kt` auto-probes on first `state="running"` reply (no button press needed); dedicated hardware inventory panel (battery, backlight, thermal/VINTF counts, primary touchscreen via most-multitouch-slots rule, GPU/IPC presence); probe freshness in status line; version `0.4.0-a6` / versionCode 6; `docs/app-milestone-a6.md`; workflow artifact `vios-launcher-a6-debug-apk`. On-device evidence `artifacts/a6-evidence.md` (committed `ee0c7b8`), screenshot `artifacts/a6-shot-running.png` (untracked). Verified `touch: event4 vivo_ts 10799x23999 slots=10`, battery 72% Charging, bl 1124/3515, tz 37, vintf 36, `gpu: mali0 yes, card0 yes`, `ipc: dma_heap_system yes`.
  - **A7 daemon + launcher (2026-12-23; host checks done; CI/APK install pending):** daemon `0.4.0`, protocol 6: read-only multitouch stream (`touch`/`touch.on`/`touch.off` commands; background reader thread opens chosen `/dev/input/eventN` with `O_RDONLY|O_NONBLOCK`, never grabs; Multitouch-protocol-B tracker; unsolicited `{"event":"touch"}` frames on stdout; clean stop/join on `touch.off`/`shutdown`/EOF; 24-byte `input_event` LE parser); `Request.arg` field for optional `eventX` node selection; `daemon/src/main.rs` `LineSink`-based stdio loop, stream spawn/join, A7 self-test checks; 18 host unit tests + 24-check self-test + `cargo check --target aarch64-linux-android` clean; `docs/app-milestone-a7.md`, `docs/probe-protocol.md` updated to protocol 6; launcher `0.5.0-a7` / versionCode 7: Touch on (read-only) / Touch off buttons + live monospace readout (frames update readout only, never appended to the 400-line log ring); `MainActivity.kt` unsolicited frame handler, `sendCommand(arg)`, `resetTouchUi()` on stop/exit/fallback; workflow artifact `vios-launcher-a7-debug-apk`.
  - **A8 app-driven iOS session (2026-12-25, local build; installed, on-device test pending root):** daemon `viosd 0.5.0`, protocol 7: new `daemon/src/ios.rs` (pure parsers + unix `execute`) and `ios.status` / `ios.start` (optional decimal `arg` = versionCode; default reads `com.fahadali.oneos` with `dumpsys package`) / `ios.stop` commands; `Action` enum replaces `StreamAction`; `Daemon::handle` stays pure, the stdio loop runs the staged root script `/data/local/tmp/oneios/bin/oneios_root.sh` (`status`, `switch <code> 1`, `return`) the way the host tool's `phone status/switch/return` do (`@@OK switch`/`@@REFUSED`/`@@OK return started|nothing`, `switch.log` epoch fallback, session check via `session/xnuhost.pid`); 27 lib + 3 bin host tests, self-test 28 checks; launcher `0.6.0-a8` / versionCode 8: Session status / Start iOS / Return to Origin buttons + session panel (auto-refresh after start/stop); built locally (WSL cargo 1.101.0 + NDK 28.2 aarch64-linux-android29 + Gradle with `artifacts/vios-debug.keystore`), APK 3,104,626 bytes sha256 `7036049170b8f447eb90258ecb72de567392e7e5d241ab9fb4a2d668cca42f7c`; installed with `adb install -r` (versionCode=8, not launched); follow-up `0.6.1-a8` versionCode 9 adds the chord hint (inside iOS, Origin is stopped so the app's Return button cannot be tapped: **hold Volume Up + Volume Down 3 s** — the switch watcher's `getevent` chord reader writes `session/return.request` and runs `oneios_return.sh`; V2440 Volume Up = event0 `mtk-kpd`, Volume Down = event1 `mtk-pmic-keys`, so the poll fallback is what handles the cross-device hold; the switch preflight refuses without both keys). APK 2,775,788 bytes sha256 `c62455ce…3b31`, installed `Success` versionCode=9 not launched. **Fixed on-device 2026-12-25:** first Start iOS failed because `ios.start` had no `arg` and `com.fahadali.oneos` (source of the versionCode) is not installed; `0.6.2-a8` (versionCode 10) makes the launcher send `ios.start arg=<BuildConfig.VERSION_CODE>`; verified end-to-end: app Start daemon (KazeSU root) -> Start iOS -> `oneios_root.sh switch 10 1` -> xnuhost -> iOS lock screen (screenshots `artifacts/a8-evidence/`). `0.6.3-a8` (versionCode 11) wraps the layout in a ScrollView + `log_scroll` 240dp (the log had been squeezed to 0 height by the probe inventory); installed after the fail-safe return reboot (in-place return again hit the audioserver gate -> warm reboot; root lost per-boot, phone left locked on Origin). `docs/app-milestone-a8.md`.
  - **Hardware inventory (2026-12-23):** `docs/hw-inventory-v2440.md` (M0/early M3 read-only capture, see Â§4).
  - **M4 hosted image set + staging (2026-12-25):** `oneios-tool build all --profile 24B156 --jobs 2` succeeded in WSL2 Ubuntu (rc=0): `out/image/24B156` 61 files / 18,559,366,282 bytes, manifest `ca90388e…`, `kernel.kc` `492ff846…`, `data.seed` `1460d73f…`; host `image verify` rc=0. On V2440, created only `/data/local/tmp/oneios`, installed the three fork scripts (`app stage-scripts`), staged runtime `0.0.0-dev` (`phone stage runtime out/m4-runtime`) and the full image set (`phone stage image out/image/24B156`, fresh-set import, 9m55s). **M4 gate met:** `phone image-check -s <serial>` → `image: manifest.json and the 59 files it lists agree` (rc=0); `phone status` shows `@@RESULT image 1 27.2.1 24B156 18559366282`, `@@RESULT ready 1`, session none. No session opened, no system/partition/Origin data touched. Evidence: `artifacts/m4-evidence.md` + `artifacts/m4-logs/`.
  - **M5 first hosted boot (2026-12-25, ~11:29–11:50 UTC):** `oneios-tool phone switch -s <serial> --version-code 1` → `@@OK switch`, `switch rc=0`. Session `@@RESULT session open running` / `outcome none`; xnuhost pid 18308/18310 (`--set session-mode=hosted`, `gpu=2d`) with `[xnuhost-tasks]`; `oneios-audio`/`oneios-camera` up; guest Data store under `/data/local/tmp/oneios/data` (32 GiB sparse `data.img`, 2.3 GiB used by 11:49); `session/ready` 13:32 local. Guest UI layer active in the log (`SpringBoard[34]`, `PosterBoard`, `backboardd`, `runningboardd`, `iconservicesagent`, widgets). **User-confirmed visuals on the phone:** Apple logo → lock screen (date, clock, "swipe up to open") → after unlocking, Home Screen with icons present; UI very slow (~"3 fps") and background pure black — both consistent with `gpu=2d` CPU compositing and tracked as M6 items (GPU record + wallpaper layer). Known non-fatal issue: AMFI kills the `sapd-ios` exec (`dynamic-codesigning disallowed on non-platform process`); boot continues. All writes confined to `/data/local/tmp/oneios`. Evidence: `artifacts/m5-evidence.md` + `artifacts/m5-logs/` (incl. `SHA256SUMS`). **Remaining M5 gate:** clean return to Origin (`phone return`) — user confirmation required; session was still live at capture.
  - `runtime/` â€” `gles-test`, `display-test`; `board/` â€” device facts; `tools/` â€” `xnuhost-gate*`, `handoff.mjs`; `.claude/skills/iosonand-tracker/SKILL.md`.
- Created `CLAUDE.md`, `AGENTS.md`, `.gitignore`, `docs/` (including `diag-readonly-v2440.md`, `gles-test-v2440.md`, `plan-ios-boot-v2440.md`, `app-milestone-a1.md`).
- Created `/data/iOS_data` on phone via root (persistent user data, never wipe).
- Persistent phone changes so far: `/data/iOS_data` (created earlier), app `com.vios.launcher` updates installed via `adb install -r` (project debug key), and the KazeSU allowlist entry for `com.vios.launcher` (granted through the KazeSU manager UI on 2026-12-23). Nothing flashed, no partition/NVRAM/persist changes, bootloader still locked.
- Configured living handoff hooks in `.claude/settings.local.json`.

---

## 7. Build and Test Results
- `adb shell "su -c id"` â†’ `uid=0(root) context=u:r:ksu:s0` (PASS)
- `mkdir -p /data/iOS_data` â†’ Directory created with `0777` permissions (PASS)
- Tracker login â†’ `saved_to: C:\Users\hamza\.config\iosonand\tokens.json` (PASS)
- GPU module check: `mali_kbase_mt6835` loaded (closed), `panfrost` not present (EXPECTED)
- Display DT: `mediatek,mt6835-mmsys` at `0x14000000`, DSI panel `pd2435,tm,nt37703a,vdo` (VERIFIED)
- Touch DT: `goodix_sidefp`, `goodix_udfp`, `focaltech_sidefp` + virtual `vivo_ts` (event4) (VERIFIED)
- `gles-test` CI + phone run on V2440: Android vendor Mali GLES render + `glReadPixels` readback PASS; no iOS/GPU-compositing claim.
- `daemon` tests (local): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` â†’ 10 tests pass (7 lib + 3 bin); `viosd --self-test` â†’ PASS. (Local Rust: rustup user-level stable 1.100.1; default msvc toolchain cannot link locally â€” use the gnu toolchain; CI uses NDK.)
- A1 CI runs: `50379404793` (`475465f`), `50380229730` (`e34a009`), `50381909263` (`9fe01f9`), `50382904340` (`74b971f`), `50384035331` (`19aaf23`) â€” all green.
- A2 local checks (2026-12-18): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` â†’ 10 tests pass (7 lib + 3 bin); `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` â†’ BUILD SUCCESSFUL. No APK installed after A2 yet.
- A3 local checks (2026-12-22): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` â†’ 13 tests pass (10 lib + 3 bin), 0 failed; `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` â†’ BUILD SUCCESSFUL. Independent Luna 6 review findings (directory error handling, file-type checks, exact test/schema assertions, docs alignment) fixed.
- A3 CI (2026-12-22, commit `a12331f`): `Build ViOS launcher (V2440)` run `51151713938` green â€” cargo tests, aarch64 `viosd` build, APK build, `lib/arm64-v8a/libviosd.so` check, artifact `vios-launcher-a3-debug-apk` (sha256 `16130936ef22970c843d70d3a056f13eb130f2362518ce7e80a0ca375b1ce929`).
- **A3 on V2440 (2026-12-23):** APK installed in place with `adb install -r` â†’ `versionCode=3`, `versionName=0.2.0-a3`, `lastUpdateTime=2026-12-23 19:06:26`. Unprivileged run: `su` EACCES â†’ fallback (`libviosd.so` unprivileged), `identity| unprivileged â€¦ uid=10715 context=u:r:untrusted_app:s0:c203,c258,c512,c768`, `viosd 0.1.0 starting (protocol 3, pid 10427, uid 10715, stub)`, probe 5 lines with `kernel=?`, stop `daemon exited (code 0)`, no orphan. KazeSU grant via manager App Profile â†’ allowlist contains `com.vios.launcher`; rooted run: `requested KazeSU for libviosd.so`, `viosd 0.1.0 starting (protocol 3, pid 16733, uid 0, stub)`, `identity| rooted uid=0 context=u:r:ksu:s0`, rooted probe `kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564`, stop `shutdown (#14)` â†’ `daemon exited (code 0)`, no orphan; Copy log toast shown; no `FATAL EXCEPTION`. Screenshots in `artifacts/a3-shot-*.png` (untracked).
- A4 local checks (2026-12-23): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` â†’ **16 tests pass** (13 lib + 3 bin), 0 failed; `cargo run --quiet -- --self-test` â†’ PASS (15 checks); `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` â†’ BUILD SUCCESSFUL.
- **A4 on V2440 (2026-12-23):** CI run `51396246785` green (commit `446c43a`, artifact `vios-launcher-a4-debug-apk`, sha256 `807587f9bb1bc772610df415ce5f4e540db9f0c80eca63736aa76c92f5445fd4`, `libviosd.so` 490376 bytes, cert `CN=ViOS debug` SHA-256 `8b1d941aâ€¦09cbc4`). `adb install -r` â†’ Success; `versionCode=4`, `versionName=0.3.0-a4`, `lastUpdateTime=2026-12-23 19:40:23`. Verified rooted start/Status/Probe/Stop + direct protocol-4 JSON; see `docs/app-milestone-a4.md`. Known residue: `selinux_context` serializes trailing NUL (`u:r:ksu:s0\u0000`); fix next. OneiOS runtime `0.1.114` arm64 package downloaded & extracted under `Temp\opencode\oneios-runtime-0.1.114` (sha256 matches release); its bridge tools were used for the M3 survey (see `docs/m3-bridge-survey-v2440.md`).
- **A5+A6 on V2440 (2026-12-23):** CI run `51416152515` green (commit `47f3aaa`, artifact `vios-launcher-a6-debug-apk`, APK sha256 `d1977e4f…`). `adb install -r` → Success; `versionCode=6`, `versionName=0.4.0-a6`, `lastUpdateTime=2026-12-23 21:18:52`. Auto-probe fired on start (`probed 21:19:27.772`), inventory panel populated (battery 72% Charging, bl 1124/3515, tz 37, vintf 36, `touch: event4 vivo_ts 10799x23999 slots=10`, `gpu: mali0 yes, card0 yes`, `ipc: dma_heap_system yes`); clean Stop, no orphan. Evidence `artifacts/a6-evidence.md` (committed `ee0c7b8`), screenshot `artifacts/a6-shot-running.png` (untracked).
- **A7 on V2440 (2026-12-23, commit `b047d51`):** CI run `51422070515` GREEN (3m10s), artifact `vios-launcher-a7-debug-apk` (1,088,479 bytes), APK SHA256 `1c6b07201563c379e8abb4625e8cbc36df7eaa2357efc386cf02ae2a3929073a`. **On-device VERIFIED** (phone free): installed `versionCode=7`/`0.5.0-a7`; Start(rooted)→auto-probe; Touch on→`streaming event4`; physical taps→live `last seq=100…410 s0=x,y`, log ring stayed 30 lines; Touch off→`stopping event4 (70 frames, 478 events)`; Stop→`daemon exited (code 0)`, no orphan. Full evidence: `artifacts/a7-evidence.md` + `artifacts/a7-shot-live.png`.
- **A8 build + install (2026-12-25, local, phone on Origin):** WSL `cargo test` 27 lib + 3 bin pass (0 warnings); `--self-test` PASS (28 checks); `cargo build --release --target aarch64-linux-android` (NDK 28.2 `aarch64-linux-android29-clang`) -> `libviosd.so` 627,552 bytes sha256 `05ec791c…50dc`; `gradlew :launcher:assembleDebug` with the project keystore -> `launcher-debug.apk` 3,104,626 bytes sha256 `70360491…2f7c`; `adb install -r` -> `Success`, `versionCode=8`, `versionName=0.6.0-a8`, `pidof com.vios.launcher` rc=1 (not launched, session not started). On-device start/stop via the app pending KazeSU root re-apply. `docs/app-milestone-a8.md`.
- **M5 first hosted boot on V2440 (2026-12-25):** `phone switch` rc=0 → `@@RESULT session open running` / `outcome none`; xnuhost running with guest task pool; `oneios-audio`/`oneios-camera` daemons up; guest user-space/SpringBoard layer logged; `data.img` 2.3 GiB used; thermal 46.7→49.2 °C; host RAM dip recovered. User-confirmed on screen: Apple logo → lock screen → Home Screen with icons (touch: unlock swipe + app-open attempt). Low fps (~"3 fps") + pure-black background expected under `gpu=2d` (M6). AMFI `sapd-ios` exec kills logged, non-fatal. PASS as far as the remaining clean-return gate. Evidence: `artifacts/m5-evidence.md` + `artifacts/m5-logs/` (SHA256SUMS).
- **A1 on the V2440 (2026-12-18, CI run `50384035331`, APK sha256 `0bb03d3fb71fd4de6c894c4f4ea8a8b19c60e2956b4c5d162e6845753e52b04d`, cert `CN=ViOS debug`):**
  - `adb install` â†’ Success; `versionName=0.1.0-a1`, `primaryCpuAbi=arm64-v8a`; `libviosd.so` extracted to `.../lib/arm64/`.
  - Launch: screen shows `vivo V2440 (V2440)`, `Android 16 (API 36)`, `arm64-v8a`, `page 4096 bytes`, `iOS data present`, `launcher 0.1.0-a1 (A1)`; title clears the status bar.
  - Start daemon: PK spawns daemon; log shows `hello (#1)`, `start (#2)`, `viosd 0.1.0 starting (protocol 1, pid â€¦, uid â€¦, stub)`, hello/start replies, `iOS data: /data/iOS_data present, no ios.img (read-only check, nothing is written)`, `state=running (stub)`; status **`daemon: running / stub`**.
  - Ping: `hello` answered repeatedly.
  - Stop daemon: `shutdown (#3)` â†’ `shutdown requested` â†’ `reply shutdown: bye` â†’ `daemon exited (code 0)`; status `daemon: not running / exited`; no daemon process left.
  - No `FATAL EXCEPTION` in logcat. Evidence + screenshots in `docs/app-milestone-a1.md` (`artifacts/a1-shot4-v3-start.png`, `a1-shot5-updated-launch.png`, `a1-shot6-updated-start.png`, `a1-shot7-updated-stop.png`; untracked in `artifacts/`).

---

## 8. Current Progress & Incomplete Work
- **Phase 1 (Board config & hardware probe):** COMPLETE â€” read-only M0/early-M3 inventory captured 2026-12-23 (`docs/hw-inventory-v2440.md`).
- **Phase 2 (Display + touch bridge):** PENDING â€” DRM/KMS framebuffer client, evdev â†’ IOHID (note: DRM modeset/page-flip writes are safety-rule territory â€” ask first)
- **Phase 3 (Storage / iOS rootfs):** PENDING
- **Phase 4 (GPU bridge):** PENDING â€” GPU path open (vendor Mali GLES 3.2 verified on host; Panfrost kmod not present)
- **Phase 5 (MediaCodec / VideoToolbox):** PENDING
- **Phase 6 (Audio, sensors, network):** PENDING
- **Phase 7 (Android launcher app + daemon):** IN PROGRESS — **A1 DONE** (installed & verified on V2440). **A2 DONE on-device** (unprivileged fallback + rooted KazeSU launch verified). **A3 DONE on-device** (protocol 3 read-only probe, Probe/Copy log buttons, Stop; verified unprivileged and rooted; CI run `51151713938`). **A4 DONE on-device** (pid status fix, Status button, protocol 4 probe with input/binder/backlight; CI run `51396246785`; installed and verified rooted). **A5 DONE on-device** (daemon `0.3.0` protocol 5: `selinux_context` NUL fix, `input_caps` read-only evdev caps, `backlight_brightness`/`battery_*`/`thermal_zones`/`vintf_manifests`; CI run `51416152515`; `docs/app-milestone-a5.md`). **A6 DONE on-device** (auto-probe on start, hardware inventory panel; same CI run `51416152515`; versionCode 6 `0.4.0-a6`; `artifacts/a6-evidence.md`). **A7 host checks done, CI/APK install pending** (daemon `0.4.0` protocol 6: read-only multitouch stream `touch.on`/`touch.off`/`touch`, reader thread, no grab, clean stop/join; 18 unit tests + 24-check self-test; launcher `0.5.0-a7` versionCode 7: Touch on/off buttons + live readout; `docs/app-milestone-a7.md`). **A8 BUILT + INSTALLED (on-device test pending root)** (daemon `0.5.0` protocol 7: `ios.status`/`ios.start`/`ios.stop` driving `oneios_root.sh`; launcher `0.6.0-a8` versionCode 8 with Session status / Start iOS / Return to Origin + session panel; installed not launched; `docs/app-milestone-a8.md`; `0.6.1-a8` / versionCode 9 adds the inside-iOS return chord hint).
- **Phase 8 (Polish):** PENDING

---

## 9. Next Concrete Steps
1. ~~**A7 on-device**~~ **DONE (2026-12-23, phone free):** verified on V2440 — install `versionCode=7`, Start→auto-probe, Touch on→`streaming event4`, physical taps→live `last seq=… s0=x,y` (log ring clean), Touch off→`stopping event4 (70 frames, 478 events)`, Stop→`code 0` no orphan. Evidence in `artifacts/a7-evidence.md` + `artifacts/a7-shot-live.png`. (Note: after the layout gained the touch row, button y-coordinates shift on start; re-dump uiautomator before tapping.)
2. ~~**M1 gate**~~ **DONE (2026-12-24, root run on phone):** `xnuhost-gate-phone.sh` → 5 of 6 sub-boots pass. Gate criteria met: `TESTKERNEL: all passed` (boots 1 and 2b), `perf:` lines, no `kernel_panic`; `vm.max_map_count raised from 65530 to 1048576` clears the Dec 13 unprivileged error. Boot 5 (trim) fails on a documented upstream heuristic mismatch (guest task's 28 KiB PTE < 64 KiB trim floor; plan §M1, fork commits `fd41049`/`4e84f12`) — not an MT6835 failure. Evidence in `artifacts/m1-evidence.md` + `artifacts/m1-logs/`; on-phone artifacts SHA256-verified against CI's `SHA256SUMS`.
3. ~~**M4 gate**~~ **DONE (2026-12-25):** image set built in WSL2 Ubuntu, staged on V2440, `phone image-check` rc=0 (`image: manifest.json and the 59 files it lists agree`), `ready 1`. Evidence: `artifacts/m4-evidence.md` + `artifacts/m4-logs/`. ~~**Next: M5 first hosted boot**~~ **M5 IN PROGRESS (2026-12-25):** switch rc=0, session `open running`, guest booted to the lock screen and, after the user's unlock swipe, to a Home Screen with icons (gates met: boot markers, first frame, Home Screen, touch). Evidence: `artifacts/m5-evidence.md` + `artifacts/m5-logs/`. Clean return DONE (2026-12-25, user-requested): `phone return` did not see the restore line in 180 s; the script's fail-safe reboot brought Origin back (root lost until re-applied; staged set survived). In-place return not completing logged as M5 follow-up (`artifacts/m5-logs/phone-return.txt`). **A8 app-driven session** installed (2026-12-25, not launched); on-device `ios.*` test needs KazeSU root re-applied + a user tap.
4. **Tracker:** A5/A6 update posted (id 129); A7 update posted (id 131). M1 update (gate passed, boot 5 upstream heuristic note) + M5 boot-success update (Home Screen confirmed, ~3 fps / black background as M6 items, AMFI `sapd-ios` non-fatal, return = fail-safe reboot) drafted -> show user, post after their yes (prefs `updates: ask`); after that make `HelloGuyWhoSeesThis/viOS` public (user explicit). No image/video upload without explicit file + caption yes.
5. **Phase 2a:** before any DRM/KMS framebuffer client or modeset/page-flip write on `/dev/dri/card0`, analyze the safety-rule risk (KMS state) and get explicit user yes.
6. **Phase 2b:** map `vivo_ts` (`event4`) evdev events to IOHID format for XNU (read-only event read first — A7 touch stream is a precursor).
7. **GPU bridge:** decide vendor GLES bridge vs. attempt Panfrost kmod for 5.15.197 (module loading via KazeSU is a persistence/risk item — ask first).
8. ~~Begin `xnuhost` integration~~ DONE — `xnuhost` built via CI (`build-xnuhost-v2440.yml`) and runs the hosted testkernel on-device (M1, item 2); M4 continues the integration with the real image set.
9. Keep tracker text updates current (prefs: `updates: ask`, `posts: ask`).

---

## 10. Important Restrictions Reminder
- **LOCKED BOOTLOADER:** Do not unlock or attempt bootloader-level flashing.
- **SAFETY RULE (Â§0):** any chance of brick/data loss â†’ don't; ask and wait for explicit yes. Persistence test applies.
- **PERMISSIONS:** Ask for approval before external downloads, deletions, device modifications, or tracker updates.

---

## 11. Side Repo â€” `HelloGuyWhoSeesThis/vbmeta-action-patcher` (2026-12-15)
- Not part of viOS and not needed by the hosted-XNU plan; it only produces a vbmeta image with the AVB flags `0x03` (disable-verity + disable-verification) and does **not** re-sign it.
- Failing run `49596566548` ("Patch VBMeta", attempt with `ARCHITECTURE=armaebi-v7a`): the input option was misspelled while the directory is `armeabi-v7a`, so `chmod` hit `No such file or directory`. Even with the right name, an ARM binary cannot execute on an `ubuntu-latest` x86_64 runner.
- Fixed in commits `4294439`, `c58fdd0`, `63644ae`, `5e7c123`: option spelled `armeabi-v7a`, the workflow now maps `uname -m` to the matching directory (warns when the request differs), logs the patched flags with `od`, actions bumped to `checkout@v7` / `release-action@v1.21.0`, README updated.
- Verified: run `49598554292` green on `main`; log shows `Successfully disabled verification` and `vbmeta header flags: 00 00 00 03`; released file differs from the input in exactly one byte (offset 123, `00` â†’ `03`). Test releases were deleted.
- **Safety finding:** the `vbmeta.img` uploaded in commit `12a7818` is not from the vivo. It is an AVB 1.0 image signed by Samsung (`SignVer202` trailer, `SM-A137F_MEA_MEA_MKEY0`, `SRPVD04A012`), i.e. a Galaxy A13 `vbmeta.img`. Flashing it on the V2440 would brick the phone; per `AGENTS.md` nothing was flashed.
