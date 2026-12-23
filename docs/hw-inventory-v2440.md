# V2440 Read-Only Hardware / Bridge Inventory (M0 + early M3)

**Date:** 2026-12-23
**Device:** vivo V50 Lite 5G (`V2440`), MediaTek MT6835 (Dimensity 6300), Mali-G57 MC2,
Android 16 (API 36), kernel `5.15.197-android13-8-00025-g1d041f251b70-ab15471564`,
bootloader locked (`ro.boot.flash.locked=1`).
**Method:** read-only survey scripts run as root through KazeSU:
`adb shell 'su -c "sh /data/local/tmp/vios-*.sh"'` → `uid=0(root)`, `context=u:r:ksu:s0`.
The scripts only `ls`, `stat`, `cat`, `zcat | grep`, `getprop`. No device node was opened,
no sysfs attribute was written, no DRM/KMS state was touched, nothing was flashed or
mounted. Scratch scripts were the only files placed in `/data/local/tmp` and were removed
after capture.

> **Facts vs unknowns.** Everything below is what a command printed on the phone on
> 2026-12-23. "Present" or "declared" is not "usable". This pass was the M0 inventory; the
> M3 bridge tools were run afterwards in read-only/passive mode and are recorded in
> [`docs/m3-bridge-survey-v2440.md`](m3-bridge-survey-v2440.md) (battery works via AIDL
> health on treble; thermal falls back to sysfs; brightctl misses the LEDs backlight
> path; QRTR/Gunyah/udmabuf absent; touch `event4` capabilities read; no active HAL
> actuation).

---

## 1. Identity, kernel, memory

| Item | Observed |
|---|---|
| Props | `ro.product.model=V2440`, `ro.product.device=V2440`, `ro.product.brand=vivo`, `ro.board.platform=mt6835`, `ro.soc.model=MT6835`, `ro.soc.manufacturer=Mediatek`, `ro.build.version.release=16`, `ro.build.version.sdk=36` |
| More props | `ro.treble.enabled=true`, `ro.vndk.version=33`, `ro.hardware.egl=mali`, `ro.hardware.vulkan=mali`, `ro.boot.flash.locked=1` |
| Kernel | `Linux localhost 5.15.197-android13-8-00025-g1d041f251b70-ab15471564 #1 SMP PREEMPT Thu May 21 16:23:41 UTC 2026 aarch64` |
| Page size | `4096` |
| Memory | `MemTotal: 11909512 kB`, `MemFree: 299728 kB`, `MemAvailable: 2970048 kB`, `Buffers: 3212 kB` at capture |
| `unprivileged_userfaultfd` | `0` (`/proc/sys/vm/unprivileged_userfaultfd`, readable as root) |
| `/proc/config.gz` | present, `-r--r--r--`, 41068 bytes; readable/decompressible as root |

### Kernel config (`zcat /proc/config.gz | grep …`)

Present (`=y`): `CONFIG_ARM64_VA_BITS=39`, `CONFIG_USERFAULTFD`, `CONFIG_MEMFD_CREATE`,
`CONFIG_ANDROID_BINDER_IPC`, `CONFIG_ANDROID_BINDERFS`,
`CONFIG_ANDROID_BINDER_DEVICES="binder,hwbinder,vndbinder"`, `CONFIG_ASHMEM`,
`CONFIG_DMA_SHARED_BUFFER`, `CONFIG_DMABUF_HEAPS`, `CONFIG_DRM`, `CONFIG_INPUT_EVDEV`,
`CONFIG_INPUT_TOUCHSCREEN`, `CONFIG_KPROBES`, `CONFIG_KALLSYMS`, `CONFIG_SECCOMP`,
`CONFIG_SECCOMP_FILTER`, `CONFIG_MODULES`, `CONFIG_SECURITY_SELINUX`, `CONFIG_FUSE_FS`,
`CONFIG_OVERLAY_FS`, `CONFIG_EXT4_FS`, `CONFIG_F2FS_FS`, `CONFIG_EROFS_FS`,
`CONFIG_MEDIA_SUPPORT`, `CONFIG_VIDEO_DEV`, `CONFIG_HID`, `CONFIG_USB_GADGET`,
`CONFIG_USB_CONFIGFS_F_FS`, `CONFIG_STAGING`.

No such `CONFIG_*=` line in `/proc/config.gz`: `CONFIG_UDMABUF`,
`CONFIG_DMABUF_HEAPS_SYSTEM`, `CONFIG_DRM_MEDIATEK`, `CONFIG_DRM_PANFROST`,
`CONFIG_DRM_MALI`, `CONFIG_ION`, `CONFIG_MTK_ION`, `CONFIG_INPUT_MTK_TOUCH`,
`CONFIG_TOUCHSCREEN_MTK`. (Vendor display/touch drivers can be out-of-tree modules built
separately; this grep only reports the kernel's own config file.)

---

## 2. Device nodes and DRM/KMS

| Path | Observed |
|---|---|
| `/dev/dri` | `card0` only (`crw-rw---- system system 226,0`); **no `renderD128`** |
| `/dev/mali0` | `crw-rw-rw- system graphics 10,99` |
| `/dev/udmabuf` | absent |
| `/dev/dma_heap` | 17 entries: `mtk_2d_fr_region`, `mtk_2d_fr_region-aligned`, `mtk_mm`, `mtk_mm-uncached`, `mtk_prot_page-uncached`, `mtk_prot_region`, `mtk_prot_region-aligned`, `mtk_svp_page-uncached`, `mtk_svp_region`, `mtk_svp_region-aligned`, `mtk_tui_region`, `mtk_tui_region-aligned`, `mtk_wfd_page-uncached`, `mtk_wfd_region`, `mtk_wfd_region-aligned`, `system`, `system-uncached` (note: `system` is `cr--r--r--`; `mtk_tui_region*` are `crw------- root root`) |
| `/dev/binder`, `/dev/hwbinder`, `/dev/vndbinder` | symlinks into `/dev/binderfs/*` |
| `/dev/ashmem` | `crw-rw-rw- root root 10,127` |
| `/dev/input` | `event0` … `event7` (`crw-rw---- root input`, major 13, minor 64–71) |

`/sys/class/drm` entries: `card0`, `card0-DSI-1`, `card0-Writeback-1`,
`card0-Writeback-2`, `version` (`drm 1.1.0 20060810`).

`card0-DSI-1` attributes (read as root):

```
status   connected
enabled  enabled
dpms     On
modes    1080x2392
         1080x2392
         1080x2392
         1080x2392
```

The four `modes` lines are verbatim; this kernel/sysfs did not expose refresh-rate
suffixes there. Panel timings/refresh rates remain unknown until queried through DRM or
the panel driver source (M0 open item).

---

## 3. Input devices (`/proc/bus/input/devices`)

```
event0  mtk-kpd                      Bus 0019  handlers: event0 perfmgr vts_log_handle
event1  mtk-pmic-keys                Bus 0019  handlers: event1 perfmgr vts_log_handle vts_screen_shot_handle0
event2  mt6835-mt6377 Headset Jack   Bus 0019  handlers: event2 perfmgr vts_log_handle vts_screen_shot_handle0  EV=23 SW=d4
event3  vivo_ts_fp                   virtual   handlers: fp_input_handle event3 idleexit perfmgr  EV=b ABS=63000000000000
event4  vivo_ts                      virtual   handlers: event4 idleexit perfmgr  PROP=2 EV=b ABS=263800000000000
event5  algo-prox                    virtual   handlers: event5 perfmgr  EV=d REL=4 ABS=4
event6  goodixfp                     virtual   handlers: event6 perfmgr vts_screen_shot_handle0  EV=3
event7  vivo_fp                      virtual   handlers: event7 idleexit perfmgr  EV=b ABS=63000000000000
```

`/sys/class/input` confirms `input3 -> event4` (`vivo_ts`) and `input4 -> event3`
(`vivo_ts_fp`). `event4` (`vivo_ts`) is the candidate primary touchscreen; `event3`
(`vivo_ts_fp`) is fingerprint/touch-adjacent. Neither node was opened or read for events
in this survey.

---

## 4. Backlight, battery, thermal, network, storage

| Area | Observed |
|---|---|
| Backlight class | `/sys/class/backlight` is empty |
| Brightness source | `/sys/class/leds/lcd-backlight` → `…/soc:mtk_leds/leds/lcd-backlight`; `max_brightness=3515`, `brightness=1445` at capture |
| Other LEDs | `/sys/class/leds/vibrator` → `…/odm:regulator_vibrator/leds/vibrator` |
| Battery | `/sys/class/power_supply/battery/capacity=61`, `status=Charging`, `health=Good`; 20 `/sys/class/power_supply` entries (`ac`, `battery`, `usb`, `wireless`, `mtk-gauge`, `mtk_battery`, …) |
| Thermal | 37 `thermal_zone*` entries (`thermal_zone0` … `thermal_zone36`) plus `cooling_device0`, `cooling_device1` |
| Network interfaces | `wlan0`, `p2p0`, `lo`, `ccmni0` … `ccmni20`, plus tunnels/dummy entries |
| Storage | `/data` and `/data/local/tmp` on `/dev/block/dm-65`: size 221G, used 157G, available 64G (71%) |

---

## 5. VINTF manifests (HALs declared, not yet called)

`/vendor/etc/vintf/manifest.xml` declares 70 `<hal>` entries; extra fragments live in
`/vendor/etc/vintf/manifest/*.xml` (35 files).

- **HIDL (`hwbinder`)** in `manifest.xml`: audio `7.1` (`IDevicesFactory/default`), audio
  effect `7.0`, bluetooth `1.1`, boot `1.0`, gatekeeper `1.0`, graphics allocator/mapper
  `4.0`, thermal `1.0` and `2.0`, secure_element `1.2`, soundtrigger `2.3`, radio
  `1.2` + AIDL radio sub-HALs, tethering offload `1.0/1.1`, and many
  `vendor.mediatek.hardware.*` (`mtkpower 1.2`, `nvram 1.1`, `composer_ext 1.0`,
  `mmagent 1.1`, `mms 1.7`, `dmc 1.2`, `atci`, `log 1.0`, `mdmonitor 1.0`, `aee 1.1`,
  `apmonitor 2.0`, `camera.*`, `engineermode`, radioex, …) and `vendor.vivo.hardware.*`
  (`lcmctl 1.0`, `configstore 1.0`, `vcustom 2.0`, `vperf 1.0`, `vcode 1.0`, `vgnss 1.0`,
  `vdtf 1.0`, `capacity_key 1.0`, `sectee`, `trust`, `bbklog`, `bbkts`, `omnipotentservice`,
  …).
- **AIDL** (from the manifest fragments):
  - display/graphics: `android.hardware.graphics.composer3` v1 (`IComposer/default`),
    `android.hardware.memtrack` (`IMemtrack/default`), `vendor.vivo.hardware.vivodispcolor`
    (`IVivoDispColorAdapter/default`), `vendor.vivo.hardware.vlight`
    (`IVlight/default`), `vendor.vivo.hardware.bspservice`, sensorfactory.
  - audio/media: `vendor.mediatek.hardware.bluetooth.audio`
    (`IBluetoothAudioProviderFactory/default`); HIDL `android.hardware.media.c2` 1.1
    (`IComponentStore/default`), HIDL `android.hardware.cas` 1.2.
  - power/light/vibrator/sensors: `android.hardware.power` v3 (`IPower/default`),
    `android.hardware.light` v2 (`ILights/default`), `android.hardware.vibrator` v2
    (`IVibrator/default`, `IVibratorManager/default`), `android.hardware.sensors` v1
    (`ISensors/default`, multi-HAL manifest), `vendor.mediatek.hardware.mtkpower_applist`.
  - health/battery: `android.hardware.health` v1 (`IHealth/default`).
  - wifi: HIDL `android.hardware.wifi` 1.6 (`IWifi/default`) + AIDL
    `android.hardware.wifi.supplicant` (`ISupplicant/default`) and
    `android.hardware.wifi.hostapd` (`IHostapd/default`).
  - drm: AIDL `android.hardware.drm` v1 (`IDrmFactory/clearkey`, `IDrmFactory/widevine`).
  - security/usb/biometrics: `android.hardware.security.keymint` v2,
    `secureclock`, `sharedsecret` (trustonic), `android.hardware.usb` v1
    (`IUsb/default`), HIDL `android.hardware.usb.gadget` 1.1,
    `android.hardware.biometrics.fingerprint` v2, `face` v2.
  - gnss: HIDL `android.hardware.gnss` 2.1/1.1 + AIDL `android.hardware.gnss` v2.

---

## 6. Preliminary M3 bridge picture (M0 pass; M3 results in the survey doc)

| Bridge | What the phone exposes | Status / next check |
|---|---|---|
| brightness | `/sys/class/leds/lcd-backlight` (max 3515), AIDL `android.hardware.light` v2, AIDL `vendor.vivo.hardware.vlight`, HIDL `vendor.vivo.hardware.lcmctl` | **M3:** `brightctl inspect` looks only in `/sys/class/backlight` (empty here) and prints `no readable named backlight nodes`; `bridgectl treble` finds the LEDs path. Needs LEDs-path variant |
| battery/health | `/sys/class/power_supply/battery/*`, `/sys/class/power_supply/mtk*`, AIDL `android.hardware.health` v1 | **M3:** `batteryctl` works in `treble` (AIDL health) and `samsung` (sysfs) modes, e.g. `63% … temp=221 voltage=4011 mV cycles=215` |
| thermal | 37 thermal zones, HIDL `android.hardware.thermal` 1.0/2.0 (no AIDL `IThermal/default`) | **M3:** `thermalctl` treble lookup fails, falls back to sysfs (`12 treble zones`, `soc 26.8 C`, `battery 22.1 C`, nominal) |
| sensors | AIDL `android.hardware.sensors` v1 multi-HAL, vendor sensorfactory; no QRTR in kernel | **M3:** `sensorctl qrtr` fails (`AF_QIPCRTR` unsupported); `sensorctl stream` (active) not run |
| touch | evdev `event4` (`vivo_ts`), `event3` (`vivo_ts_fp`), nodes `root:input 0660` | **M3:** `getevent -lp` as root (capability query only) → `event4` `INPUT_PROP_DIRECT`, 10 MT slots, X 0..10799, Y 0..23999, `ABS_MT_TOUCH_MAJOR/MINOR` 0..31 |
| wifi | `wlan0`, HIDL `android.hardware.wifi` 1.6, AIDL supplicant/hostapd | **M3:** `wifictl status` and `p2p` work (AIDL supplicant; station not joined; no Wonder/monitor; AWDL vendor action frames report send/receive yes); `chip status` fails on HIDL `IWifi` lookup |
| audio | HIDL audio 7.1 + effect 7.0, headset-jack input `event2` | HAL declared; no AAudio test run (active) |
| display | `/dev/dri/card0` (`system:system`), DSI connected/enabled, modes 4× `1080x2392`, AIDL composer3 v1, HIDL allocator/mapper 4.0 | read-only probe only; any KMS modeset/page-flip write needs explicit owner yes |
| GPU | `/dev/mali0` present, vendor Vulkan HAL + `libGLESv2`, no `renderD128`, no `udmabuf`, `dma_heap/system` present, `unprivileged_userfaultfd=0` | **M3:** `gpuctl nodes` → `/dev/kgsl-3d0` and `/dev/udmabuf` missing, `/dev/dma_heap/system` opens; 2D-first plan unchanged; no GPU context/submit attempted |

The full M3 outputs and the extra findings (`bridgectl host/treble/cpu/gunyah`,
haptics inspect, no hardware PAC → arm64 iOS / PAC-lowered userland) are in
[`docs/m3-bridge-survey-v2440.md`](m3-bridge-survey-v2440.md).
The root daemon's A4 `probe` (`docs/probe-protocol.md`) exposes a JSON/log subset of this
inventory directly from the app, including `input_nodes`, parsed `input_devices`,
`backlight_max`, binder/ashmem/config presence, DRM/dma-heap/Vulkan paths and
`unprivileged_userfaultfd`.

---

## 7. Follow-ups for M0/M3

1. Query panel modes/timings through DRM properties or panel driver source (sysfs `modes`
   returned only `1080x2392`).
2. ~~Run the existing OneiOS host-side bridge tools as root for the M3 table~~ — done
   read-only/passive in `docs/m3-bridge-survey-v2440.md`.
3. Read `/sys/class/thermal/thermal_zone*/type` and sensor HAL lists when building the
   thermal/sensor bridge.
4. ~~Add a read-only evdev capability read (`EVIOCGBIT`/`EVIOCGABS`)~~ — done via
   `getevent -lp` for `event4`/`event3`; opening and *reading* event streams (`event4`)
   remains Phase 2b work.
5. `brightctl` LEDs-backlight variant and (if needed) HIDL thermal path are upstream
   fork follow-ups; see the M3 survey section 3.
