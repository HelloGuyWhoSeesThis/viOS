# HANDOFF.md — viOS Project State
*Last updated: 12/23/2026, 7:34:44 PM local time*

---

## 0. Safety Rule (highest priority — user rule, 2026-12-12; clarified 2026-12-18)
**If anything has a chance of bricking the phone or losing data (files deleted, overwritten or lost on storage), stop immediately.**
- "Chance" is enough to stop, not just "likely." Stop immediately, ask the user, and wait for an explicit yes when any risk exists.
- **What "data loss" means (user clarification, 2026-12-18):** files deleted/overwritten/lost on storage. Transient in-memory / active-process state (running processes, RAM) is excluded — do not count it as data loss. The concern is bricking the phone or losing persistent files/data.
- **Persistence test (user's wording): if an action leaves nothing behind after a reboot, it is allowed — but still ask first.** Anything that survives a reboot (partition/NVRAM writes, flashed images, installed system apps, lasting `/data` changes) is treated as a brick/data-loss risk and needs an explicit yes.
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
- **SoC:** MediaTek Dimensity 6300 (`MT6835T`) — 2× Cortex-A76 @ 2.4 GHz + 6× Cortex-A55 @ 2.0 GHz
- **GPU:** Mali-G57 MC2 (Valhall v9)
- **RAM / Storage:** 8-12 GB / UFS 2.2
- **Display:** 6.77" 1080×2392 120Hz OLED (panel: `pd2435,tm,nt37703a,vdo`)
- **Android OS:** Android 16 (API 36), kernel 5.15.197, SELinux Enforcing, AVB green
- **Root Setup:** DFRoot + KazeSU (KernelSU-based) — verified working (`uid=0 context=u:r:ksu:s0`); temporary, not persistent across reboot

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
┌─────────────────────────────────────────────────────────────┐
│                    Android App (Kotlin)                     │
│   • One-tap Start/Stop  • Progress/Logs  • IPC (stdio JSON) │
│   • Device facts (model, API, abi, page size, /data/iOS_data)│
└──────────────────────────┬──────────────────────────────────┘
                           │ newline-delimited JSON over stdin/stdout
┌──────────────────────────▼──────────────────────────────────┐
│              Privileged Root Daemon (Rust, viosd)           │
│   • Manages xnuhost lifecycle  • /data/iOS_data/ios.img      │
│   • Managed under KazeSU (KernelSU) — target for A2         │
└──────────────────────────┬──────────────────────────────────┘
                           │
┌──────────────────────────▼──────────────────────────────────┐
│                   xnuhost (Rust, adapted)                   │
│   • XNU kernel as Linux userspace process                   │
│   • xh-core: syscall trapping, AArch64 page tables          │
│   • xnuloader: loads prelinked iOS Mach-O image             │
│   • onebridges MediaTek backends:                           │
│      - Display/GPU: DRM/KMS + host GLES bridge (open)       │
│      - Video: MediaCodec HEVC/H264 (VideoToolbox bridge)    │
│      - Audio: AAudio                                        │
│      - Input: evdev touch → IOHID                           │
└─────────────────────────────────────────────────────────────┘
```

---

## 4. Verified Hardware & Compatibility Findings

### Verified Facts
- **Android vendor GLES:** `gles-test` on V2440 verified **OpenGL ES renderer `ARM Mali-G57 MC2`**, runtime **OpenGL ES 3.2 v1.r38p1**, GLES 3.1 shader compilation/linking, triangle rendering, and `glReadPixels` readback. Center RGBA `[131, 58, 66, 255]` vs background `[26, 26, 26, 255]`. This is **not** Panfrost, iOS, Metal, or CoreAnimation proof. See `docs/gles-test-v2440.md`.
- **Device Root:** DFRoot + KazeSU grants functional `su` (`uid=0(root)` `context=u:r:ksu:s0`). `com.vios.launcher` was granted root through the KazeSU manager App Profile on 2026-12-23; `/data/adb/ksu/.allowlist` now contains `com.vios.launcher` with `u:r:ksu:s0` (persistent `/data` entry; file mtime 2026-12-23 19:19). KazeSU root itself remains temporary per boot.
- **A3 launcher verified on V2440 (2026-12-23):** CI APK `0.2.0-a3` (run `51151713938`, versionCode 3) installed in place. Unprivileged fallback verified (`uid=10715`, `u:r:untrusted_app:s0:c203,c258,c512,c768`), rooted launch verified after KazeSU grant (`uid=0`, `u:r:ksu:s0`, pid 16733), read-only probe (5 lines, `kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564` when rooted, `kernel=?` unprivileged), Stop exits code 0 with no orphan, Copy log toast shown, no `FATAL EXCEPTION`. A3 status-line bug found (probe reply showed `pid 0`) and fixed in A4 source.
- **M0/early M3 read-only inventory (2026-12-23):** `docs/hw-inventory-v2440.md` — kernel config (`ARM64_VA_BITS=39`, `USERFAULTFD=y` with `unprivileged_userfaultfd=0`, `MEMFD_CREATE=y`, binder/binderfs, ashmem, DMABUF_HEAPS, DRM, INPUT_EVDEV; no `CONFIG_UDMABUF`/`ION`/`PANFROST`/`DRM_MALI` line), nodes (`/dev/dri/card0` only, no renderD128, no udmabuf, 17 dma_heap entries, `/dev/mali0`, binder symlinks, ashmem, `/dev/input/event0..7`), DRM `card0-DSI-1` connected/enabled/dpms On with 4× `1080x2392` modes, 8 input devices (`event4` = `vivo_ts`, `event3` = `vivo_ts_fp`), backlight is `/sys/class/leds/lcd-backlight` (max 3515, no `/sys/class/backlight`), battery 61% Charging/Good, 37 thermal zones, 70 `<hal>` entries in `manifest.xml` + 35 fragments (HIDL-heavy audio 7.1/thermal/graphics 4.0/wifi 1.6 + AIDL composer3/light v2/vibrator v2/sensors v1/health/power v3). No bridge tool run yet.
- **Persistent Data Directory:** `/data/iOS_data` exists on device (mode `0777`); **no `ios.img` yet**. The launcher's read-only check reports `iOS data present` / `no ios.img`.
- **DRM Node:** `/dev/dri/card0` exists (`14000000.dispsys_config`), mapped to display system.
- **GPU Node:** `/dev/mali0` exists (Mali closed driver node, `mali_kbase_mt6835` module loaded).
- **Display Controller:** MediaTek MMSYS (`mediatek,mt6835-mmsys`), base `0x14000000`, status `okay`.
- **DSI Panel:** `pd2435,tm,nt37703a,vdo` at DSI@14017000 panel1@0, 1080×2392.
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
5. **App ↔ daemon IPC (A1, 2026-12-18; A2 protocol v2; A3 protocol v3; A4 protocol v4):** newline-delimited JSON over the child's stdin/stdout pipes — no socket, port, permission or SELinux file needed; pipe EOF makes the daemon exit, so it cannot orphan; works unchanged under `su -c` (`exec '<path>' --stdio`). A2 adds read-only `uid` + `selinux_context` (`/proc/self/attr/current`) facts and falls back to a direct unprivileged spawn with an explicit log if `su` is missing/denied/no handshake; A3 adds read-only `probe`; A4 extends `probe` with input devices/binder/backlight and fixes pid clobbering in the launcher status.
6. **APK packaging (A1):** `viosd` is built by CI with NDK r28c and packaged as `jniLibs/arm64-v8a/libviosd.so` (`useLegacyPackaging = true`), extracted to `nativeLibraryDir` as an executable, spawned by the Kotlin app. Package `com.vios.launcher`, `0.1.0-a1`, minSdk 29, targetSdk 36.
7. **CI debug signing (A1, commit `19aaf23`):** CI signs with a project debug key stored in repo secrets `VIOS_KEYSTORE_B64` / `VIOS_KEYSTORE_PASSWORD` (RSA 2048, alias `vios`, `CN=ViOS debug`, cert SHA-256 `8b1d941a…09cbc4`), so `adb install -r` updates in place across CI runs. `*.keystore`/`*.jks` gitignored; local builds without `-Pvios.keystore` keep `~/.android/debug.keystore`.

---

## 6. Implemented Features & Changed Files
- Repository `E:\ViOS`, branch `master` → `https://github.com/HelloGuyWhoSeesThis/viOS` (private; renamed 2026-12-12 from `hamzaphone34861-ship-it/viOS` for privacy).
- Tracker: `vivo-v50-lite-5g` at `https://hackios.appaiproxy.com/device/vivo-v50-lite-5g`; fork **864** (`HelloGuyWhoSeesThis/viOS`) is the tracked/main fork since 2026-12-22 (old forks 797/778 were deleted by admin; claim 106 reclaimed); GPU area updated to vendor GLES findings. Tracker prefs (`~/.config/iosonand/agent-prefs.json`): `updates: ask`, `posts: ask` (asked 2026-12-12).
- **A1 app + daemon** (HEAD `a6f1cdc`, 2026-12-18):
  - `app/` — Gradle project: `launcher/` Kotlin `com.vios.launcher` (`MainActivity.kt`: spawns daemon, JSON protocol, Start/Ping/Stop, read-only device facts, log view), manifest, layout/strings/theme/icon; `build.gradle.kts` optional `-Pvios.keystore` signing.
  - `daemon/` — Rust crate `viosd` 0.1.0: `src/lib.rs` (protocol structs, state machine, facts, 7 tests), `src/main.rs` (stdio loop, bounded line reader with 64 KiB drain, `--self-test`, 3 tests), `Cargo.lock`.
  - `.github/workflows/build-app-v2440.yml` — NDK daemon build, Gradle APK build with project keystore, `apksigner` cert print, APK artifact `vios-launcher-a1-debug-apk`.
  - `docs/app-milestone-a1.md` — protocol, safety, signing, and on-phone evidence; A2 section (KazeSU launch, identity, fallback, pending device checks).
  - **A2 app + daemon (local source, 2026-12-18; CI green run `50389828896`; device verification pending):** `MainActivity.kt` launches `libviosd.so` via `su -c` with shell-quoted path, logs actual `uid` + `selinux_context`, only claims rooted when `uid=0` + `root=true`, falls back unprivileged (A1) if `su` fails/exits before handshake; `daemon/src/lib.rs` protocol v2 adds read-only `selinux_context` + test; local cargo + Gradle checks pass.
  - **A3 app + daemon (2026-12-22; CI green run `51151713938`; installed and verified on V2440 2026-12-23):** `daemon/src/lib.rs` protocol 3 adds read-only `probe` (fixed-path stat/read_dir + two `/proc/sys` text reads, five info events, exact JSON schema; 3 new tests -> 13 total); `MainActivity.kt` adds Probe (read-only) + Copy log buttons, three button rows, A3 labels; version `0.2.0-a3` / versionCode 3; `docs/probe-protocol.md`, `docs/app-milestone-a3.md`; workflow artifact `vios-launcher-a3-debug-apk`. On-device evidence (unprivileged fallback, rooted KazeSU launch, probe, Copy log toast, clean Stop) is recorded in `docs/app-milestone-a3.md`; screenshots `artifacts/a3-shot-*.png` (untracked).
  - **A4 app + daemon (source 2026-12-23; local checks pass; CI/APK install pending):** `daemon/src/lib.rs` protocol 4 extends read-only `probe` with `input_nodes` (`/dev/input` listing), parsed `input_devices` (`/proc/bus/input/devices` name/handlers/event), `present.{binder,hwbinder,vndbinder,ashmem,proc_config_gz}`, `backlight_max` (`/sys/class/leds/lcd-backlight/max_brightness`), 7 `probe:` events, 2 new parser tests -> 15 total; daemon version `0.2.0`; `main.rs` self-test checks probe read-only/idle; `MainActivity.kt` fixes probe reply blanking pid (keeps identity from hello/status), adds `Status` button, 4 button rows, version `0.3.0-a4` / versionCode 4; `docs/app-milestone-a4.md`, `docs/probe-protocol.md` updated to protocol 4; workflow artifact `vios-launcher-a4-debug-apk`.
  - **Hardware inventory (2026-12-23):** `docs/hw-inventory-v2440.md` (M0/early M3 read-only capture, see §4).
  - `runtime/` — `gles-test`, `display-test`; `board/` — device facts; `tools/` — `xnuhost-gate*`, `handoff.mjs`; `.claude/skills/iosonand-tracker/SKILL.md`.
- Created `CLAUDE.md`, `AGENTS.md`, `.gitignore`, `docs/` (including `diag-readonly-v2440.md`, `gles-test-v2440.md`, `plan-ios-boot-v2440.md`, `app-milestone-a1.md`).
- Created `/data/iOS_data` on phone via root (persistent user data, never wipe).
- Persistent phone changes so far: `/data/iOS_data` (created earlier), app `com.vios.launcher` updates installed via `adb install -r` (project debug key), and the KazeSU allowlist entry for `com.vios.launcher` (granted through the KazeSU manager UI on 2026-12-23). Nothing flashed, no partition/NVRAM/persist changes, bootloader still locked.
- Configured living handoff hooks in `.claude/settings.local.json`.

---

## 7. Build and Test Results
- `adb shell "su -c id"` → `uid=0(root) context=u:r:ksu:s0` (PASS)
- `mkdir -p /data/iOS_data` → Directory created with `0777` permissions (PASS)
- Tracker login → `saved_to: C:\Users\hamza\.config\iosonand\tokens.json` (PASS)
- GPU module check: `mali_kbase_mt6835` loaded (closed), `panfrost` not present (EXPECTED)
- Display DT: `mediatek,mt6835-mmsys` at `0x14000000`, DSI panel `pd2435,tm,nt37703a,vdo` (VERIFIED)
- Touch DT: `goodix_sidefp`, `goodix_udfp`, `focaltech_sidefp` + virtual `vivo_ts` (event4) (VERIFIED)
- `gles-test` CI + phone run on V2440: Android vendor Mali GLES render + `glReadPixels` readback PASS; no iOS/GPU-compositing claim.
- `daemon` tests (local): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` → 10 tests pass (7 lib + 3 bin); `viosd --self-test` → PASS. (Local Rust: rustup user-level stable 1.100.1; default msvc toolchain cannot link locally — use the gnu toolchain; CI uses NDK.)
- A1 CI runs: `50379404793` (`475465f`), `50380229730` (`e34a009`), `50381909263` (`9fe01f9`), `50382904340` (`74b971f`), `50384035331` (`19aaf23`) — all green.
- A2 local checks (2026-12-18): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` → 10 tests pass (7 lib + 3 bin); `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` → BUILD SUCCESSFUL. No APK installed after A2 yet.
- A3 local checks (2026-12-22): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` → 13 tests pass (10 lib + 3 bin), 0 failed; `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` → BUILD SUCCESSFUL. Independent Luna 6 review findings (directory error handling, file-type checks, exact test/schema assertions, docs alignment) fixed.
- A3 CI (2026-12-22, commit `a12331f`): `Build ViOS launcher (V2440)` run `51151713938` green — cargo tests, aarch64 `viosd` build, APK build, `lib/arm64-v8a/libviosd.so` check, artifact `vios-launcher-a3-debug-apk` (sha256 `16130936ef22970c843d70d3a056f13eb130f2362518ce7e80a0ca375b1ce929`).
- **A3 on V2440 (2026-12-23):** APK installed in place with `adb install -r` → `versionCode=3`, `versionName=0.2.0-a3`, `lastUpdateTime=2026-12-23 19:06:26`. Unprivileged run: `su` EACCES → fallback (`libviosd.so` unprivileged), `identity| unprivileged … uid=10715 context=u:r:untrusted_app:s0:c203,c258,c512,c768`, `viosd 0.1.0 starting (protocol 3, pid 10427, uid 10715, stub)`, probe 5 lines with `kernel=?`, stop `daemon exited (code 0)`, no orphan. KazeSU grant via manager App Profile → allowlist contains `com.vios.launcher`; rooted run: `requested KazeSU for libviosd.so`, `viosd 0.1.0 starting (protocol 3, pid 16733, uid 0, stub)`, `identity| rooted uid=0 context=u:r:ksu:s0`, rooted probe `kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564`, stop `shutdown (#14)` → `daemon exited (code 0)`, no orphan; Copy log toast shown; no `FATAL EXCEPTION`. Screenshots in `artifacts/a3-shot-*.png` (untracked).
- A4 local checks (2026-12-23): `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` → **16 tests pass** (13 lib + 3 bin), 0 failed; `cargo run --quiet -- --self-test` → PASS (15 checks); `.\gradlew.bat :launcher:assembleDebug --offline` in `E:\ViOS\app` → BUILD SUCCESSFUL. CI/APK install pending.
- **A1 on the V2440 (2026-12-18, CI run `50384035331`, APK sha256 `0bb03d3fb71fd4de6c894c4f4ea8a8b19c60e2956b4c5d162e6845753e52b04d`, cert `CN=ViOS debug`):**
  - `adb install` → Success; `versionName=0.1.0-a1`, `primaryCpuAbi=arm64-v8a`; `libviosd.so` extracted to `.../lib/arm64/`.
  - Launch: screen shows `vivo V2440 (V2440)`, `Android 16 (API 36)`, `arm64-v8a`, `page 4096 bytes`, `iOS data present`, `launcher 0.1.0-a1 (A1)`; title clears the status bar.
  - Start daemon: PK spawns daemon; log shows `hello (#1)`, `start (#2)`, `viosd 0.1.0 starting (protocol 1, pid …, uid …, stub)`, hello/start replies, `iOS data: /data/iOS_data present, no ios.img (read-only check, nothing is written)`, `state=running (stub)`; status **`daemon: running / stub`**.
  - Ping: `hello` answered repeatedly.
  - Stop daemon: `shutdown (#3)` → `shutdown requested` → `reply shutdown: bye` → `daemon exited (code 0)`; status `daemon: not running / exited`; no daemon process left.
  - No `FATAL EXCEPTION` in logcat. Evidence + screenshots in `docs/app-milestone-a1.md` (`artifacts/a1-shot4-v3-start.png`, `a1-shot5-updated-launch.png`, `a1-shot6-updated-start.png`, `a1-shot7-updated-stop.png`; untracked in `artifacts/`).

---

## 8. Current Progress & Incomplete Work
- **Phase 1 (Board config & hardware probe):** COMPLETE — read-only M0/early-M3 inventory captured 2026-12-23 (`docs/hw-inventory-v2440.md`).
- **Phase 2 (Display + touch bridge):** PENDING — DRM/KMS framebuffer client, evdev → IOHID (note: DRM modeset/page-flip writes are safety-rule territory — ask first)
- **Phase 3 (Storage / iOS rootfs):** PENDING
- **Phase 4 (GPU bridge):** PENDING — GPU path open (vendor Mali GLES 3.2 verified on host; Panfrost kmod not present)
- **Phase 5 (MediaCodec / VideoToolbox):** PENDING
- **Phase 6 (Audio, sensors, network):** PENDING
- **Phase 7 (Android launcher app + daemon):** IN PROGRESS — **A1 DONE** (installed & verified on V2440). **A2 DONE on-device** (unprivileged fallback + rooted KazeSU launch verified). **A3 DONE on-device** (protocol 3 read-only probe, Probe/Copy log buttons, Stop; verified unprivileged and rooted; CI run `51151713938`). **A4 source + host checks done, CI/APK install pending** (pid status fix, Status button, protocol 4 probe with input/binder/backlight; 16 tests + self-test + Gradle build pass).
- **Phase 8 (Polish):** PENDING

---

## 9. Next Concrete Steps
1. **A4:** push source to `master`, watch CI (`Build ViOS launcher (V2440)`), download `vios-launcher-a4-debug-apk`, install with `adb install -r` (in-place update, same key), verify on phone: rooted start (`protocol 4`), Status button, Probe shows 7 lines (`input_nodes=[event0..event7]`, parsed `input_devices`, `binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515`) and status keeps real pid, Stop exits code 0/no orphan, no `FATAL EXCEPTION`; record evidence in `docs/app-milestone-a4.md` and tracker text update.
2. **M3 bridge survey:** run the existing OneiOS host-side bridge tools as root (`brightctl`, `batteryctl`, `thermalctl`, `sensorctl`, `wifictl`, `bridgectl`) and a read-only touch evdev capability probe (`getevent -lp`/`EVIOCGBIT`), building on `docs/hw-inventory-v2440.md`.
3. **Phase 2a:** before any DRM/KMS framebuffer client or modeset/page-flip write on `/dev/dri/card0`, analyze the safety-rule risk (KMS state) and get explicit user yes.
4. **Phase 2b:** map `vivo_ts` (`event4`) evdev events to IOHID format for XNU (read-only event read first).
5. **GPU bridge:** decide vendor GLES bridge vs. attempt Panfrost kmod for 5.15.197 (module loading via KazeSU is a persistence/risk item — ask first).
6. Begin `xnuhost` integration using OneiOS `xh-core` + `xnuloader` crates (MIT, importable as git deps).
7. Keep tracker text updates current after A4 verification (prefs: `updates: ask`, `posts: ask`; no image/video upload without explicit file + caption yes).

---

## 10. Important Restrictions Reminder
- **LOCKED BOOTLOADER:** Do not unlock or attempt bootloader-level flashing.
- **SAFETY RULE (§0):** any chance of brick/data loss → don't; ask and wait for explicit yes. Persistence test applies.
- **PERMISSIONS:** Ask for approval before external downloads, deletions, device modifications, or tracker updates.

---

## 11. Side Repo — `HelloGuyWhoSeesThis/vbmeta-action-patcher` (2026-12-15)
- Not part of viOS and not needed by the hosted-XNU plan; it only produces a vbmeta image with the AVB flags `0x03` (disable-verity + disable-verification) and does **not** re-sign it.
- Failing run `49596566548` ("Patch VBMeta", attempt with `ARCHITECTURE=armaebi-v7a`): the input option was misspelled while the directory is `armeabi-v7a`, so `chmod` hit `No such file or directory`. Even with the right name, an ARM binary cannot execute on an `ubuntu-latest` x86_64 runner.
- Fixed in commits `4294439`, `c58fdd0`, `63644ae`, `5e7c123`: option spelled `armeabi-v7a`, the workflow now maps `uname -m` to the matching directory (warns when the request differs), logs the patched flags with `od`, actions bumped to `checkout@v7` / `release-action@v1.21.0`, README updated.
- Verified: run `49598554292` green on `main`; log shows `Successfully disabled verification` and `vbmeta header flags: 00 00 00 03`; released file differs from the input in exactly one byte (offset 123, `00` → `03`). Test releases were deleted.
- **Safety finding:** the `vbmeta.img` uploaded in commit `12a7818` is not from the vivo. It is an AVB 1.0 image signed by Samsung (`SignVer202` trailer, `SM-A137F_MEA_MEA_MKEY0`, `SRPVD04A012`), i.e. a Galaxy A13 `vbmeta.img`. Flashing it on the V2440 would brick the phone; per `AGENTS.md` nothing was flashed.
