# HANDOFF.md — viOS Project State
*Last updated: 12/4/2026, 12:29:51 PM local time*

---

## 1. Project Goal & Device Specifications
- **Goal:** Port Apple's iOS to run on an Android phone as a phone-native, launchable environment.
- **Target Device:** vivo V50 Lite 5G (`V2440`, codename `V2440`)
- **SoC:** MediaTek Dimensity 6300 (`MT6835T`) — 2× Cortex-A76 @ 2.4 GHz + 6× Cortex-A55 @ 2.0 GHz
- **GPU:** Mali-G57 MC2 (Valhall v9)
- **RAM / Storage:** 8-12 GB / UFS 2.2
- **Display:** 6.77" 1080×2392 120Hz OLED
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
- **Device Root:** DFRoot + KazeSU grants functional `su` (`uid=0(root)`).
- **Persistent Data Directory:** Created `/data/iOS_data` on device (mode `0777`).
- **DRM Node:** `/dev/dri/card0` exists (`14000000.dispsys_config`), mapped to display system.
- **GPU Node:** `/dev/mali0` exists (Mali closed driver node).
- **Open-source Mali Driver Status:**
  - Panfrost supports OpenGL ES 3.1 / GL 3.1 on Mali-G57 (Valhall v9).
  - PanVK (Vulkan) is **NOT conformant** on Valhall v9 (G57). Metal-over-Vulkan is NOT viable on this GPU.
  - Panfrost kernel driver (`panfrost.ko`) is not loaded on stock kernel; needs to be loaded via module or GLES fallback used.
- **Qualcomm Non-Portability:**
  - `OneiOS` (`akshaynexus/OneiOS`) is heavily tied to Qualcomm/Adreno (`drm2kgsl`, `/dev/kgsl-3d0`). Cannot be used as a direct base without full bridge rewrite.
- **MediaTek Tracker Prior Art:**
  - Lenovo Xiaoxin Pad 12.1 2025 (`MT6835` / Mali-G57) tracked in `UniXNU` family (`LittleStar-OuO/UniXNU-tb365fc`).

### Unverified / Pending Research
- Whether stock vendor kernel accepts loading `panfrost.ko` as a module via KernelSU.
- exact display timings and touch IC (Goodix/FocalTech/Novatek).

---

## 5. Important Decisions & Reasoning
1. **Hosted XNU over Native Boot:** Selected because bootloader MUST remain locked. Native UEFI/bootloader hacks are impossible without unlocking.
2. **OpenGL ES 3.1 over Vulkan/Metal:** Selected because Mali-G57 (v9) lacks conformant Vulkan in PanVK. CoreAnimation will compose via GLES 3.1.
3. **Dedicated Data Folder (`/data/iOS_data`):** Holds `ios.img` loop mount to avoid repartitioning stock Android storage.

---

## 6. Implemented Features & Changed Files
- Repository initialized at `E:\ViOS`.
- Created `CLAUDE.md`, `AGENTS.md`, `.gitignore`, `.claude/skills/iosonand-tracker/SKILL.md`.
- Created `/data/iOS_data` on phone via root.
- Integrated GitHub CLI & authenticated with iOSOnAnd Tracker (`https://hackios.appaiproxy.com`).
- Configured living handoff hooks in `.claude/settings.local.json`.

---

## 7. Build and Test Results
- `adb shell "su -c id"` → `uid=0(root) context=u:r:ksu:s0` (PASS)
- `mkdir -p /data/iOS_data` → Directory created with `0777` permissions (PASS)
- Tracker login → `saved_to: C:\Users\hamza\.config\iosonand\tokens.json` (PASS)

---

## 8. Current Progress & Incomplete Work
- Phase 1 (Board config & Panfrost probe) in progress.
- Device registration on tracker (`hamza/vios-mtk` → `vivo-v50-lite-5g`) pending tracker rate limit / first commit push.

---

## 9. Next Concrete Steps
1. Push initial repo commit to GitHub (`hamza/vios-mtk`).
2. Complete tracker registration via CLI (`node cli.mjs repo-add`).
3. Test loading a Panfrost kmod or inspect stock DRM nodes for GLES pass-through.
4. Begin Phase 2: DRM/KMS framebuffer takeover and `evdev` touch mapping.

---

## 10. Important Restrictions Reminder
- **LOCKED BOOTLOADER:** Do not unlock or attempt bootloader-level flashing.
- **PERMISSIONS:** Ask for approval before making external downloads, deletions, or device modifications.
