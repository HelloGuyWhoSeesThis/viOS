# HANDOFF.md — viOS Project State
*Last updated: 12/10/2026, 1:12:00 PM local time*

---

## 1. Project Goal & Device Specifications
- **Goal:** Port Apple's iOS to run on an Android phone as a phone-native, launchable environment.
- **Target Device:** vivo V50 Lite 5G (`V2440`, codename `V2440`)
- **SoC:** MediaTek Dimensity 6300 (`MT6835T`) — 2× Cortex-A76 @ 2.4 GHz + 6× Cortex-A55 @ 2.0 GHz
- **GPU:** Mali-G57 MC2 (Valhall v9)
- **RAM / Storage:** 8-12 GB / UFS 2.2
- **Display:** 6.77" 1080×2392 120Hz OLED (panel: `pd2435,tm,nt37703a,vdo`)
- **Android OS:** Android 16 (API 36), kernel 5.15.197, SELinux Enforcing, AVB green
- **Root Setup:** DFRoot + KazeSU (KernelSU-based) — verified working (`uid=0 context=u:r:ksu:s0`)

---

## 2. Hard Requirements & Constraints
- **LOCKED BOOTLOADER IS NON-NEGOTIABLE:**
  - Bootloader MUST remain locked (`ro.boot.flash.locked=1`).
  - No custom recovery, no repartitioning, no flashing stock partitions.
  - No native boot/fastboot approaches that require bootloader unlocking.
- **PHONE-NATIVE LAUNCHING:**
  - Must be launchable via a dedicated Android App (Kotlin UI + Rust privileged daemon under KazeSU).
  - One-tap Start / Stop / Return to Android.
  - Persistent iOS data preserved across sessions.
- **PERMISSIONS & APPROVALS:**
  - Ask before external downloads, file deletions, reboots, or out-of-scope operations.
  - Keep all files inside `E:\ViOS`.

---

## 3. Current Architecture: Hosted XNU + GLES 3.1
```
┌─────────────────────────────────────────────────────────────┐
│                    Android App (Kotlin)                     │
│   • One-tap Start/Stop/Return  • Progress/Logs  • IPC      │
└──────────────────────────┬──────────────────────────────────┘
                           │ IPC
┌──────────────────────────▼──────────────────────────────────┐
│              Privileged Root Daemon (Rust)                  │
│   • Manages xnuhost lifecycle  • Mounts /data/iOS_data/ios.img│
│   • Managed under KazeSU (KernelSU)                         │
└──────────────────────────┬──────────────────────────────────┘
                           │
┌──────────────────────────▼──────────────────────────────────┐
│                   xnuhost (Rust, adapted)                   │
│   • XNU kernel as Linux userspace process                   │
│   • xh-core: syscall trapping, AArch64 page tables          │
│   • xnuloader: loads prelinked iOS Mach-O image             │
│   • onebridges MediaTek backends:                           │
│      - Display/GPU: DRM/KMS + Panfrost GLES 3.1 composition │
│      - Video: MediaCodec HEVC/H264 (VideoToolbox bridge)    │
│      - Audio: AAudio                                        │
│      - Input: evdev touch → IOHID                           │
└─────────────────────────────────────────────────────────────┘
```

---

## 4. Verified Hardware & Compatibility Findings

### Verified Facts
- **Android vendor GLES:** `gles-test` on V2440 verified **OpenGL ES renderer `ARM Mali-G57 MC2`**, runtime **OpenGL ES 3.2 v1.r38p1**, GLES 3.1 shader compilation/linking, triangle rendering, and `glReadPixels` readback. Center RGBA `[131, 58, 66, 255]` vs background `[26, 26, 26, 255]`. This is **not** Panfrost, iOS, Metal, or CoreAnimation proof. See `docs/gles-test-v2440.md`.
- **Device Root:** DFRoot + KazeSU grants functional `su` (`uid=0(root)`).
- **Persistent Data Directory:** Created `/data/iOS_data` on device (mode `0777`).
- **DRM Node:** `/dev/dri/card0` exists (`14000000.dispsys_config`), mapped to display system.
- **GPU Node:** `/dev/mali0` exists (Mali closed driver node, `mali_kbase_mt6835` module loaded).
- **Display Controller:** MediaTek MMSYS (`mediatek,mt6835-mmsys`), base `0x14000000`, status `okay`.
- **DSI Panel:** `pd2435,tm,nt37703a,vdo` at DSI@14017000 panel1@0, 1080×2392.
- **Touch Controller:** `vivo_ts` (virtual input device, event4) + `goodix_sidefp` / `goodix_udfp` / `focaltech_sidefp` in DT (in-display fingerprint + touch).
- **Open-source Mali Driver Status:**
  - Panfrost supports OpenGL ES 3.1 / GL 3.1 on Mali-G57 (Valhall v9).
  - PanVK (Vulkan) is **NOT conformant** on Valhall v9 (G57). Metal-over-Vulkan is NOT viable.
  - Panfrost kernel driver (`panfrost.ko`) **NOT present** in stock vendor kernel modules. Only `mali_kbase_mt6835` (closed Mali) is loaded.
- **Qualcomm Non-Portability:**
  - `OneiOS` (`akshaynexus/OneiOS`) is heavily tied to Qualcomm/Adreno (`drm2kgsl`, `/dev/kgsl-3d0`). Cannot be used as a direct base without full bridge rewrite.
- **MediaTek Tracker Prior Art:**
  - Lenovo Xiaoxin Pad 12.1 2025 (`MT6835` / Mali-G57) tracked in `UniXNU` family (`LittleStar-OuO/UniXNU-tb365fc`).

### Unverified / Pending Research
- Whether a mainline Panfrost `.ko` can be built for kernel 5.15.197 and loaded via KernelSU.
- exact display timings (need panel driver source or EDID).
- Whether `vivo_ts` (event4) is the primary touch device or just a wrapper.

---

## 5. Important Decisions & Reasoning
1. **Hosted XNU over Native Boot:** Selected because bootloader MUST remain locked. Native UEFI/bootloader hacks are impossible without unlocking.
2. **OpenGL ES 3.1 over Vulkan/Metal:** Selected because Mali-G57 (v9) lacks conformant Vulkan in PanVK. CoreAnimation will compose via GLES 3.1.
3. **Dedicated Data Folder (`/data/iOS_data`):** Holds `ios.img` loop mount to avoid repartitioning stock Android storage.
4. **Display Bridge Strategy:** Use MediaTek MMSYS DRM/KMS (`/dev/dri/card0`) for framebuffer control; Panfrost render node if/when module is available; fallback to software rendering via `mesa` `llvmpipe` initially.

---

## 6. Implemented Features & Changed Files
- Repository initialized at `E:\ViOS` and pushed to `https://github.com/hamzaphone34861-ship-it/viOS` (private). **Renamed 2026-12-12 for privacy (the old account name contained the user's real name/email): the canonical URL is now `https://github.com/HelloGuyWhoSeesThis/viOS`; the old URL redirects.**
- Tracker registered: `vivo-v50-lite-5g` with lineage to `LittleStar-OuO/UniXNU-tb365fc`, GPU area `in-progress`. **2026-12-12:** tracker account `github_login` now `HelloGuyWhoSeesThis`; repo tracked as fork 797 with the new name/URL, pre-rename fork 778 is a duplicate awaiting an admin delete (see `docs/tracker-rename-2026-12-12.md`).
- Created `CLAUDE.md`, `AGENTS.md`, `.gitignore`, `.claude/skills/iosonand-tracker/SKILL.md`.
- Created `/data/iOS_data` on phone via root.
- Integrated GitHub CLI & authenticated with iOSOnAnd Tracker (`https://hackios.appaiproxy.com`).
- Configured living handoff hooks in `.claude/settings.local.json`.

---

## 7. Build and Test Results
- `adb shell "su -c id"` → `uid=0(root) context=u:r:ksu:s0` (PASS)
- `mkdir -p /data/iOS_data` → Directory created with `0777` permissions (PASS)
- Tracker login → `saved_to: C:\Users\hamza\.config\iosonand\tokens.json` (PASS)
- GPU module check: `mali_kbase_mt6835` loaded (closed), `panfrost` not present (EXPECTED)
- Display DT: `mediatek,mt6835-mmsys` at `0x14000000`, DSI panel `pd2435,tm,nt37703a,vdo` (VERIFIED)
- Touch DT: `goodix_sidefp`, `goodix_udfp`, `focaltech_sidefp` + virtual `vivo_ts` (event4) (VERIFIED)
- `gles-test` CI + phone run on V2440: `display-test`, `diag`, `gles-test` CI builds; Android vendor Mali GLES render + `glReadPixels` readback PASS; no iOS/GPU-compositing claim.

---

## 8. Current Progress & Incomplete Work
- **Phase 1 (Board config & hardware probe):** COMPLETE
- **Phase 2 (Display + touch bridge):** NEXT — DRM/KMS framebuffer takeover, evdev → IOHID
- **Phase 3 (Storage / iOS rootfs):** PENDING
- **Phase 4 (GPU bridge — Panfrost GLES 3.1):** PENDING (requires Panfrost kmod build)
- **Phase 5 (MediaCodec / VideoToolbox):** PENDING
- **Phase 6 (Audio, sensors, network):** PENDING
- **Phase 7 (Android launcher app + daemon):** PENDING
- **Phase 8 (Polish):** PENDING

---

## 9. Next Concrete Steps
1. **Phase 2a:** Write minimal DRM/KMS framebuffer client (Rust) to test taking control of `/dev/dri/card0` and drawing a test pattern.
2. **Phase 2b:** Map `vivo_ts` (event4) evdev events to IOHID format for XNU.
3. **Phase 2c:** Attempt building Panfrost kernel module for 5.15.197 (from mainline) and test loading via KernelSU.
4. Begin `xnuhost` integration using OneiOS `xh-core` + `xnuloader` crates (MIT, importable as git deps).

---

## 10. Important Restrictions Reminder
- **LOCKED BOOTLOADER:** Do not unlock or attempt bootloader-level flashing.
- **PERMISSIONS:** Ask for approval before making external downloads, deletions, or device modifications.

---

## 11. Side Repo — `HelloGuyWhoSeesThis/vbmeta-action-patcher` (2026-12-15)
- Not part of viOS and not needed by the hosted-XNU plan; it only produces a vbmeta image with the AVB flags `0x03` (disable-verity + disable-verification) and does **not** re-sign it.
- Failing run `49596566548` ("Patch VBMeta", attempt with `ARCHITECTURE=armaebi-v7a`): the input option was misspelled while the directory is `armeabi-v7a`, so `chmod` hit `No such file or directory`. Even with the right name, an ARM binary cannot execute on an `ubuntu-latest` x86_64 runner.
- Fixed in commits `4294439`, `c58fdd0`, `63644ae`, `5e7c123`: option spelled `armeabi-v7a`, the workflow now maps `uname -m` to the matching directory (warns when the request differs), logs the patched flags with `od`, actions bumped to `checkout@v7` / `release-action@v1.21.0`, README updated.
- Verified: run `49598554292` green on `main`; log shows `Successfully disabled verification` and `vbmeta header flags: 00 00 00 03`; released file differs from the input in exactly one byte (offset 123, `00` → `03`). Test releases were deleted.
- **Safety finding:** the `vbmeta.img` uploaded in commit `12a7818` is not from the vivo. It is an AVB 1.0 image signed by Samsung (`SignVer202` trailer, `SM-A137F_MEA_MEA_MKEY0`, `SRPVD04A012`), i.e. a Galaxy A13 `vbmeta.img`. Flashing it on the V2440 would brick the phone; per `AGENTS.md` nothing was flashed.
