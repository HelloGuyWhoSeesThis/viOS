# M3 Bridge Survey on V2440 (read-only)

**Date:** 2026-12-23
**Device:** vivo V50 Lite 5G (`V2440`), MediaTek MT6835 (Dimensity 6300), Mali-G57 MC2,
Android 16 (API 36), kernel `5.15.197-android13-8-00025-g1d041f251b70-ab15471564`.
**Tools:** prebuilt OneiOS runtime `v0.1.114` (release archive
`oneios-runtime-0.1.114-arm64.tar.zst`, sha256 verified
`d5797992…31b6`, built from OneiOS commit `bf90eeae344a3ddde19982e7dadae9d00ec961c8`,
MIT), run as root under KazeSU (`su -c`, `uid=0`, `context=u:r:ksu:s0`).
Binaries were copied to `/data/local/tmp/vios-m3/` (~6 MB), run, and the scratch
directory was removed afterwards. Nothing was written to any sysfs/DRM/HAL attribute,
no HAL actuation was requested, no evdev node was grabbed, nothing was flashed.

Raw command outputs are kept locally in `artifacts/m3/` (untracked).

> **Ground rule:** these are the read-only/passive commands only. Active tests
> (`brightctl info/levels/als`, `haptic*` clicks, `wifictl wonder/join/restore`,
> `bridgectl bt/net/audio`, `gpuctl routes/probe/submit/large`, `displayctl`,
> `sensorctl stream`, DRM/KMS writes, kernel modules) were **not** run.

---

## 1. Result table

| Bridge / tool | Commands run | Result on V2440 | Evidence (short) |
|---|---|---|---|
| host table (`bridgectl host`) | `host` | **works**: row auto-detected `form-factor=slab base=none gpu-probe=mali-proprietary udmabuf=no panel=1080x2392 backend=treble haptics=treble ram-mib=11630 isa=armv8.1/8.2-nopac soc=MT6835 platform=mt6835 panels=DSI-1:1080x2392 backlight=lcd-backlight:3515 wifi=wlan0 touch=goodixfp` | props read: `ro.product.model=V2440 ro.product.device=V2440 ro.board.platform=mt6835 ro.soc.model=MT6835 ro.soc.manufacturer=Mediatek`, `dt=mediatek,MT6835` |
| Treble readiness (`bridgectl treble`) | `treble` | **works**: `treble: recommended hw-backend=treble (gpu=2d)`; `vintf: 36 manifest file(s), 107 HAL declaration(s)`; `treble host-hal: ready [binder=yes, hwbinder=yes, vintf=yes, display/gpu=yes, input=yes]` | `hal readiness`: graphics/display ready, audio/media ready, connectivity ready, sensors/haptics ready, camera degraded (HIDL provider only) |
| CPU plan (`bridgectl cpu`) | `cpu` | **works**: 8 CPUs, 6 E (`0xd05`, 650–2000 MHz) + 2 P (`0xd0b`, 700–2400 MHz); `plan: 8 vCPUs, 6 E then 2 P`; `cpu isa: armv8.1/8.2 (pac=no, lse=yes, rcpc=yes)` → **no hardware PAC; needs arm64 iOS (e.g. iOS 16.5 20F66) or PAC-lowered userland** | note for M4 kernel/profile choice |
| Gunyah (`bridgectl gunyah`) | `gunyah` | **unavailable**: `/dev/gunyah`, `/dev/gunyah_share`, `/dev/gh_unmovable`, `/dev/udmabuf`, `/dev/kvm` all absent; `verdict=unavailable selected_hypervisor=none … use xnuhost`; kernel `family=downstream_gh`; `firmware: verifiedbootstate=green flash.locked=1 locked=true`; `memory: total=11630 MiB avail=3011 MiB` | `crosvm` exists at `/apex/com.android.virt/bin/crosvm` but no KVM/Gunyah node |
| GPU nodes (`gpuctl nodes`) | `nodes` | **fails at device nodes**: `/dev/kgsl-3d0` missing, `/dev/udmabuf` missing, `/dev/dma_heap/system` **opens**; udmabuf params not readable; `xnuhost splits a guest buffer into udmabufs of at most 64 MiB and 1024 runs of pages` | matches M0: Mali proprietary (not KGSL), no udmabuf → 2D first |
| Display/brightness (`brightctl inspect`) | `inspect` | **path miss**: `brightctl: no readable named backlight nodes` (`directory: /sys/class/backlight`, which is empty on V2440) | V2440 puts backlight in `/sys/class/leds/lcd-backlight` (max 3515); `bridgectl treble` does find it: `backlight: /sys/class/leds/lcd-backlight/brightness (max_brightness=3515, class=leds)`. `brightctl` needs a LEDs-path variant |
| Battery (`batteryctl`) | default (`treble`) and `ONEIOS_HW_BACKEND=samsung` | **both work**: treble uses AIDL `android.hardware.health.IHealth/default` (v1) → `sample: 63% present=1 plugged=1 charging=1 full=0 temp=221 (tenths C) voltage=4011 mV current=0 mA full=6397 mAh design=294 mAh cycles=215 minutes=-1`; samsung reads `/sys/class/power_supply` → same fields with `temp=220 voltage=4006 mV current=309 mA minutes=459`; `batteryctl: ok` | `design=294 mAh` looks like an upstream design-capacity formula artifact, not a blocker |
| Thermal (`thermalctl`) | default and `ONEIOS_HW_BACKEND=samsung` | **fallback path works**: `treble: missing: android.hardware.thermal.IThermal/default` (device declares HIDL 1.0/2.0, not AIDL) → `falling back to samsung (hw-backend-fallback=1)`; `12 treble zones; case - (unknown), SoC 26.8 C (soc_max), battery 22.1 C; nominal`; rules: heavy from 95.0 C, trapping from 105.0 C, kernel trips first passive 85.0 C, hot 113.5 C; `reading (C): cpu 26.8 gpu 25.0 soc 26.8 battery 22.1`; `level: nominal (0)`; `step 0 (all cores): E vCPUs on cpu 0-5, P vCPUs on cpu 6-7` | pure `samsung` backend found `0 of interest` zones; treble-fallback is the right one on V2440 |
| Sensors (`sensorctl qrtr`) | `qrtr` | **unavailable**: `socket(AF_QIPCRTR): Address family not supported by protocol (97): this process cannot reach QRTR (the kernel has no QRTR)`; `SSC: unreachable: sensors=auto takes the old path (no motion device, the rear light sensor)` | sensor HAL declared AIDL v1 multi-HAL; QRTR route not present in this kernel |
| Wi-Fi status (`wifictl status`) | `status` | **works**: `supplicant: service android.hardware.wifi.supplicant.ISupplicant/default (v1), station interface wlan0, address de:8c:79:fc:10:91, 1 network(s): 0`; `signal poll: none (not joined)`; `ok` | station not joined at capture |
| Wi-Fi capabilities (`wifictl p2p`) | `p2p` | **works** (capabilities only): 1 radio `phy0`; interface types ad-hoc/station/AP/p2p-client/p2p-go; 34 vendor commands, 23 vendor events (Google 001a11, Qualcomm 001374, 000ce7); `p2p: Wonder: no Wonder radio`; `monitor mode: no`; `AWDL's action frames (vendor action, Apple's 00:17:f2) on the station: send yes, receive yes, off channel too`; `Wi-Fi Aware (NAN) through nl80211: no`; `Wi-Fi Direct: yes (AirDrop does not use it)`; `wonder: none`; `ok` | AirDrop needs AWDL; only the vendor's own AWDL could carry it |
| Wi-Fi chip (`wifictl chip status`) | `chip status` | **fails**: `error: wifi: no android.hardware.wifi.IWifi/default from the service manager: not registered (or SELinux denies find to this domain)` | HIDL Wi-Fi 1.6 declared in VINTF but not reachable by that lookup; AIDL supplicant works |
| Haptics (`bridgectl haptic-*`) | `haptic-inspect`, `haptic-hal-inspect`, `haptic-hal-primitives`, `haptic-native-inspect` | **inspect only**: `haptic-inspect: no readable FF_PERIODIC + FF_SINE device` (no evdev FF); `haptic-hal-inspect: android.hardware.vibrator.IVibrator/default version 2 capabilities 0x0 (amplitude=no)`; `haptic-hal-primitives: AIDL version 2 capabilities 0x0 compose=no`; `haptic-native-inspect: ready (native impact preflight PASS; no on, off, gain, perform or evdev)`; counters: 0 effects played, 0 failed | no vibration was triggered |
| Touch evdev (`getevent -lp`) | `event4`, `event3` | **readable/queryable as root** (open + EVIOCG* capability query only; no grab, no event read): `event4 vivo_ts`: `INPUT_PROP_DIRECT`, `ABS_MT_SLOT` 0..9, `ABS_MT_TOUCH_MAJOR/MINOR` 0..31, `ABS_MT_POSITION_X` 0..**10799**, `ABS_MT_POSITION_Y` 0..**23999**, `ABS_MT_TRACKING_ID` 0..65535, plus a KEY set incl. `BTN_TOOL_FINGER`, `BTN_TOUCH`, `KEY_WAKEUP`, `KEY_BACK`, `KEY_HOMEPAGE`, `KEY_MENU`, `KEY_CAMERA`; `event3 vivo_ts_fp`: KEY `00fe`, same ABS X/Y 10799/23999 without `ABS_MT_SLOT` | coordinate range is 10× the 1080×2392 panel (digitizer 10800×24000) |

---

## 2. Key facts for the port

- **`hw-backend=treble` is the recommended back-end** for `xnuhost`: battery via AIDL
  `health` works; thermal falls back to sysfs (AIDL thermal service absent; HIDL thermal
  declared); haptics AIDL v2 exists with `capabilities 0x0` (no amplitude control);
  display/graphics/audio/connectivity read as `ready`.
- **No Gunyah/KVM**, no `kgsl-3d0`, no `udmabuf`: hosted `xnuhost` is the only route and
  the GPU stays 2D until a Mali path exists (`/dev/mali0` vendor driver, Vulkan HAL
  `vulkan.mali.so`, GLES 3.2 renders on host as previously logged). `gpuctl nodes`
  confirms `/dev/dma_heap/system` opens (read-only) for the 2D buffer path.
- **No hardware PAC** (`isa=armv8.1/8.2-nopac`): the runtime's iOS 27 arm64e kernels
  will need PAC lowering for a guest userland, or an arm64 (non-arm64e) image such as
  iOS 16.5 20F66. Recorded as an M4 input.
- **CPU layout:** 8 vCPUs (6× Cortex-A55-class E at 2.0 GHz + 2× Cortex-A76-class P at
  2.4 GHz). `bridgectl cpu` successfully placed the calling thread as vcpu7 and set
  `uclamp.min` for the top frequency (in-memory scheduling only; process exited).
- **Touch:** `event4` (`vivo_ts`) is the primary touchscreen, `INPUT_PROP_DIRECT`,
  10 MT slots, X 0..10799, Y 0..23999, touch major/minor 0..31. Opening and querying
  works as root. `event3` (`vivo_ts_fp`) is fingerprint-adjacent with the same digitizer
  range.
- **Wi-Fi:** AIDL `supplicant` works (`wifictl status`/`p2p`); HIDL `IWifi` lookup via
  `wifictl chip status` failed; no Wonder radio/monitor mode; AWDL action frames are
  supported by the station via vendor actions (relevant only to an AirDrop-class bridge,
  not to boot).
- **Brightness path:** `/sys/class/backlight` is empty; use `/sys/class/leds/lcd-backlight`
  (`max_brightness=3515`). `bridgectl treble` already detects it; `brightctl inspect`
  does not.

## 3. Follow-ups

1. `brightctl`: teach it (or a V2440 host row) to fall back to
   `/sys/class/leds/lcd-backlight` (do not run `info`, an active write test).
2. `thermalctl`: AIDL thermal is absent; HIDL thermal 1.0/2.0 is declared and the sysfs
   fallback already reports 12 zones. If HIDL is wanted, `bridgectl treble` already
   lists `hal thermal hidl android.hardware.thermal@1.0::IThermal/default,
   android.hardware.thermal@2.0::IThermal/default`; a HIDL thermal path would need an
   upstream bridge change.
3. Sensors: no QRTR; AIDL `android.hardware.sensors.ISensors/default` is declared (not
   queried here beyond `bridgectl treble` readiness). `sensorctl stream` is active
   (enables a sensor) and was not run.
4. Touch: the capability read is done; actual event reading (`event4` touch stream) is
   Phase 2b work, still gated on the boot milestone.
5. GPU: no `kgsl-3d0`/`udmabuf`; `gpuctl routes/probe/submit/large` are GPU submissions
   and were not run. The 2D-first plan stands.
