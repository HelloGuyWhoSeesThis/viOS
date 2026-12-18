# HANDOFF2 — ViOS: iOS on vivo V50 Lite 5G (V2440)

**Snapshot date:** Friday, 2026-12-11  
**Repository:** `E:\ViOS`, branch `master`, remote `https://github.com/HelloGuyWhoSeesThis/viOS.git`  
**Snapshot `HEAD`:** `7cdecd383ee22b98782072e491662da9c333707f` (`7cdecd3`)  
**Post-snapshot edits (2026-12-12):** the GitHub account/repo was renamed to `HelloGuyWhoSeesThis/viOS` for privacy (the old account name contained the user's real name/email; the old URL still redirects, gist URLs resolve under both names); the user's safety rule was added; remote `origin` now points at the new URL. No code or evidence content changed.
**Post-snapshot addendum (2026-12-18):** later work — tracker updates, fork state, local Rust, OneiOS fork host row + `xnuhost` gate CI, and milestone A1 (Kotlin launcher + Rust `viosd` stub installed and verified on the V2440) — is recorded in the **Addendum** at the end of this file and in `HANDOFF.md`. Sections below remain the 2026-12-11 snapshot; where they say `app/` is empty, no daemon exists, no `Cargo.lock`, no tracker prefs, or no local Rust, the Addendum supersedes them. The safety rule (brick/data-loss → do not do it; persistence test; ask for explicit yes) is unchanged and highest priority.
**Source:** current conversation, repo contents, committed `HANDOFF.md`, `CLAUDE.md`, `AGENTS.md`, source, generated test evidence, GitHub CI output, phone output, tracker output, and cited public sources.  
**Accuracy rule:** **verified** means directly observed in repo, phone output, CI, or tracker; **repo-recorded** means `HANDOFF.md`/project docs claim it but it was not independently rechecked in every test; **research** means checked against external docs/source; **assumption** means planned inference, not proof; **unfinished** means not implemented or not tested. **Nothing below invents iOS success.**

---

## 0. Executive summary

The project, called **ViOS** in repo docs, aims to run **Apple iOS on an Android phone**, specifically a **vivo V50 Lite 5G V2440**, **without unlocking or flashing the locked bootloader**. The user rejected approaches requiring an unlocked bootloader or flashing. The selected architecture is **hosted XNU (`xnuhost`) + iOS userland on Android’s stock Linux kernel**, nothing flashed, **Android returns after session/restart**, launched from a phone-native Android app with temporary **DFRoot + KazeSU/KernelSU** root.

**Important honest status:**

- **No iOS has booted.**
- **No XNU image/rootfs has been built or launched.**
- **No XNUhost V2440/MT6835/Mali-G57 port exists.**
- No iOS CoreAnimation, Metal, Panfrost, GPU-compositing, touch, audio, Wi-Fi, storage, modem, camera, persistence, or app integration is proven.
- **Step 1 is complete:** `gles-test` source cleaned + CI; on-device **Android host** Mali-G57 render + readback verified.
- **Step 2 is implemented separately, not replacing `diag`:** `diag-readonly`, documented read-only DRM probe + CI. On-device test on V2440 reached phone but **`/dev/dri/card0` open failed `EACCES` errno=13**; no root; no DRM resources read. **No display modeset.**
- **Current `diag` and `display-test` are not safe replacements.** `diag` has unreliable ioctls; `display-test` currently attempts KMS modeset/page flip and has incomplete/incorrect DRM setup. **Do not run it casually.**
- **Current `diag-readonly` is safe by construction:** read-only queries only; no CRTC write, framebuffer creation, page flip, property write, buffer creation/destruction, master acquisition, flashing, reboot, or modeset. **It cannot normally brick just because an ioctl returns an error.**
- Original `diag`, `display-test`, `gles-test`, `HANDOFF.md`, `CLAUDE.md`, `AGENTS.md`, and all pre-existing files were **not replaced**. Step 2 added separate `diag-readonly`.
- GitHub repo + iOSOnAnd tracker were updated. **No image/video uploaded.** No vendor files, Apple IPSW, kernelcache, firmware, serial, account, location, key, or personal data added.
- Before creating `HANDOFF2.md`, only `.transcript-backups/`, `Platform-Tools/`, `artifacts/` were untracked; preserve them. `HANDOFF2.md` was created as a new file; no existing file was modified when it was created.
- **Next:** reactivate DFRoot + KazeSU, grant Shell/root, verify `su`, run **only** `diag-readonly`, save sanitized output, push + track. **No display modeset. No replacement. No flashing.**

---

## 1. User goals and explicit requirements

### Goal

Port **Apple’s iOS** to run on the connected Android phone as a **phone-native, launchable environment**, not emulation in an app and not a custom ROM requiring flashing.

### Hard user constraints

- **New rule (2026-12-12, highest priority): if anything has a chance of bricking the phone or losing data, do not do it.** "Chance" is enough to stop. Assume non-zero risk unless a read-only, unprivileged, reversible test proves otherwise. Ask and wait for an explicit yes when any risk exists. **Persistence test (user's own wording): if an action leaves nothing behind after a reboot, it is allowed — but ask first.** Anything that survives a reboot (partition/NVRAM writes, flashed images, installed system apps, lasting `/data` changes) counts as a brick/data-loss risk and needs an explicit yes. This rule is also recorded at the top of `AGENTS.md`.
- Target phone connected over ADB.
- **Bootloader MUST remain locked.**
- No unlocking.
- No `fastboot flash`, `fastboot boot`, Odin, `mtkclient`, custom recovery, `adb remount`, repartitioning, or flashing stock/custom partitions.
- No flashing `boot`, `init_boot`, `vendor_boot`, `boot_a`, `boot_b`, `userdata`, `system`, `vendor`, `xnusys`, `lk`, `lk2`, `nvram`, `nvdata`, `nvcfg`, `persist`, `protect1`, `protect2`, `dtbo`, `vbmeta`, etc.
- **No hard-to-undo or out-of-scope operations without explicit approval.** Ask before external downloads, deletions, reboots, replacing working components, image/video upload, anything wiping/flashing.
- **Keep all project work in `E:\ViOS`.** Do not leak keys, vendor files, private data. Temporary phone test binaries go only to `/data/local/tmp`, not protected partitions.
- **Locked-bootloader route only.** Since Open Mapple needs unlocked bootloader, it was rejected.
- **Phone-native app required:** Kotlin Android UI + separated privileged **Rust** daemon under KazeSU/KernelSU.
- **One-tap Start / Stop / Return to Android.**
- **Progress + logs.**
- **Crash recovery + safe return.**
- **Persistent iOS data across sessions**, stored in `/data` without repartitioning; `/data/iOS_data` created; intended `ios.img`, but **`ios.img` not yet created**.
- **Whenever possible, ask iOSOnAnd + GitHub repo to be kept updated.** User later said “just keep updating the iOSOnAnd tracker and the GitHub repo.”
- Tracker: **`https://hackios.appaiproxy.com/device/vivo-v50-lite-5g`**.
- GitHub: **`https://github.com/HelloGuyWhoSeesThis/viOS`**.
- User can switch between **Claude (freeLLMAPI)** / other agents; this file must preserve context because context windows fill. `CLAUDE.md` says read `HANDOFF.md`; this `HANDOFF2.md` is the additional full handoff; it was created without modifying existing files, then edited only for the 2026-12-12 safety rule and repo rename.
- Language/crate rules in `AGENTS.md`; see §13.

### Conversation corrections / clarifications from user

1. Original iOS porting research.
2. Device plugged into ADB; ADB location **`E:\Control center stuff\platform-tools`**; ask user first, then read `ro.product.model`, `ro.product.device`, `ro.soc.model`.
3. iOSOnAnd tracker research + plan + start; repo scaffolding.
4. User rejected **Open Mapple** because it requires an **unlocked bootloader**.
5. User had seen **iOS on Samsung Galaxy S24 Ultra locked bootloader**, perhaps **XNUhost**; confirmed this is **OneiOS `xnuhost`, not Open Mapple**. **S24 Ultra SM-S928B / SM8650 / Adreno 750 + KernelSU** proof does **not** port to V2440 / MT6835 / Mali-G57.
6. `xnuhost` distinction: iOS runs on **native AArch64 XNU as a userspace process on Android/Linux**, not software CPU emulation; not custom ROM; not native EL1; not replacing Linux; **Android is stripped down, not necessarily full Android + iOS simultaneously**. In-place return restarts `zygote`; full restart returns Android.
7. User has **temporary root**, project **DFRoot**; root does **not** equal unlocked bootloader. **DFRoot + KazeSU** `su`, not persistent system modification.
8. `fastboot boot` **does not flash**, but **still requires unlocked bootloader for custom images**; it boots once from RAM. It is not `fastboot flash`; it doesn’t install iOS. **Open Mapple MediaTek uses `fastboot flash`, recovery, erasing**; Open Mapple Qualcomm `fastboot boot boot-xnu.img`, but needs unlocked and isn’t this chip; Open Mapple Qualcomm `sweet`/`sunfish` build-only.
9. **“Permanent id”** inquiry: no Open Mapple permanent-ID requirement found. Separate concepts: unique chip ID, APFS Data UUID, `STOCK_BOOT`, `KGSL`, etc.; locked bootloader cannot be bypassed with permanent ID.
10. `DONT REPLACE IT IF IT DOSENT WORK MY PHONE WILL "BRICK"`; clarified **replace loaded in memory, not straight up replace source**. Final safe interpretation: test a **separate temporary `diag-readonly`**, keep original `diag`. No in-place source replacement.
11. **Step 2** explicitly means replace unreliable `diag` **with documented read-only DRM probing + accurate errno**, test on V2440, **no display modeset**; user clarified test a replacement **without straight-up replacing current `diag`.**
12. ChatGPT (in connected Edge via Browse, not Chrome) used as **advisory only**; its output was checked against repo + official docs. It hallucinated in places; independently corrected. Example: **successful CI compile ≠ reproducible**, **PanVK G57 claims corrected**, **Panfrost GLES vs Vulkan corrected**, **`xnuhost` ≠ full Android**. We installed **Browse**, not Chrome; connected browser is Edge; no repo impact.

---

## 2. iOS porting approach

### Chosen locked-bootloader model: OneiOS-style `xnuhost`

**Not** native boot. **Not** Open Mapple. **Not** `fastboot`. **Nothing flashed.**

- Android remains installed.
- Stock Android **Linux kernel keeps running**.
- Android **partitions remain untouched**.
- Bootloader remains **locked**.
- Requires **rooted Android for current session**, temporary root acceptable on supported hardware; `DFRoot + KazeSU` intended.
- **`xnuhost`** runs source-built **XNU** as an **ordinary Linux process**.
- iOS user processes are Linux processes whose **syscalls/faults are trapped** and handed to XNU.
- `xnuhost` emulates AArch64 interrupt controller, timer, privileged registers, memory checks; loads XNU `kernel.kc`; constructs Apple device tree + boot args; runs vCPUs as host threads; serves virtio devices; checks image integrity; runs iOS tasks.
- `xnuloader` loads XNU / Mach-O / `kernel.kc`, Apple device tree, boot args, machine layout.
- `xh-core` / `xnuhost-abi` / `onebridges` provide MMIO, virtio-mmio, AArch64 trap decode, evdev, logging/fd/sysfs, hostcall ABI, bridges.
- **`CONFIG_XNU_HOSTED=y`** hosted XNU, e.g. `kernel/build-hosted.sh`, `oneios_hosted_defconfig`, `kernel.kc`, `xnuhost`; not native-EL1 VM.
- **`vm-backend=xnuhost`.** `vm-backend=kvm` / `gunyah`, native-EL1 XNU VM + Project Treble, requires `/dev/kvm` or `/dev/gunyah`, unsigned VM permission, usually unlocked/permissive hosts; **not our locked V2440 route**.
- **`hw-backend=auto`** would need testing; `samsung` is not assumed for vivo; `treble` possible only if supported; no working V2440 backend yet.
- **Stock vendor half** generally remains: kernel modules, vendor HALs, `surfaceflinger`, composer, `audioserver`, `cameraserver`, etc.
- **`zygote`** stopped; **`system_server`** stopped; Android apps stopped; `xnuhost` + `oneios-display` run in iOS session. `system_server`’s Android framework isn’t necessarily “barebone Linux at same time as iOS”; it’s **nested XNU on stripped Linux**.
- **`session-mode=hosted`** default; optional `takeover` on supported OneiOS phones, not known for V2440. `takeover` doesn’t change that Linux is underneath.
- **Safe return:** Volume Up + Volume Down chord, `SIGKILL`, `xnuhost` exiting, `xnuhost` never grabs side keys exclusively, restarts `zygote`, restores display/audio/USB; `Power + Volume Down` forced restart backstop. `xnuhost` **doesn’t** `reboot(2)`, doesn’t write `/sys/power`, doesn’t flash. Full restart boots Android; session must be restarted; root must be re-acquired after reboot; in-memory `DFRoot` doesn’t survive reboot. **Some `/data` changes can persist even when session ends;** boot verified-boot protected partitions aren’t changed.
- **Nothing persistent is flashed;** iOS image + Data directory can persist in `/data`, if created. Intended `/data/iOS_data/ios.img`. **Only `/data/iOS_data`, mode 0777, was created; no `ios.img`, no persistence test.**
- **iOS version/image source:** Apple’s iOS can’t be supplied from repo; user-owned Apple restore/IPSW pieces must be fetched per legal permission, verified hashes, built into OneiOS-format image; no Apple files in git/release. **No image built.**
- **Unsupported hardware** means a real port is needed: V2440 host profile, XNU MT6835 patches, ARM64 board facts, memory map, interrupts/timer/PSCI, display + DSI/panel, touch/evdev, storage, UFS, GPU (Mali-G57 + Panfrost or vendor GLES), audio, Wi-Fi, Bluetooth, modem not necessarily required, sensors, camera, firmware. Firmware can be read off user’s phone for personal builds but **not committed**.

### What was rejected

#### Open Mapple

- `open-mapple/manifest`, `main`; MediaTek native XNU; `mtkloader`; GLES/Metal on Mali through Panfrost; `mapple_gpu_mali`; `xnu_kernel_mediatek_common`, `xnu_kernel_mediatek_mt6781`, `xnu_device_realme_spaced`, etc.
- **Requires unlocked bootloader.**
- MediaTek realme 8i install requires TWRP/OrangeFox; `fastboot flash userdata out/root.img`; recovery zip/`adb sideload`; `fastboot flash boot` to restore; installs `mtkloader`; **erases Android data**; **`SplitBoot` needs `xnusys`, still erases**; persistent, not `xnuhost`.
- Not MT6835; closest Open Mapple reference **realme 8i MT6781 + Mali-G57 MC2**; other tracker MT6835 `UniXNU-tb365fc` isn’t Open Mapple and GPU planned.
- User rejected this. **Do not silently revert to Open Mapple.**

#### Native XNU / custom ROM / `fastboot` / `flash`

- **HackiOS** (`hakios-xnu-kernel`, `oosexgang/hakios-xnu-kernel`): native XNU; `fastboot boot` Mu-Silicium UEFI + EFI loader; iOS from RAM; **nothing flashed**; but **unlocked + supported Mu-Silicium + different chip**; not V2440.
- **Open Mapple Qualcomm**: `STOCK_BOOT`, `boot-xnu.img`, `fastboot boot`, **nothing flashed to `boot`**, but **unlocked**, not MT6835, build-only.
- **HakiOS `xnu-kernel-mtk-helio`, `hakios-mt6768`**: `xnuhost`-related MediaTek `mtkloader`, starts XNU once + returns Android; `xnu-cycle.sh` can write `boot_a`; **unlocked + rooted**; MT6768/MT6781 etc, not MT6835. **“goes away after restart” doesn’t mean no unlocked bootloader.**
- **ios-sweet**, **Scion**, **UniXNU**, **OnePlus iOSPlus10**, etc. are **native XNU / UEFI / Mu-Silicium** ports; incompatible with locked V2440; not chosen. **UniXNU `tb365fc`** shares MT6835 research but needs UEFI/fastboot/flashing and XNU work; tracker base remains recorded but isn’t proof of our approach.
- **OneiOS S24 Ultra** confirms locked + temp root + `xnuhost` **on supported Samsung SM8650/Adreno**, not V2440.

### OneiOS `xnuhost` source pieces

- `akshaynexus/OneiOS`, `main`
- `runtime/xnuhost`, `runtime/loader`, `xnuhost`, `xnuhost-abi`, `xnuloader`, `xh-core`
- `onebridges`, `oneios-display`, `oneios-switches`, `oneencoder`, `onecamera`, `oneios-gunyah`, `drm2kgsl-sys`, `xnuhost` crates
- `oneios-image`, `oneios-imagebuild`, `oneios-tweaks`, `oneios-ios`, `oneios-prelink`, `oneios-kernel`, `oneios-package`, `oneios-phone`, `oneios-serve`, `oneios-json`, `oneios-conf`, `oneios-common`, `oneios-sym`, `oneios-ksym`, `oneios-log`, `oneios-ioslog`, `oneios-a64`, `oneios-tool`, etc.
- OneiOS S24 Ultra `gpu` stack `NativeAdrenoMetal -> metal2vulkan-rt -> Turnip -> virtio-gpu -> drm2kgsl -> /dev/kgsl-3d0 -> Adreno 750`; **Qualcomm-specific, not reusable unchanged on Mali-G57.**
- OneiOS `GLES`, Metal, `VideoToolbox`, `AppleVideoToolboxParavirtualizationDriver`, `MediaCodec`, `oneencoder`, HEVC/H.264, **white-widget / video-encode issue context**; no V2440 equivalent built.
- **Known iOSOnAnd GPU issue guidance:** white widgets/snapshots usually require hardware HEVC encoder + `AppleVideoToolboxParavirtualizationDriver`; iOS 27 tile session `ests`, `epti`, `etil`, `ecti`; black UI often failing Metal paths; GPU faults should recover + log; OOM risk; CPU widgets fallback. **Not applied to V2440.**

### Required V2440 porting layers (planned, not built)

1. **Board + memory:** verified CPU/GPU/SoC; RAM; UFS; panel; DSI timings; pinmux; PMIC; clocks; resets; GPIO; interrupts; IOMMU/SMMU; DMA reserved regions; CMA; contiguous memory; `memory` + `reserved-memory`; PSCI; `FDT`/ADT; board variant; firmware; vendor calibration; `nvram/nvdata/nvcfg/persist`; unique chip ID; APFS Data UUID. Never commit vendor data.
2. **XNU hosted machine:** `xnuhost` V2440 profile; XNU source pinned; kernel patch series; ARM64 host requirements; `kernel.kc`; image set; boot args; memory map; `xnuloader`.
3. **Display:** DRM/KMS `/dev/dri/card0`, MediaTek MMSYS `mt6835-mmsys`, DSI `pd2435,tm,nt37703a,vdo`; `1080x2392`, 120 Hz; connector `DSI`; encoder/CRTC; panel init + backlight + DSI timings; framebuffer format/pitch; safe query; test modeset only after explicit safe test + restore. Fallback software only if reached.
4. **Storage:** `/data/iOS_data`, loop image `ios.img`; APFS OS/Data/cryptex; read-only OS; persistent Data; verified hashes; no repartition.
5. **Touch + buttons:** `vivo_ts`; event `event4` in earlier dump, `event0`–`event7` present; map touch ranges to panel; releases; multitouch; `goodixfp`, `vivo_fp`, `vivo_ts_fp`, `goodix_sidefp`, `goodix_udfp`, `focaltech_sidefp`, `mtk-kpd`, `mtk-pmic-keys`; buttons; safe return chord must remain.
6. **GPU:** `/dev/mali0`, `mali_kbase_mt6835`, Mali-G57 MC2; **vendor GLES verified separately**; `GLES 3.1`; perhaps **Panfrost** if a compatible `panfrost.ko` can build + safe-load + render + restore on 5.15.197; **PanVK not conformant on G57**; **Metal** needs iOS-compatible Metal→Vulkan/GLES or native Mali Metal; **CoreAnimation** needs working GLES or other renderer; no GPU compositing proof. No `drm2kgsl`, `KGSL`, `/dev/kgsl-3d0`, Adreno assumptions.
7. **Audio:** `MT6377`, `mt6835-mt6377`, `mt6835mt6377`, `mt6377-temp`, `MT6363`, `MT6368`; `AAudio`; codec/amps/DMIC; routes; speakers; headset jack `mt6835-mt6377 Headset Jack`; no 3.5mm jack; no audio test.
8. **Wi-Fi + Bluetooth:** `CONSYS_MT6835`; `MT6631`; `CONSYS`; Wi-Fi 5; BT 5.4; vendor firmware read-only + hashed + **not committed**; `nl80211`; BT HCI; no test.
9. **Modem:** integrated MediaTek 3GPP R16 5G / 4G Cat-13 + 5G NR SA/NSA sub-6; **not an iOS baseband port**; no calls/SMS/mobile-data requirement assumed; no test.
10. **VideoToolbox / video encode:** `MediaCodec` HEVC/H.264; `oneencoder`; `AppleVideoToolboxParavirtualizationDriver`; hardware HEIC widget snapshot issue; no test.
11. **Sensors + peripherals:** accelerometer `icm42607_acc`; gyro `icm42607_gyro`; magnetometer `mxg4300`; `stk63731_als`; `algo-prox`; proximity; `goodixfp`; NFC `sn100`; charger `sc8960x`; `fusb304`; `max20328`; `aw36410`, `aw36411`, `aw36515`, `flashlights_aw3641e`, `flashlights_ocp8135b`, `ocp8135b`; battery; thermal. **Repo `HANDOFF` says `icm42607`, web research says `mxg4300`, `stk63731`; no iOS mapping.**
12. **Android app + daemon:** Kotlin; IPC; start/stop/return; logs; progress; crash recovery; safe kill; `DFRoot` `su`; `KazeSU`; staging; verification; persistent data. No `app` code yet; `app` directory empty.

---

## 3. Device findings

### Directly verified on connected phone in this conversation

- Phone connected over ADB; serial **omitted**; `adb devices` / `adb devices -l` shows `V2440`; no serial in repo/tracker.
- **`ro.product.model`:** `V2440`
- **`ro.product.device`:** `V2440`
- **`ro.soc.model`:** `MT6835`
- **`ro.product.brand`:** `vivo`
- **`ro.product.manufacturer`:** `vivo`
- **`ro.product.name`:** `V2440`
- **`ro.board.platform`:** `mt6835`
- **`ro.hardware`:** `mt6835`
- **`ro.soc.manufacturer`:** `MediaTek`
- **Fingerprint:** `vivo/V2440/V2440:16/BP2A.250605.031.A3_V000L1/compiler260909171735:user/release-keys`
- **Android:** `16`; SDK/API `36` per `HANDOFF` + external checks; Android `BP2A.250605.031.A3`; Funtouch/One UI not relevant; **no iOS**.
- **CPU `/proc/cpuinfo`:** 8 cores; processors `0–5` are Cortex-A55 (`CPU part 0xd05`, variant `0x2`); processors `6–7` are Cortex-A76 (`CPU part 0xd0b`, variant `0x4`); implementer `0x41`; ARM; revision `0`; features include `fp`, `asimd`, `aes`, `pmull`, `sha1`, `sha2`, `crc32`, `atomics`, `fphp`, `asimdhp`, `asimdrdm`, `lrcpc`, `dcpop`, `asimddp`. Cluster order differs from marketing listing but total is 2×A76 + 6×A55.
- **Memory `/proc/meminfo`:** `MemTotal` ≈ `11,909,512 kB` on tested unit; **~12 GB**, plus Android zram/swap; `HANDOFF` says 8–12 GB variants; not all variants verified.
- `/dev/dri/card0`, `/dev/mali0`, `/dev/input/event0–event7`, `/dev/input`.
- `/dev/dri/card0` `crw-rw---- system system`; `/dev/mali0` `crw-rw-rw- system graphics`.
- `/dev/dri/card0` cannot be opened `O_RDONLY` by `shell`; `EACCES errno=13`.
- `ro.hardware.egl=mali`.
- `ro.boot.flash.locked=1`, `ro.boot.verifiedbootstate=green`, AVB green per `HANDOFF`; **not independently rechecked in every test**; locked-bootloader requirement remains user-mandated regardless.
- `adb root` failed on production build: `adbd cannot run as root in production builds`.
- `adb shell su -c id` failed in current checks: `su: inaccessible or not found`; `/system/bin/su`, `/sbin/su`, `/vendor/bin/su`, checked KernelSU paths failed/inaccessible in my checks. `/data/adb/ksu/bin/su` `ls` permission denied, not conclusive.
- **Repo `HANDOFF` says DFRoot + KazeSU verified `uid=0(root)` / `u:r:ksu:s0`, but current session checks did not always have active `su`.** User says it is available; must re-activate + grant Shell permission; do not infer it works from `adb devices`.
- `/data/iOS_data`, mode `0777`, created per `HANDOFF`; no `ios.img`.
- `/proc/device-tree`, `/proc/device-tree/model`, `/proc/device-tree/touch*`, `/proc/device-tree/*` reads failed permission denied in checks. Hardware DT details in `HANDOFF` are repo-recorded, perhaps from previous rooted inspection; not rechecked in this session.
- **Touch details:** `vivo_ts`; earlier `getevent -p` output `vivo_ts` event `/dev/input/event4`, `INPUT_PROP_DIRECT`, `ABS_MT_*`, `ABS_MT_TRACKING_ID`, `ABS_MT_TOUCH_MAJOR`, `ABS_MT_WIDTH_MAJOR`, keys, max `ABS_X=10799`, `ABS_Y=23999`, `ABS_MT_POSITION_X=10799`, `ABS_MT_POSITION_Y=23999`, `ABS_MT_SLOT=9`, `ABS_MT_TRACKING_ID=65535`. Touch controller exact hardware name not verified from DT in current session. `vivo_ts_fp`, `vivo_fp`, `goodixfp`, `algo-prox`, `mtk-kpd`, `mtk-pmic-keys`, headset jack `mt6835-mt6377 Headset Jack`.
- **No phone flashing/wiping/rebooting in verified testing.** Temporary test binaries `/data/local/tmp/gles-test`, `/data/local/tmp/diag-readonly`, temporary CI artifacts only.

### Repo-recorded hardware + architecture

From `HANDOFF.md`, `CLAUDE.md`, `AGENTS.md`:

- **Phone:** vivo V50 Lite 5G V2440.
- **SoC:** MediaTek Dimensity 6300 / MT6835T; `MT6835`.
- **CPU:** 2× Cortex-A76 @2.4 GHz + 6× Cortex-A55 @2.0 GHz; 64-bit; ARMv8.2-A.
- **GPU:** Mali-G57 MC2, **Valhall v9** per repo; external Mesa docs call G57 Valhall v9 / Valhall 1st-gen; **not Metal-capable iOS proof.**
- **RAM/storage:** 8–12 GB; UFS 2.2; no repartition.
- **Display:** `6.77"`, `1080x2392`, 120 Hz, OLED/AMOLED; panel `pd2435,tm,nt37703a,vdo`; `DRM_MODE_CONNECTOR_DSI`; `/dev/dri/card0`; `MMSYS` `0x14000000`; `mediatek,mt6835-mmsys`; `DSI@14017000`; `panel1@0`; status `okay`. **Panel init + exact timings not verified.**
- **OS:** Android 16 API36; kernel **`5.15.197`** per repo `HANDOFF`; external device records show `5.15.178-android13-8…`, and `diag-readonly` can query runtime but didn’t. **Kernel version conflict unresolved.**
- **Root:** **DFRoot + KazeSU** KernelSU; **DFRoot `DirtyFrag`, CVE-2026-43284**; temporary root; `u:r:ksu:s0`; no unlocked bootloader; no persistent `/system`,`/vendor`,boot changes; `/data` changes can persist; reboot clears temporary root; note `DFRoot` has risks and vulnerable-kernel dependency; no extra risky experiments.
- **OS base:** `xnuhost` adapted from **OneiOS**; `xh-core`, `xnuloader`, `onebridges`, `xnuhost`, `xnuhost-abi`, `oneios-display`, `oneencoder`, etc.; **not** Open Mapple. Tracker `fork-of` **`LittleStar-OuO/UniXNU-tb365fc`** per previous tracker registration; **not** evidence Open Mapple.
- **Prior art:** `LittleStar-OuO/UniXNU-tb365fc`, MT6835 Lenovo `tb365fc`, `cava` board, `MT6631`, `BOE HX83122B`, Himax etc. **Those are reference repo facts for another phone, not V2440 hardware facts.** `UniXNU` `tb365fc` says no XNU built/booted; UEFI tested; GPU planned; `MsdcDxe` storage; no UFS in UEFI; etc. Not our port.
- **Rendering:** `DRM/KMS`; `Panfrost`; `GLES 3.1`; `llvmpipe`; `Metal` considered rejected if PanVK not viable; `MediaTek` `mali_kbase_mt6835`; **no `panfrost.ko`.** **Actual verified renderer on V2440 is Android vendor Mali GLES**, not Panfrost.
- **Media:** `MediaCodec`; `VideoToolbox`; `HEVC`; `H264`; `AAudio`. No test.
- **Other `CLAUDE` references:** `hakios-mt6768`, `xnu-kernel-mtk-helio`, `MT6768`, `MT6781`, `Mali-G52`, `MT6835`, etc.; **different hardware, not proof.**

### Research checked externally (not necessarily verified on V2440)

- **Catalog:** `vivo V50 Lite 5G`, model `V2440`, codename `V2440`; variants `V2450`, **JOVI V50 Lite 5G V2440B**; `V2440` models `V2440`,`V2450`. Marketing model `V50 Lite 5G`.
- **SoC marketing:** MediaTek **Dimensity 6300** (not Dimensity 6300 Apex confusion); MT6835/MT6835T/MT6835V/TZB; `MT6835V/ZA` belongs to Dimensity 6100+, not this phone; 6 nm TSMC; 64-bit.
- **CPU external:** 2×Cortex-A76 + 6×Cortex-A55; up to 2.4 + 2.0 GHz; ARMv8.2-A; L1/L2/L3 512 KB/1 MB/2 MB.
- **GPU external:** Mali-G57 MC2/MP2; 2 cores; 32 shaders/64 total; ~1072 MHz; OpenGL ES 3.1 + GL 3.1 + **Panfrost** conformant for G57; **OpenGL ES 3.2** runtime on V2440 verified separately; PanVK **not conformant** on G57; no Vulkan for G57 in current Mesa table; separate experimental `kbase` PanVK claims **not verified**. **Metal-over-Vulkan not viable per repo**.
- **RAM:** LPDDR4X, 2133 MHz, dual-channel; max ~12 GB; variants 8/12 GB.
- **Storage:** UFS 2.2; no SD; variants 128/256/512 GB; not relevant to iOS claim.
- **Display external:** `1080x2392`; `6.77"`; 120 Hz; 60/90/120; ~388 PPI; DCI-P3; punch-hole; peak ~1800 nits; AMOLED; stereo speakers; no 3.5mm.
- **Wi-Fi/Bluetooth external:** Wi-Fi 5 dual-band; BT 5.4 (SoC references 5.2); `CONSYS_MT6835`; `MT6631`; `MT6635`; `MT6631` GPS/BT/FM etc. **Which combo exactly fitted to V2440 not conclusively verified.**
- **Audio external:** `MT6377`; `MT6363`; `MT6368`; `mt6835mt6377`; `mt6835-mt6377`; speakers. **Amps not verified.**
- **Modem external:** 3GPP R16; 5G SA/NSA; 4G CA; 4G Cat-13; NR; sub-6; global bands; dual SIM + eSIM variants. No iOS modem.
- **Other external:** NFC `sn100`; `goodixfp`; sensors `icm42607`, `mxg4300`, `stk63731`, etc.; charging `sc8960x`; USB `fusb304`. 
- **Bootloader research:** vivo has no official unlock; community claims `fastboot bbk unlock_vivo`, `fastboot bbk vivo_bsp unlock_vivo`, `fastboot bbk lock_vivo`, EDL, `mtkclient`, Vivo Fastboot Tool, manufacturer approval; `fastboot oem unlock`, `fastboot flashing unlock`, `fastboot boot`, `fastboot flash`; risks brick, warranty, wipe. **None permitted; none verified; not use.** Samsung S24 recall uses **Odin**, not vivo.
- **Mu-Silicium:** no `MT6835`/V2440 port; MediaTek `MT6789`, not `MT6835`, references; no relevance to chosen `xnuhost`. 
- **Don’t confuse OneiOS `xnuhost` with** **OneOS** Android dual-boot app, **OneiOS `kvm/gunyah`** native VM, **QEMU** instruction translation, emulator, **Open Mapple**, **HackiOS**, **ios-sweet**, **Scion**, **UniXNU**, **OneiOS S24 Ultra**.

### Unknown / conflicts / unverified

- Exact panel vendor part beyond `pd2435,tm,nt37703a,vdo`; panel `NT37703A` inferred in name but init/timings not verified; `TM` panel vendor string not expanded.
- Exact touch controller chip; `vivo_ts` wrapper vs controller.
- Exact `CONSYS` Wi-Fi die part for V2440 (`MT6631` vs `MT6635` etc.).
- Exact audio amplifier(s); codec `MT6377` verified repo/strings but not full topology.
- Exact `RAM` size on tested unit seems ~12 GB but variants exist.
- Exact `RAM type`, storage capacity, board variant.
- Kernel `5.15.197` vs external `5.15.178` vs Android release kernel name; query `uname` didn’t complete in all checks.
- GPU architecture naming `Valhall v9` vs `Valhall 1st-gen`; no iOS effect.
- `SELinux enforcing`, AVB green, locked repo-recorded; not all rechecked.
- Active root in current shell vs repo `HANDOFF` “verified”; user says DFRoot available; reactivation needed.
- `Panfrost` availability/build/load; `panfrost.ko` absent currently.
- Whether any `DRM` read-only query returns data once root restored; currently `EACCES`.
- Whether `vivo_ts` reports actual 1080x2392 scaling correctly; currently raw ranges ~10800x24000, panel 1080x2392; mapping untested.
- Whether `diag-readonly` compiles on phone NDK but not phone hardware; CI compiled, phone run reached `EACCES`.
- Current `display-test`, `diag`, `gles-test`, `diag-readonly` artifacts; no replacement `diag-readonly` source in Rust; `diag-readonly.c` added.

---

## 4. Requirements, non-negotiables and safety rules

### Bootloader / flashing safety

- **Locked bootloader stays locked.**
- No `fastboot`, `fastboot boot`, `fastboot flash`, `fastboot reboot`, `fastboot flashing unlock`, `fastboot oem unlock`, `fastboot bbk …`, `fastboot getvar` changes, `fastboot reboot bootloader` unless explicitly needed read-only? **Currently no.**
- No `adb root` reliance; no `adb remount`.
- No Odin, Heimdall, `mtkclient`, `dfroot` writes to protected partitions, `EDL`, `BROM`, `mtk.py w`, recovery flashing, `TWRP`, `OrangeFox`, custom recovery.
- No partition backups/restore unless explicitly approved + safe recovery.
- No kernel `insmod`, `rmmod`, `modprobe`, `dfroot` extra modules unless explicitly tested + approved; `DFRoot` itself temporarily loads its `dfroot.ko` for root but we don’t modify it.
- No reboot unless asked.
- No DFRoot settings changes (`Start at Boot`, auto reroot, disable modules, etc.) without approval.
- No output that implies brick protection from flashing; **read-only diagnostic** can't normally brick, but no risky test needed.
- **Ask before anything that wipes or flashes.**
- **Ask before external downloads, deletions, reboots, replacing working components, out-of-scope operations.**
- **Don't `git checkout`/revert/replace** existing work; inspect first. **Only `HANDOFF2.md` created for this request.**
- No `git add` / commit / push unless explicitly requested; earlier requested repo updates were done. For this request **no new commit of `HANDOFF2`.**

### Display safety

- `diag-readonly` **no modeset.**
- Do not run current `display-test`; it attempts **`DRM_IOCTL_MODE_SETCRTC` + `PAGE_FLIP`, replace CRTC, add FB/dumb buffer, etc.**
- Before any future modeset test, explicitly ask user; **save original CRTC + connectors + framebuffer + mode; restore in `finally`; verify Android returns; don’t steal DRM master if Android owns it; no flashing.**
- Keep original `diag`. Test `diag-readonly`, then replace only after proof + explicit approval. “Replace in memory, not straight up replace it.”
- No screenshots/photos/video; no image/video upload. Tracker only text + public source; **always show exact file + caption and ask before any image/video upload**, even `auto`.

### Privacy / vendor-file / tracker rules

- No phone serial, IMEI, account, location, email beyond existing GitHub display name, real name, private screenshots, vendor partitions, firmware, IPSW, `kernelcache`, `kext`, Apple binaries, `kernel.kc`, `vendor` files, secrets, `TOKEN`, `TRACKER_TOKEN`, `TRACKER_PASSWORD`, `login --token`, `--password`, pasted token, `.env`, `cli.mjs` in repo. `cli.mjs` outside repo; verify SHA-256; don’t commit; don’t repeat key. 
- Source for tracker must be **public + stays true + pushed** commit/doc/gist/release/issue; not local path. If repo private, use sanitized **public** evidence (we created public Gists). No unproven `works`. Unproven `unknown`/`in-progress`. `fork-claim` not `reproduced`/`merged`. Only actual log/capture/pushed doc. Builds/host tests don’t mark `works`. 
- Ask before changing states set by hand by a maintainer `(maintainer, DATE)`, `(OneiOS maintainer, ...)`, `owner`; read before write; don’t overwrite stronger source. Current V2440 `gles` was our `in-progress`, not authoritative `works`.
- Tracker preference `~/.config/iosonand/agent-prefs.json`, per `OWNER/REPO slug`: `updates` `auto|ask|off`, `posts` `auto|ask|off`, `asked`; default `ask`; ask once. **No prefs file/entry found in this session; not invented.** User explicitly requested updates. Future agents must read prefs before writing; ask if no entry. `updates=off` list only; `ask` show exact command + details first. `auto` update automatically after **boot/release/best result**, not after mere build/refactor; report changes. `posts` controls progress/release posts; no `post-add` except Reddit links. 
- iOSOnAnd `status` areas include `boot`,`touch`,`wifi`,`gpu`,`metal`,`gles`,`audio`,`camera`,`thermal`,`battery`,`bluetooth`,`modem`,`video-encode`,`keyboard`,`sensors`,`haptics`,`brightness`,`stability`,`face-id`,`calls`,`sms`,`wallet`,`passcode`,`hotspot`,`mobile-data`,`return-to-oneui`,`ipc`,`kernel-mem`, etc. `return-to-oneui`, `ipc`, `kernel-mem` are OneiOS-specific; other phones 400. Our `gles` + `gpu` + `touch`, not `works`.
- Tracker `update` text-only can record progress if per `posts`; image/video needs per-file ask. 

### Project language + crate rules (`AGENTS.md`, from task §11)

1. **Popular crates.io first** for formats/protocols: `uefi`, `android-sparse`, `lzfse_rust`, `lzma-rs`, `flate2`, `zip`, `plist`, `simple_asn1`, `object`, `goblin`, `gimli`, `addr2line`, `macos-unifiedlogs`, `ureq`, `clap`, etc.
2. **OneiOS library crates** as Cargo **git deps**, MIT, pinned `rev`, e.g. `oneios-image = { git = "https://github.com/akshaynexus/OneiOS", rev = "<commit>" }`. Cargo discovers workspaces. 
   - **Host/phone Rust 1.95+:** `oneios-image`, `oneios-imagebuild`, `oneios-tweaks`, `oneios-ios`, `oneios-sym`, `oneios-ksym`, `oneios-log`, `oneios-ioslog`, `oneios-a64`, `oneios-prelink`, `oneios-kernel`, `oneios-phone`, `oneios-package`, `oneios-serve`, `oneios-conf`, `oneios-json`, `oneios-common`; plus `oneios-imagebuild`, etc.
   - **On-device Rust 1.85+:** `xh-core`, `xnuhost-abi`, `xnuloader`, `onebridges`, `onecamera`, `oneencoder`, `oneios-display`, `oneios-switches`, `xnuhost`, `oneios-gunyah`, `drm2kgsl-sys`.
3. **Existing CLIs:** `cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool`; `cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool`. `op10tool` includes `img2simg`, `simg2img`, `hfs-size`, `ipsw-get`, `uefi-unpack`, `uefi-portpatch`, `im4p`, `ctl`, `bootlog`, etc. `oneios-tool` exposes `sym`, `log`, `ioslog`, `image`, `remotezip`, `rangeserve`, `prelink`, `kernel`, `ios`, `a64`, `phone`, `app`, `cycle`, `package`, `serve`, `switches`, `conf`, `json`, etc. Check README; don’t reimplement. 
4. **Only write new code when no existing crate/tool covers it.** New **Rust** for boot tools, loaders, UEFI apps (`uefi` crate), host/flashing tools, daemons, services, driver logic behind thin C/C++ shim; same style; credit + license. **C/C++ only** for XNU itself, IOKit C++, patches to existing C/C++, vendor ABIs. **No Python on device or shipping**; Python only small dev scripts. 
5. **Android launcher:** Kotlin UI; privileged backend Rust. 
6. Keep licenses + credit every reused crate/repo. Check GPL/LGPL/APSL etc.; OneiOS own MIT + third-party; Open Mapple MIT + own licenses; `DFRoot` GPL-2.0; `mapple_splitboot` GPLv3; UniXNU mixed. **No copying proprietary Apple/vendor.**
7. **Note:** `diag-readonly` C test added for read-only diagnostic; language-rule wording says prefer Rust unless C can’t go. It is diagnostic scaffolding, not shipping XNU driver; repo already has Rust. Future agents should verify whether this should be ported to Rust or removed; **don’t claim it was required.**

---

## 5. Current repo architecture

### Project root + key files

- **`E:\ViOS`** workspace root; git repo; Windows.
- **`HANDOFF.md`** original living handoff; hooks `SessionStart`, `Stop`, `PreCompact`; `tools/handoff.mjs`; currently says Phase 1 complete, Phase 2 next, not full current Step 2 unless updated later. Read it. **Do not modify for this `HANDOFF2` request.**
- **`HANDOFF2.md`** this comprehensive snapshot.
- **`CLAUDE.md`** project context; corrected `Repo`, `Device slug`. **Architecture wording** `Hosted XNU + OpenGL ES 3.1 via Panfrost`, `xnuhost adapted from OneiOS`, `onebridges` `DRM/KMS`, `Panfrost`, `MediaCodec`, `AAudio`, `evdev`, `IIO`, `nl80211`; iOS rootfs; locked; DFRoot + KazeSU; Kotlin + Rust. **Actual verified renderer is Android vendor GLES, not yet Panfrost.** 
- **`AGENTS.md`** iOSOnAnd tracker + language/crate rules.
- **`.gitignore`** `.env`, `.env.*`, `cli.mjs`, `TRACKER_QUEUE.md`; tracker `.claude` `.gitignore` recommendations not fully merged. Build `target`, artifacts not necessarily ignored; preserve untracked. 
- **`.claude/skills/iosonand-tracker/SKILL.md`**, `.claude/settings.local.json`.
- **`.github/workflows/build-display-test.yml`** CI. 
- **`app`** empty.
- **`board`** empty.
- **`docs`** `gles-test-v2440.md`, `diag-readonly-v2440.md`, `diag-readonly-v2440` evidence; **`HANDOFF2` at root, not `docs`.**
- **`tools/handoff.mjs`.**
- **`runtime`** `display-test`, `gles-test`.
- **`Platform-Tools`** untracked inside repo, separate from actual ADB `E:\Control center stuff\platform-tools`. 
- **`artifacts`** untracked `diag`, `display-test`, plus other local outputs; preserve. 
- **`.transcript-backups`** untracked; preserve.
- `E:\Control center stuff\platform-tools\adb.exe`.
- **Remote** `origin` `HelloGuyWhoSeesThis/viOS`, branch `master`, pushed. Private per GitHub check; tracker sources use public Gists. 
- **CLI** `C:\Users\hamza\.local\share\iosonand\cli.mjs`, SHA-256 checked `3A9E6FA3…CBE4`, full CLI read; `TRACKER_URL`/`--url https://hackios.appaiproxy.com`; **not committed**. `cli.mjs` SHA must be rechecked if it changes. Node `v24.22.3`; Python not used. 
- **Phone staging** `/data/local/tmp`; test names `gles-test`, `diag-readonly`, `diag`; intended iOS `/data/iOS_data`. 
- **Repo `HANDOFF` says `Cargo.lock`, `app`, `board` etc.** only if verified; currently no Cargo workspace at `E:\ViOS`; separate `runtime` packages.

### `runtime/display-test`

- **`Cargo.toml`**: package `display-test`, bins `display-test` + `diag`, deps `libc`, `nix`, `thiserror`, release strip/LTO. 
- **`src/main.rs`** `DRM/KMS` test. Intended open `/dev/dri/card0`, find connected DSI, select `1080x2392`, create dumb `1080x2392` 32bpp, map, draw ARGB gradient, add FB, `SETCRTC`, `PAGE_FLIP`, save/restore, cleanup. **Currently not safe/read-only; source inspection found wrong ioctl/struct/resource/modeset issues.**
- **`src/diag.rs`** original diagnostic. Wrong/unsafe probing; **unchanged.**
- **`src/diag-readonly.c`** separate safe read-only diagnostic; added. 
- **`build.sh`**, `README`, `artifacts`.
- **CI artifacts** `display-test`, `diag`, `diag-readonly`. 
- **`docs`** `DRM` findings + GLES evidence. 

### `runtime/gles-test`

- **`Cargo.toml`** `gles-test`, `libc`, `libloading`, `thiserror`, `bitflags`, Android linker `aarch64-linux-android24-clang`, release strip/LTO. 
- **`src/main.rs`** single cleaned copy; EGL/GL types + constants + function pointers + `LoadedLib`. 
- **Android libs** `/vendor`, `/system` EGL/GLES; `libEGL.so`, `libGLESv2.so`; no hard `libmali.so`; renderer `Mali-G57`. 
- **Render test** pbuffer 64×64; `EGL_PBUFFER_BIT`; `EGL_SURFACE_TYPE`; `EGL_RENDERABLE_TYPE EGL_OPENGL_ES3_BIT`; `EGL_OPENGL_ES_API`; context **3.1**; pbuffer; `EGL_WIDTH`,`EGL_HEIGHT`; shaders `#version 310 es`; colored triangle; readback. 
- **Prints** `GLES Version`, `GLES Vendor`, `GLES Renderer`, shader/link; `glGetError`; readback. 
- **No local Cargo lock/toolchain**; CI generated any lock transiently but not committed. 
- **CI** `build-gles-test`, artifact `gles-test-aarch64-android`; currently `gles-test` source includes readback. 
- **Do not revert** `EGL_HEIGHT=0x3056`, `EGL_WIDTH=0x3057`, `EGL_*_SIZE` values without checking Khronos `drm`? **EGL not DRM:** `EGL_HEIGHT`, `EGL_WIDTH`, `EGL_RED_SIZE`, `EGL_GREEN_SIZE`, `EGL_BLUE_SIZE`, `EGL_ALPHA_SIZE`, `EGL_DEPTH_SIZE`, `EGL_STENCIL_SIZE`; `EGL_HEIGHT=0x3056`, `EGL_WIDTH=0x3057`, `EGL_RED_SIZE=0x3024`, `EGL_GREEN_SIZE=0x3023`, `EGL_BLUE_SIZE=0x3022`, `EGL_ALPHA_SIZE=0x3021`, `EGL_DEPTH_SIZE=0x3025`, `EGL_STENCIL_SIZE=0x3026`. 
- `EGL_CONTEXT_CLIENT_VERSION` vs `EGL_CONTEXT_MAJOR_VERSION`, `EGL_CONTEXT_MINOR_VERSION`. 
- `c_float`, `c_uchar`, `c_int`, `c_uint`, `c_char`, `c_void`. 
- `libloading::Library::new`, `get` need `unsafe`. 
- Unused `EGL_WINDOW_BIT` removed; `EGL_PBUFFER_BIT` added. 

### Build + test evidence

#### `gles-test` Step 1

- **Source commit tested:** `aaa5c2d0415cbca8fdaa12c369cd48bf07bbdfa7`.
- **Doc commit:** `07bf7c7` + `docs/gles-test-v2440.md`.
- **CI runs:** `48813218830` (`aaa5c2d`, `display-test`,`diag`,`gles-test` build success); `48816790136` (`aaa5c2d`, readback test CI success; phone run used `aaa5c2d` artifact); `48821119803` latest Step 2 run. 
- **Phone output** `docs/gles-test-v2440.md`. 
- `GLES Version: OpenGL ES 3.2 v1.r38p1`
- `GLES Vendor: ARM`
- `GLES Renderer: Mali-G57 MC2`
- `EGL Vendor: Android`, `EGL Version: 1.4 Android META-EGL`, `EGL initialized: 1.4`
- `Created GLES 3.1 context`, `Created pbuffer`, `Context made current`
- `Vertex shader compiled`, `Fragment shader compiled`, `Program linked`, `VBO created`
- `Readback pixel (center): RGBA [131,58,66,255]; background RGBA [26,26,26,255]`
- `glGetError` checks `err`, `read_err`, readback `pixel==bg`, no `glGetError`. 
- `/system/lib64` loaded; `/vendor` attempts failed. 
- **Not Panfrost**, not iOS GLES, not Metal, not GPU compositing. 

#### `diag-readonly` Step 2

- **Added source commit:** `f627737`.
- **Doc commit:** `7cdecd3` + `docs/diag-readonly-v2440.md`.
- **CI run:** `48821119803`, job `build-diag-readonly`, **success**, artifact `diag-readonly-aarch64-android`, tested source commit `f627737`. 
- **Temporary phone binary:** `/data/local/tmp/diag-readonly`; original `/data/local/tmp/diag` not touched. 
- **Phone run output** exact:
  ```text
  === diag-readonly: documented read-only DRM probing ===
  device=/dev/dri/card0 open=O_RDONLY; no display modeset; no writes
  open failed ret=-1 errno=13 (EACCES; name=EACCES) strerror='Permission denied'
  ```
- `/dev/dri/card0 crw-rw---- system system`.
- No DRM output. 
- Public sanitized source: `https://gist.github.com/HelloGuyWhoSeesThis/568984a151b8286d8823bf5e95d26e5e`.
- Step1 public sanitized source: `https://gist.github.com/HelloGuyWhoSeesThis/a4281e12aae244a6b062418100d4d045`.
- **No replacement** `diag`. 
- **C source safety** query list. 
- **C source correctness** source pinned against Linux `drm.h`,`drm_mode.h`; phone run can't prove resources. 
- **Caveat** `DRM_MODE_CONNECTOR_*`, `DRM_CAP_*`, `DRM_FORMAT_*`, `DRM_MODE_*` may vary kernel version but Android CI compiled; actual query results pending. 
- **`diag-readonly` `probe` output accuracy** numeric + name + `strerror`; no `ENOTTY` collapse. 

#### Original `HANDOFF` Step 1 + phase claims

- **Phase 1 board + hardware probe complete per `HANDOFF`,** not independently fully rechecked in current snapshot.
- **Phase 2 display + touch bridge next** in `HANDOFF`, but our separate Step 1/2 testing isn’t XNU display + touch. 
- Step1 currently `docs`, CI, GLES test, not DRM takeover. 
- **Phase 3 storage pending.**
- **Phase 4 Panfrost pending.**
- **Phase 5 MediaCodec/VideoToolbox pending.**
- **Phase 6 audio/sensors/network pending.**
- **Phase 7 app + daemon pending.**
- **Phase 8 polish pending.**
- Original `HANDOFF` says `drm display test written ready for device test`; current source issues identified. 
- Original `HANDOFF` says `xnuhost` `xnuloader` loads **prelinked iOS Mach-O image**; OneiOS actual `kernel.kc`, `xnuloader` `Mach-O` + `DarwinBoot`. No image. 
- Original `HANDOFF` `Metal-over-Vulkan` / `PanVK` rejected; **not proof Metal can’t work by any route**, just current evidence. 

### Current bugs + incomplete implementation

#### `diag-readonly` blockers

- **`EACCES`** `/dev/dri/card0`; no root; shell lacks `system`/root; `adb root` no; `su` not found; KazeSU permission not granted; DFRoot re-activation needed. 
- `ls /data/adb/ksu/bin/su` permission denied, `/system/bin/su` absent; KazeSU **su inaccessible**. 
- `dfroot` may need `Start at Boot OFF`, auto reroot off, `Disable KSU Modules OFF`, Shell permission in KazeSU, no conflicting modules. 
- Re-push after reboot. 
- If `EACCES` persists after verified `uid=0`, check KazeSU Shell grant + `/dev/dri/card0`, not try random ioctls. 
- No DRM resources read. 

#### Original `diag` bugs (verified by source inspection; not patched)

- `DRM_IOCTL_BASE=0x44`, hard-coded request numbers `DRM_IOCTL_BASE | (n<<13)`, not documented `_IO`,`_IOR`,`_IOW`,`_IOWR`; `DRM_IOCTL_BASE` in Linux `drm.h` is `'d'`, not `0x44`. 
- `DRM_IOCTL_MODE_GETRESOURCES` aliased to `DRM_IOCTL_VERSION`, not actual resource query. 
- `DRM_IOCTL_MODE_GETCONNECTOR` request `0x03`, encoder `0x04`, CRTC `0x05`, set `0x06`, add FB `0x07`, etc.; wrong. 
- **Not read-only**: `SETCRTC`, `ADDFB`, `RMVB` (should be `RMFB`, but request value isn’t correctly `DRM_IOCTL_MODE_RMFB` anyway), `PAGE_FLIP`, `CREATE_DUMB`, `DESTROY_DUMB`, `PRIME_HANDLE_TO_FD`, `PRIME_FD_TO_HANDLE`; `CREATE_DUMB` can allocate; `PAGE_FLIP`,`SETCRTC`,`ADDFB` can alter display if called with valid args; currently null args don’t prove safety. 
- Null args for every probe; prints `OK` if `ret >=0`; labels any error `ENOTTY`; no `errno`. 
- `diag` `DRM_IOCTL_MODE_GETRESOURCES` null; `GETCONNECTOR` null; `GETCRTC` null; no two-pass; no modes/formats. 
- `DRM_IOCTL_GET_MAGIC` would read but harmless; no `GET_CAP`; no planes; no panel. 
- **Do not run current `diag` on V2440.** 

#### `display-test` bugs (source inspection; not patched; not run)

- `DRM_IOCTL_BASE`, request encoding wrong. 
- `drm_mode_card_res` fields incomplete; no `set_connectors_ptr` in `drm_mode_crtc`; field order/names wrong; `drm_mode_get_connector` field order wrong (`connector_id` first vs `encoders_ptr` first; `_pad` vs mm/subpixel/pad); `hsqe`/`vsqe` instead of `hskew`/`vscan`; `drm_mode_modeinfo` layout not matching Linux. 
- `DRM_IOCTL_MODE_RMVB` not correct `DRM_IOCTL_MODE_RMFB`. 
- `DRM_MODE_PAGE_FLIP` etc. 
- `get_resources` no arrays + no second call; `connector_ids` stays zeros because `connector_id_ptr` null; no CRTC/encoder ID arrays; `count_fbs`,`count_crtcs`,`count_encoders` read first call but not used. 
- `get_connector` no `modes_ptr`; `count_modes=0`, `modes_ptr=0`; no retry; no modes; `connector.encoder_id`, `crtc`, modes not correctly read; `dsi_mode` `NoMode` likely. 
- `set_crtc` no `set_connectors_ptr`, `count_connectors`. 
- `add_fb` uses legacy ADDFB; pixel format `ARGB8888` vs `XRGB8888` not verified; `depth`, `bpp`. 
- `page_flip` after `SETCRTC`; `DRM_MODE_PAGE_FLIP` `flags=0`; no event. 
- `original_crtc` restoration can’t rely on incorrectly read original. 
- `munmap` + `destroy_dumb`, no framebuffer removal; no error-path cleanup; early returns before restore/cleanup in some paths; read errors after map etc. 
- `Dumb` buffer `fmt`, pitch, `mmap` `fb_slice` len vs `dumb.size`, `dumb.pitch`; perhaps okay once ioctls fixed. 
- `drm.ioctl` `request.try_into`. 
- Source claims tested `1080x2392` but phone run not done. 
- **Safe path** implement/use `diag-readonly`; later replace `display-test` only after correct read-only + modeset test + explicit approval. 

#### `gles-test` remaining

- **Rendered + readback passes for triangle, not readback correctness against expected triangle pixels;** only checks pixel changed vs background. 
- **No `glFinish` check separate** though `glReadPixels` synchronizes; no readback `EGL` check after `eglSwapBuffers`. 
- **No `GL_RENDERER` FPS**; no sustained load, thermal, memory, GPU driver verification. 
- **No Panfrost**; only Android vendor `mali_kbase_mt6835`. 
- **No iOS-side GLES**; no CoreAnimation. 
- **Context requested GLES 3.1; runtime reports GLES 3.2.** Shader uses GLES3.1-compatible `#version 310 es`. 
- `println!("GLES 3.1 vendor lib test: PASSED")` prints **PASSED** but actual condition only `pixel != bg`, no `glGetError`, no output match; wording shouldn’t be read as iOS GLES `works`. 
- `println!("Check: Mali-G57 supports GLES 3.1 via vendor libmali.so")` **wording inaccurate**: actual loaded `/system/lib64`, not proven `libmali.so` path; print says libmali. Source print not patched. We can correct later only if asked. 
- `GLES vendor libmali` not verified. 

#### Reproducibility

- **One CI build + separate test doesn’t mean reproducible.** No committed `Cargo.lock` for `runtime/gles-test` (or `display-test`); no pinned Rust version; `dtolnay/rust-toolchain@stable` moving; no `cargo build --locked`; no repeated clean checkout; no artifact hash comparison; NDK version not pinned. 
- No local `cargo`,`rustc`,`rustup`,`gh`. 
- CI builds artifact but no phone test in CI. 
- No CI run after `HANDOFF2`, no repo change. 

### Unsuccessful experiments / discarded approaches

1. **Open Mapple** rejected due locked-bootloader requirement + flashing + erase; would need unlocked + custom recovery; no V2440 port. 
2. **`fastboot boot`,`fastboot flash`,`fastboot boot` vs `xnuhost` confusion**; corrected. 
3. **`fastboot boot` on locked vivo** not attempted; would not help; no verified. 
4. **`adb root`** production build failure. 
5. **`su` checks** inconsistent; repo `HANDOFF` says prior verified, current session `su inaccessible`, `EACCES`. No permanent root. 
6. **`DFRoot`** discussed safe operation; no `DFRoot` source changes; no bootloader exploit launched in this session. 
7. **Mu-Silicium** checked; no V2440/MT6835. 
8. **OneiOS S24 Ultra** studied; cannot reuse SM8650 `drm2kgsl`/Adreno `kgsl` on Mali-G57; not flashed. 
9. **Original `diag`** inspected but not run; found cannot probe correctly; left unchanged. 
10. **`display-test`** inspected; not run; found would modeset + broken setup; left unchanged. 
11. **`gles-test` initial duplicate source** removed; compile errors fixed iteratively; **unsafe blocks added**; pbuffer/window mistakes corrected; **EGL constants corrected**; then readback added. Eventual pass. 
12. **`gles-test` `EGL_WINDOW_BIT`** replaced with `EGL_PBUFFER_BIT`. 
13. **`EGL_HEIGHT` incorrectly `0x3058`, corrected `0x3056`; `EGL_WIDTH` `0x3057`.** 
14. **EGL size attributes incorrectly shifted, corrected.** 
15. **`eglCreatePbufferSurface` `EGL_BAD_ATTRIBUTE` `0x3004`** traced to bad attributes; corrected pbuffer + constants; eventual pass. 
16. **GLES render error checks** added; actual `eglGetError` instrumentation added then safe checks. 
17. **`diag-readonly`** created separate; **not** replacing `diag`; **`EACCES`** blocked. 
18. **`diag-readonly` compile errors** none in Android CI; phone run `EACCES`. 
19. **Panfrost/PanVK** checked against official Mesa docs; PanVK G57 not conformant; `Panfrost` GLES3.1 supported but `panfrost.ko` not present; not loaded. 
20. **Reproducibility** hoped Step1 “reproducibly,” independently corrected to **one CI compile + phone test**, not reproducible. 
21. **ChatGPT hallucination checks**; no ChatGPT-generated `Cargo.lock`, no claimed build, no claimed phone boot. 
22. **Public source** created sanitized Gists only after checking no serial/vendor/personal; no media. 
23. **Browser** `Browse` installed; `Edge`, not Chrome; used ChatGPT; closed tabs; no repo impact. 

---

## 6. iOSOnAnd tracker snapshot

### Device/repo facts

- **Slug:** `vivo-v50-lite-5g`
- **Name:** vivo V50 Lite 5G
- **Model:** `V2440`
- **SoC:** `MediaTek Dimensity 6300 (MT6835)` / repo says `MT6835T`
- **GPU:** `Mali-G57 MC2`, `Mali Valhall (JM)`, `Panfrost`, `Mali-G57`; no `accel` GPU record; no GPU issues listed on V2440 at snapshot.
- **Repo:** `HelloGuyWhoSeesThis/viOS`, branch ``, URL `https://github.com/HelloGuyWhoSeesThis/viOS`, `kind=fork`, `mode=native`, `verified=fork-claim`, `supports claimed`. The account and repo were renamed from `hamzaphone34861-ship-it` on 2026-12-12 for privacy; the tracker now tracks this as **fork 797**, and the pre-rename entry **fork 778** still carries the old repo string (repo field immutable for maintainers, fork delete is admin-only) — see `docs/tracker-rename-2026-12-12.md`. 
- **Tracker account:** user id 53, `github_login` `HelloGuyWhoSeesThis` (updated by the site's GitHub sign-in on 2026-12-12); display name still shows `hamzaphone34861-ship-it` until an admin changes it. 
- **Tracker base:** `LittleStar-OuO/UniXNU-tb365fc`, relation `fork-of`. **Not Open Mapple.** 
- **`best_result`:** currently `Step1 Android Mali-G57 render/readback; Step2 read-only DRM diag built; V2440 run blocked EACCES; no iOS.` 
- **Page:** `https://hackios.appaiproxy.com/device/vivo-v50-lite-5g`. 

### Current tracker areas relevant

- **`gles`:** `in-progress`. Detail Step1 + Step2; verified Android host Mali-G57 render/readback; Step2 `EACCES`; no DRM read; no iOS. Source currently Step2 Gist `568984a…`; Step1 Gist `a4281e12…`; history has earlier sources. **Do not mark `works` unless iOS-side OpenGL ES acceleration actually verified.** 
- **`gpu`:** `in-progress`, still detail `Hosted XNU + GLES 3.1 via Panfrost on Mali-G57 MC2`, source repo; **not** `works`. Android vendor GLES doesn’t satisfy GPU compositing. 
- **`touch`:** `in-progress`, `vivo_ts`, fingerprint/touch DT details, event `event4`, source `52988b1`; no XNU mapping. 
- All three sources now use the renamed `HelloGuyWhoSeesThis` paths (gles Gist, repo URL, commit URL); `gpu`/`touch` still 404 publicly because the repo is private. 
- Other V2440 areas not set; `unknown` vs `in-progress` check tracker; don’t infer `works`. 
- No `metal`, `video-encode`, `audio`, `wifi`, `storage`, `modem`, `camera`, `boot`, etc. `works`. 
- No GPU `accel` record `gpu-set`; no fps; no GPU issues added. 

### Tracker source requirements + evidence

- `docs/gles-test-v2440.md`, `docs/diag-readonly-v2440.md`, pushed repo doc + public Gists. 
- `source` can’t be local path. 
- **Only claim** actual output. 
- If `pushed doc` is in private repo, we used **public sanitized Gist**. 
- Step1 `source` Gist content verifies renderer + readback + no iOS; Step2 `source` Gist content verifies `EACCES`, no DRM, no modeset. 
- Future phone boot: `status-get`, then `status-set`, read back; `feature-add`, `gpu-set`, `gpu-issue-add`, `gpu-issue-set`, `fork-sync`, `update`. 
- `update` text only per `posts`; **image/video per file always ask + show file + caption**. 
- **No `docs` private data**; no vendor; no serial. 
- `cli.mjs` outside repo; `TRACKER_QUEUE.md` offline queue if tracker unreachable; `queue`, `flush`; don’t blindly retry. 

### `iOSOnAnd` CLI commands used + ready

```sh
node ~/.local/share/iosonand/cli.mjs check
node ~/.local/share/iosonand/cli.mjs login
node ~/.local/share/iosonand/cli.mjs whoami

node ~/.local/share/iosonand/cli.mjs status-get --device vivo-v50-lite-5g
node ~/.local/share/iosonand/cli.mjs status-get --device vivo-v50-lite-5g --area gles
node ~/.local/share/iosonand/cli.mjs status-set vivo-v50-lite-5g gles in-progress \
  --detail "..." --source "https://..."

node ~/.local/share/iosonand/cli.mjs fork-list --device vivo-v50-lite-5g
node ~/.local/share/iosonand/cli.mjs fork-sync \
  --repo HelloGuyWhoSeesThis/viOS \
  --device vivo-v50-lite-5g \
  --best-result "..."

node ~/.local/share/iosonand/cli.mjs repo-add HelloGuyWhoSeesThis/viOS \
  --device vivo-v50-lite-5g
node ~/.local/share/iosonand/cli.mjs repo-add HelloGuyWhoSeesThis/viOS \
  --new-device "vivo V50 Lite 5G" --model V2440 --soc "MediaTek Dimensity 6300 (MT6835)"
node ~/.local/share/iosonand/cli.mjs repo-lineage HelloGuyWhoSeesThis/viOS \
  --base LittleStar-OuO/UniXNU-tb365fc --relation fork-of
node ~/.local/share/iosonand/cli.mjs repo-lineage HelloGuyWhoSeesThis/viOS \
  --base OTHER/REPO --relation uses
```

On this Windows host use full `node` + `$HOME` paths + `--url`, not `export`. 

### `AGENTS.md` `iosonand-tracker` section + `.gitignore`

Repo has tracker section. Future agents must:
- keep `cli.mjs` outside repo; verify SHA-256;
- ask once tracker `updates` + `posts`;
- read `~/.config/iosonand/agent-prefs.json`;
- update after phone boot/release as chosen;
- always ask + show file/caption before image/video;
- no personal/vendor/keys; only verified claims; 
- language + crate import rule §13.
**No prefs currently created.**

---

## 7. Git + GitHub + local tooling

### Current repo state

- `git status` before creating `HANDOFF2`: only `.transcript-backups/`, `Platform-Tools/`, `artifacts/`; no tracked modifications.
- **No files in this request besides `HANDOFF2.md`.**
- **Latest `HEAD` snapshot `7cdecd3`.** 
- `git diff` current `diag.rs` no changes. 
- CI `.github` workflow has existing `build`, new `build-gles-test`, new `build-diag-readonly`, added `runtime/gles-test/**`, `diag` existing etc. 
- **Commits relevant** (all pushed):
  - `d8cb21a` repo + tracker + handoff scaffolding
  - `52988b1` Phase1 hardware
  - `7afd7c8` DRM display test
  - `067483e` original restore/save
  - CI commits `e07af12`, `4946848`, `35f219c`, `d339ce8`, `492f32c`, `e5ccda7`, `070fa22`, `6a269cd`, `e534a75`, `3e44015`, `462c945`, etc.
  - `06de408` CI only display-test + diag
  - `d91770f` deduplicate `gles-test` + CI
  - `12913ed` libloading unsafe
  - `3682833`, `8a768cc`, `425eff9`, `aaa5c2d` `gles-test` fixes + readback
  - `07bf7c7` GLES evidence + HANDOFF
  - `1748667` corrected `CLAUDE`
  - `f627737` `diag-readonly` + CI
  - `7cdecd3` `diag-readonly` evidence
- **Full commit log** in repo; no `CHANGELOG` added. 
- **Local `git` user** commits shown; no personal data needed in handoff. 
- `gh` not on PATH; GitHub API called with `git credential` in memory, **not print secrets**; pushed via `git`. Public Gist created + sanitized; test Gist removed. 
- No GitHub repo README created. `HANDOFF` root `CLAUDE`. 
- No tags/releases. 
- No PR. 

### Required Windows commands

```powershell
$ADB = 'E:\Control center stuff\platform-tools\adb.exe'
& $ADB devices -l
& $ADB shell getprop ro.product.model
& $ADB shell getprop ro.product.device
& $ADB shell getprop ro.soc.model
& $ADB shell su -c id
```

**No `adb root`. No `fastboot`.** 

```powershell
git status --short
git log --oneline -30
git rev-parse HEAD
git remote -v
git diff --check
```

### Local build constraints

- No `cargo`, `rustc`, `rustup`, `gh`, `file`, `grep` (Unix) on PowerShell PATH; use `Select-String`, `Get-Item`, `node`, `git`.
- Android NDK in CI; `aarch64-linux-android24-clang`.
- Builds verified in **GitHub Actions**, not local. 
- CI `aarch64-linux-android`; Android test binaries can’t run on Windows host; push to phone `/data/local/tmp`. 
- **Rust 1.95+ host / 1.85+ device** for OneiOS imported crates where required; local project `gles-test` edition 2021; `display-test` edition 2021; no `Cargo.lock` inspected. 
- `diag-readonly` C source requires Android NDK `drm/drm.h`,`drm/drm_mode.h`; CI proves compile, not runtime. 

---

## 8. What Step 1 and Step 2 were + status

### Step 1: stabilize existing build first

**Original recommendation** (checked against repo + independently verified + then confirmed against correction):

1. Preserve current untracked artifacts + `HANDOFF` changes.
2. Fix `gles-test` duplicate definitions.
3. Add `gles-test` to CI.
4. Build `display-test`, `diag`, `gles-test`.
5. Don’t claim reproducibility unless locked + pinned + repeated + hash checked.
6. Then `diag`, read-only DRM, `display-test`, GPU, XNUhost.

**Status:** **Step1 compilation complete**; GLES render + readback **separate phone test** complete. **Not** reproducible claim.

### Step 2: documented read-only DRM diagnostic

**Exact wording user repeated:**
> Step 2: replace `diag`’s unreliable ioctl probe with documented read-only DRM capability/resource queries, accurate `errno`, then run it on V2440. No display modeset.

**Safe interpretation finalized by user:**
- test replacement **loaded temporarily** / built + pushed separately; 
- **don’t straight-up replace current `diag`;** 
- **don’t replace anything if it doesn’t work;** 
- protect against phone “brick”; 
- read-only query, no display changes. 

**What was implemented** `diag-readonly`, not `diag` replacement. 

**Meaning:**

- Current `diag` **cannot accurately** test DRM; it uses incorrect requests, calls unsafe ioctls, hides `errno`, says `ENOTTY` for all failures. 
- New test **uses real Linux DRM UAPI**. 
- It reads hardware + panel + formats + current display **without writing**. 
- It reports **`EACCES`** properly. 
- **No display modeset.** 
- **No flashing**; can’t brick from read-only query. 
- On V2440 currently can’t reach queries because permission. 
- Run once active root works. 
- Keep original `diag`. 

**Results:** CI **success**, phone `EACCES`, not full `diag` result. 

---

## 9. Exact next steps for a fresh session

### Immediate Step 2 completion (read-only; no display modeset)

1. **Read this `HANDOFF2.md`, `HANDOFF.md`, `CLAUDE.md`, `AGENTS.md`.**
2. `git status`, `git log`, `git diff`; inspect existing `diag.rs`, `diag-readonly.c`, `display-test`, `gles-test`, docs; preserve all work.
3. Connect V2440; `adb devices`. **No reboot.** 
4. **Activate `DFRoot`, choose KazeSU/KernelSU, grant Shell/`com.android.shell` root permission.** Keep risky modules/autorun off. 
5. Verify **without writes**:
   ```sh
   adb shell id
   adb shell su -c id
   # expect uid=0(root) ... u:r:ksu:s0
   ```
   If `su inaccessible`, find the KazeSU `su` path or grant permission; **don’t try random exploits.** 
6. Check `/dev/dri/card0` permissions; `ls -l`. **Don’t chmod protected system device.** 
7. Re-push **only** `diag-readonly` (rebuild + re-download `diag-readonly-aarch64-android` if artifact expired; **no source replacement**):
   ```sh
   adb push diag-readonly /data/local/tmp/diag-readonly
   adb shell chmod 755 /data/local/tmp/diag-readonly
   ```
   Chmod applies only to temporary test binary. 
8. Run:
   ```sh
   adb shell su -c /data/local/tmp/diag-readonly
   ```
   **No `SETCRTC`, `PAGE_FLIP`, `CREATE_DUMB`, `ADDFB`, `SETPROPERTY`, `SET_MASTER`, no `display-test`, no flashing, no modeset.** 
9. Capture output. If still `EACCES`, fix KazeSU Shell permission / `su` context, not ioctl randomization. 
10. **Sanitize output:** remove serial, accounts, location, personal data, private vendor data, keys; no vendor files. 
11. Add **new** sanitized evidence doc (do not replace existing) or append to `docs/diag-readonly-v2440.md` only if instructed; source pushed. 
12. Push **only intended** repo files. 
13. Update `iOSOnAnd` `vivo-v50-lite-5g`: `status-get`, `status-set`, read back; `fork-sync`. Source **public pushed link**. `gles` remains `in-progress`, or appropriate area if created; don’t mark `works` unless iOS proof. Check `agent-prefs`. 
14. Compare results to hardware findings:
    - panel `pd2435,tm,nt37703a,vdo`, `NT37703A`, `1080x2392`, `120 Hz`
    - DSI `16`, connected
    - encoder/CRTC + current FB/mode + original state
    - connector/mode/plane formats
    - driver `mali_kbase_mt6835` / MMSYS / `mtk` 
    - `/dev/dri/card0`. 

### After `diag-readonly` succeeds

- **Do not** run current `display-test`.
- Implement or verify **read-only `display-test`** using `diag-readonly` correct DRM code. 
- Confirm no Android output state changed. 
- Only after explicit user approval + backup + safe restore + verified Android return, test **temporary DRM modeset**; no flashing. 
- Fix display test source separately; don’t replace until tested. 
- Then verify **safe DRM framebuffer rendering** before GPU. 
- **Panfrost** test only after checking kernel `5.15`, firmware, root, Panfrost module availability, safe unload/restore; explicit approval. 
- **Mali vendor GLES** is already verified for Android; test **iOS-side** GLES/CoreAnimation only in XNUhost. 

### XNUhost bring-up order (from chosen plan; not started)

1. **Board + memory:** pin upstream `xnuhost`, XNU `xnu-8796…`/XNU `12377` or version matching base; `CONFIG_XNU_HOSTED`; V2440 profile; CPU; `arm64`; `MT6835`; memory map; reserved regions; PSCI; `FDT`/ADT; board facts; extract `vendor_boot`,`dtbo`,`boot`,`init_boot`,`lk`,`preloader`, stock partitions **read-only**; no vendor files in repo. 
2. **Screen:** display provider; `pd2435` `NT37703A`; `1080x2392@120`; backlight; panel init; safe restore. 
3. **Storage:** `/data/iOS_data`; `ios.img`; APFS; verified root/Data; no repartition. 
4. **Touch + buttons:** `vivo_ts`; event map; touch + buttons; safe return chord. 
5. **GPU:** GLES 3.1 or vendor GLES first; Panfrost if verified; Metal; `CoreAnimation`; `video-encode`; known `white-widgets`, `black-ui`, `gpu-fault`, `out-of-memory`, `artifacts`, `slow`, `crash`. 
6. **Wi-Fi + Bluetooth:** CONSYS `MT6631`; `MT6635`; firmware read-only + verified hashes; `nl80211`; `HCI`. 
7. **Audio:** `MT6377`; amps; `AAudio`; routes. 
8. **Other:** modem not required; camera; sensors; battery; haptics; FaceID (not iOS target on this hardware); calls/SMS not requirement; persistence. 
9. **App + daemon:** Kotlin + Rust; one-tap; logs; return; crash recovery; safe stop. 
10. **Tracker + GitHub:** update after actual phone-boot proof; no unproven `works`; no media without per-file ask. 

### Safe testing principles

- Start read-only. 
- Keep original source + temporary test separate. 
- Build in CI if local toolchain unavailable. 
- Test on phone only after no flashing/wiping needed. 
- Save original state before any test that changes it; restore in `finally`; verify Android return. 
- **Can’t brick from read-only query;** don’t overclaim can’t brick for modeset/flashing. 
- Back up anything irreplaceable **before** requested unlock/flashing/wiping; but no unlocking/flashing. 
- Run smallest test. 
- If approach failed twice, change method/assumption or report blocker. 
- Keep public tracker claims source + phone + build + date + log. 
- Unknown stays unknown. 

---

## 10. Current context map

### What exists vs not

**Exists / done**

- `E:\ViOS`, repo, remote, tracker, skill, `AGENTS`, `CLAUDE`, `HANDOFF`.
- Hardware research + conflicts + source references.
- `gles-test`, `diag`, `display-test`, `diag-readonly`.
- CI for `display-test`,`diag`,`gles-test`,`diag-readonly`.
- **Verified Android GLES render + readback on V2440.**
- `docs/gles-test-v2440.md`, `docs/diag-readonly-v2440.md`.
- Public sanitized evidence Gists.
- Tracker `gles`/`gpu`/`touch` `in-progress`, `fork-claim`, repo + lineage + best result.
- `diag-readonly` safe query source.
- GitHub repo + docs pushed.
- `/data/iOS_data`.
- Temporary `/data/local/tmp` test binary `diag-readonly`; `gles-test`.
- `HANDOFF2.md` (this file).

**Not done**

- iOS build/boot
- XNU source build + patch series
- `kernel.kc`
- Apple IPSW/rootfs/Data
- `xnuhost` V2440
- app + Rust daemon
- MediaTek XNU drivers
- DRM takeover + restore
- Panfrost + Metal + iOS GLES + CoreAnimation
- GPU `works` / `gpu-set`
- PanVK
- Wi-Fi, Bluetooth, audio, modem, camera, sensors, touch mapping, storage, persistence, haptics, battery, thermal, FaceID, calls, SMS, wallet, passcode, etc.
- Full reproducibility
- Any flashing / unlocking / repartitioning / rebooting 
- Any screenshot/video upload 
- Any vendor file or Apple file in repo 
- Tracker preferences file 
- Release post 

### Preserved untracked + pre-existing work

- `.transcript-backups/`
- `Platform-Tools/`
- `artifacts/`
- original `HANDOFF.md`; not modified by `HANDOFF2` creation.
- `HANDOFF` existing content changes at snapshot; not reverted.
- `app`, `board`, `docs`, `tools`, `runtime`, `.claude`, `.github`, `Platform-Tools`, `artifacts`. 
- No deletions. 
- No `git clean`. 
- No `git reset`. 
- No `git checkout`. 
- No `git revert`. 
- No overwrites. 
- No flashing. 
- `docs` directory now exists with two evidence files. 
- Only `/tmp` test artifacts created outside repo; no claim to delete. 

### Source anchors

- `E:\ViOS\HANDOFF.md`
- `E:\ViOS\CLAUDE.md`
- `E:\ViOS\AGENTS.md`
- `E:\ViOS\.claude\skills\iosonand-tracker\SKILL.md`
- `E:\ViOS\.claude\settings.local.json`
- `E:\ViOS\.github\workflows\build-display-test.yml`
- `E:\ViOS\tools\handoff.mjs`
- `E:\ViOS\runtime\display-test\src\main.rs`
- `E:\ViOS\runtime\display-test\src\diag.rs`
- `E:\ViOS\runtime\display-test\src\diag-readonly.c`
- `E:\ViOS\runtime\display-test\Cargo.toml`
- `E:\ViOS\runtime\display-test\README.md`
- `E:\ViOS\runtime\display-test\build.sh`
- `E:\ViOS\runtime\gles-test\src\main.rs`
- `E:\ViOS\runtime\gles-test\Cargo.toml`
- `E:\ViOS\docs\gles-test-v2440.md`
- `E:\ViOS\docs\diag-readonly-v2440.md`
- `E:\ViOS\artifacts\diag`, `E:\ViOS\artifacts\display-test`
- `E:\Control center stuff\platform-tools\adb.exe`
- `C:\Users\hamza\.local\share\iosonand\cli.mjs`
- `C:\Users\hamza\.config\iosonand\tokens.json` **existing secret file; never print/commit contents.**
- `~/.config/iosonand/agent-prefs.json` **not present / no V2440 entry.**

---

## 11. Do-not-invent checklist for future agents

- Do **not** claim iOS booted, XNU loaded, CoreAnimation/Metal/GPU rendered in iOS, Panfrost loaded, PanVK works, display test passed modeset, `diag-readonly` read resources, root active, panel timings known, Wi-Fi/audio/modem/touch working, iOS persistence, app done. 
- **Distinguish CI build vs phone test vs iOS test.**
- **Distinguish Android GLES vs iOS GLES.**
- **Distinguish `gles` `works` vs `in-progress`.** Currently `in-progress`.
- **Distinguish temporary root vs unlocked bootloader.** They aren’t equivalent. 
- **Distinguish nothing-flashed `xnuhost` vs custom ROM native XNU.**
- **Distinguish `fastboot boot` vs `fastboot flash`.** Both need unlocked custom image; only `fastboot boot` doesn’t persist. 
- **Distinguish Open Mapple vs OneiOS vs HackiOS vs ios-sweet vs UniXNU vs DFRoot vs KazeSU vs `xnuhost` vs `xnuloader` vs `xh-core`.** 
- **Distinguish verified on V2440 vs other phone proof.** S24 Ultra, realme 8i, MT6781, MT6768, MT6835 `tb365fc`, etc. 
- **Distinguish hardware research vs repo-recorded vs verified output.** 
- **Distinguish `EACCES` vs `ENOTTY`.** `EACCES` permission denied; `ENOTTY` unsupported ioctl. Current `diag-readonly` `EACCES`. Original `diag` can’t tell. 
- **Distinguish no result vs result `0`.** `glGetError=0` verified in GLES; DRM not read. `CI success` not phone. 
- **Do not run dangerous current `diag`,`display-test`.** 
- **Do not replace `diag`.** 
- **No phone serial, private data, vendor files, keys.** 
- **No external download/install/flash/delete/reboot** without approval. 
- **No image/video upload** without per-file confirmation + shown file + caption. 
- **No `works` without public pushed source + actual verification.** 
- **No “safe” claim for flashing.** Only read-only diagnostic safety. 
- **If repo + conversation conflict, verify actual repo + phone + public source; state conflict.** Known kernel `5.15.197` vs external `5.15.178`, root verified per repo vs current `EACCES`, Valhall v9 vs 1st-gen naming, DFRoot vs KazeSU etc. 
- **This file itself was created only; existing files weren’t modified.** 

---

## 12. Ready-to-paste next-session prompt

```text
Read E:\ViOS\HANDOFF2.md, HANDOFF.md, CLAUDE.md, AGENTS.md.

Continue ViOS on vivo V50 Lite 5G V2440 / MT6835 / Mali-G57.
SAFETY RULE (user, 2026-12-12, highest priority): if anything has a chance of
bricking the phone or losing data, do not do it — ask and wait for explicit yes.
An action that leaves nothing behind after a reboot is allowed, but still ask first.
Constraints: LOCKED bootloader; no unlock/flash/repartition; nothing flashed;
temporary DFRoot + KazeSU root only; no hard-to-undo changes without explicit approval.
Approach: OneiOS-style xnuhost, XNU as Android/Linux userspace process; Kotlin + Rust app/daemon;
nothing flashed; returns to Android. No iOS claimed yet.
Repo: E:\ViOS, HelloGuyWhoSeesThis/viOS, master.
Tracker: https://hackios.appaiproxy.com/device/vivo-v50-lite-5g.
Step1 verified Android Mali-G57 render + readback, not iOS.
Step2 diag-readonly added separately; original diag unchanged; phone result EACCES; no DRM read; no modeset.
Current `diag`, `display-test` must not be run; `diag-readonly` read-only only.

Next: verify su root, run only /data/local/tmp/diag-readonly on V2440,
save sanitized output, push + update GitHub + iOSOnAnd with verified claims.
```

---

## Addendum — 2026-12-18 (supersedes snapshot status where they differ)

**Safety rule unchanged (highest priority; clarified 2026-12-18):** if anything has a chance of bricking the phone or losing data (files deleted/overwritten/lost on storage), stop immediately and wait for explicit yes. Transient in-memory / active-process state (running processes, RAM) is excluded from "data loss" — the concern is bricking or losing persistent files/data. Persistence test: if an action leaves nothing behind after a reboot it is allowed, but still ask first. Never modeset/write DRM/KMS state, never write MTK partitions or `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`, never reflash/unlock/`adb remount`/repartition/format/wipe `/data`, never overwrite/delete a working component in place. Full wording: `AGENTS.md`. Recorded at the top of `HANDOFF.md` and in `CLAUDE.md`.

**What changed since the 2026-12-11 snapshot (all verified in repo / CI / phone output):**

- **Tracker:** row `vivo-v50-lite-5g` updated (GPU area to vendor Mali GLES 3.2 render/readback findings, not iOS/Panfrost). Fork 797 tracked under `HelloGuyWhoSeesThis`; pre-rename fork 778 pending admin delete (`docs/tracker-rename-2026-12-12.md`). Prefs file now exists: `~/.config/iosonand/agent-prefs.json` → `updates: ask`, `posts: ask` (asked 2026-12-12).
- **Local tooling:** user-level rustup stable 1.100.1 installed (default msvc toolchain lacks `link.exe` locally; `cargo +stable-x86_64-pc-windows-gnu test` in `E:\ViOS\daemon` works). Android SDK at `C:\Users\hamza\AppData\Local\Android\Sdk` (platforms android-36/37, build-tools 36.0.0, no NDK locally); JDK 17.
- **OneiOS fork / `xnuhost` gate:** OneiOS fork host row M2 (`vivo-v50-lite-5g` + `host-vivo-v50-lite-5g-mt6835.toml`); repo has `.github/workflows/build-xnuhost-v2440.yml` (cross-compiles upstream `xnuhost` + synthetic test kernel for `aarch64-linux-android`, static, no Apple content) and `tools/xnuhost-gate*.sh/.ps1` (upstream five-boot check, test-only, `/data/local/tmp`). Earlier session recorded boots 1, 2b, 3, 4 passing and boot 5 failing on 28 KiB VmPTE under the 64 KiB trim floor (test-only). **No iOS has booted; no `ios.img`; no XNU image built.**
- **Milestone A1 (app + daemon) DONE and verified on the V2440** (commits `475465f` … `a6f1cdc`, CI runs `50379404793`, `50380229730`, `50381909263`, `50382904340`, `50384035331` all green):
  - `app/` now contains a Gradle project (`launcher/`, Kotlin `com.vios.launcher`, `0.1.0-a1`, minSdk 29, targetSdk 36, AGP 8.13.2, Kotlin 2.1.21, JDK 17).
  - `daemon/` now contains Rust crate `viosd` 0.1.0 (unprivileged stub), `Cargo.lock` committed; 7 lib + 3 bin tests pass locally, `--self-test` PASS.
  - IPC: newline-delimited JSON over child stdin/stdout pipes (no socket/port/permission); bounded line reader (64 KiB drain); pipe EOF ends daemon.
  - `viosd` built by CI with NDK r28c and packaged as `jniLibs/arm64-v8a/libviosd.so` (`useLegacyPackaging = true`); `.github/workflows/build-app-v2440.yml` uploads artifact `vios-launcher-a1-debug-apk`.
  - CI debug signing with project debug key from repo secrets `VIOS_KEYSTORE_B64` / `VIOS_KEYSTORE_PASSWORD` (`CN=ViOS debug`, alias `vios`, cert SHA-256 `8b1d941a…09cbc4`); `*.keystore`/`*.jks` gitignored; one-time uninstall needed only when changing from the old throwaway-key build; subsequent updates use `adb install -r`.
  - On-phone (APK sha256 `0bb03d3f…b04d`): installed `0.1.0-a1` arm64-v8a; launch shows `vivo V2440 (V2440)`, `Android 16 (API 36)`, `arm64-v8a`, `page 4096 bytes`, `iOS data present`, status `not running`; Start → `daemon: running / stub` with pid/uid/stub hello & start replies and read-only `/data/iOS_data` check (`no ios.img`, nothing written); Ping answered; Stop → `shutdown` → `daemon exited (code 0)`; no `FATAL EXCEPTION`. Evidence: `docs/app-milestone-a1.md`, screenshots `artifacts/a1-shot4-v3-start.png`, `a1-shot5-updated-launch.png`, `a1-shot6-updated-start.png`, `a1-shot7-updated-stop.png`.
- **`CLAUDE.md` fixed:** architecture line no longer says "GLES 3.1 via Panfrost"; now host GPU bridge open (vendor Mali GLES 3.2 verified on host; no `panfrost.ko` on stock kernel), plus the safety rule.
- **`HANDOFF.md` refreshed** to this state (safety rule §0, phases, A1 row, next steps).
- **Next:** milestone A2 — spawn the same `viosd` through KazeSU (`su -c`), report actual `uid`/SELinux context (read-only). Phase 2 (DRM/KMS display) requires explicit user yes before any KMS modeset/page-flip write. Tracker update for A1/A2 only after asking the user (prefs: `ask`).
- **Do-not-invent additions:** do not claim iOS boot, `ios.img`, root daemon (A2), DRM modeset, Panfrost, or tracker GPU `works`; A1 proves only the unprivileged stub lifecycle + read-only facts.

