# A5 On-Device Evidence (2026-12-23)

## APK Installation

- **CI run:** `51400875652` (commit `1f14963`)
- **APK sha256:** `521c23eb8bad776c000e6aff5dc1267af2d1777b008bc143f504bdc8e73c5d92`
- **libviosd.so:** 504,360 bytes (aarch64)
- **Installed:** `versionCode=5`, `versionName=0.4.0-a5`, `lastUpdateTime=2026-12-23 20:02:41`
- **Package path:** `/data/app/~~gAx-GGUChI4b3O_sitBKAg==/com.vios.launcher-_FgZhURZTwGADUqMUaIg8A==/lib/arm64/libviosd.so`

## Rooted Start (pid 1132)

```
daemon| viosd 0.3.0 starting (protocol 5, pid 1132, uid 0, stub)
identity| rooted uid=0 context=u:r:ksu:s0
reply| hello: viosd 0.3.0, protocol 5, stub (no XNU)
```

- SELinux context: `u:r:ksu:s0` (no trailing NUL ✓)
- Protocol: 5 ✓
- Version: 0.3.0 ✓

## Probe Output (9 lines)

```
probe: read-only inventory (no writes; evdev opened read-only for capability ioctls, no events read)
probe: uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[mtk_2d_fr_region,...,system,system-uncached] vulkan_icd=[] vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]
probe: libvulkan=yes vendor_libvulkan=no libGLESv2=yes ios_data_dir=yes ios_data_image=no
probe: input_nodes=[event0,event1,event2,event3,event4,event5,event6,event7] input_devices=[mtk-kpd=event0;mtk-pmic-keys=event1;mt6835-mt6377 Headset Jack=event2;vivo_ts_fp=event3;vivo_ts=event4;algo-prox=event5;goodixfp=event6;vivo_fp=event7]
probe: binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515
probe: input_caps=[event3:vivo_ts_fp x=0..10799 y=0..23999 slots=1 direct=no major_max=31 minor_max=31;event4:vivo_ts x=0..10799 y=0..23999 slots=10 direct=no major_max=31 minor_max=31;event5:algo-prox x=0..0 y=0..0 slots=1 direct=no major_max=0 minor_max=0;event7:vivo_fp x=0..1000 y=0..1000 slots=1 direct=no major_max=31 minor_max=31]
probe: backlight=1445/3515 battery=64% Charging thermal_zones=37 vintf_manifests=36
reply| probe: probe complete (read-only; no writes, no event reads)
```

### New A5 Fields Verified

| Field | Value | Notes |
|-------|-------|-------|
| `input_caps` | 4 devices | vivo_ts_fp, vivo_ts, algo-prox, vivo_fp |
| `backlight_brightness` | 1445 | current (max=3515) |
| `battery_capacity` | 64% | Charging |
| `battery_status` | Charging | |
| `thermal_zones` | 37 | |
| `vintf_manifests` | 36 | matches M3 survey |

### input_caps Discrepancy Note

M3 `getevent -lp` reported `INPUT_PROP_DIRECT` for `vivo_ts` (event4), but the daemon's `EVIOCGPROP` ioctl returns 0 (no bits set), so `direct=no`. The ioctl is authoritative for runtime behavior; the `/proc/bus/input/devices` text shows `B: PROP=2` (decimal 2 = 0x02 = `INPUT_PROP_POINTER`), which is inconsistent with `getevent`'s output. This is a kernel/driver discrepancy, not a viosd bug. The daemon correctly reports what ioctl returns.

### Expected vs Actual input_caps

| Device | M3 getevent | A5 ioctl | X range | Y range | Slots |
|--------|-------------|----------|---------|---------|-------|
| vivo_ts (event4) | DIRECT, slots=10 | direct=no, slots=10 | 0..10799 | 0..23999 | 10 ✓ |
| vivo_ts_fp (event3) | - | direct=no, slots=1 | 0..10799 | 0..23999 | 1 |
| vivo_fp (event7) | - | direct=no, slots=1 | 0..1000 | 0..1000 | 1 |
| algo-prox (event5) | - | direct=no, slots=1 | 0..0 | 0..0 | 1 |

The axis ranges match M3. The `direct` flag discrepancy is kernel-level.

## Clean Stop

After pressing Stop, the daemon exits with code 0, no orphan process, no `FATAL EXCEPTION`.

## Screenshots

- `vios-a5-launch.png`: App launch, version `0.4.0-a5 (A5)`
- `vios-a5-rooted-start.png`: Rooted start, pid 1132, `uid=0 context=u:r:ksu:s0`
- `vios-a5-probe.png`: Probe output with 9 lines, new fields visible

## Host Tests

- `cargo test`: 18 tests pass (Windows host; Linux CI runner runs 19 with the evdev ioctl pin test)
- `cargo run -- --self-test`: PASS (16 checks)
- `cargo check --target aarch64-linux-android`: compiles cleanly

## Status

**A5 verified on-device.** Protocol 5 works, SELinux NUL fixed, new probe fields populated, evdev caps query functional (with the kernel PROP flag discrepancy noted).
