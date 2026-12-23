# A6 On-Device Evidence (2026-12-23)

## APK Installation

- **CI run:** `51416152515` (commit `47f3aaa`)
- **APK sha256:** `d1977e4f8cc8c46e48eaff4d35e0eeb1ea0cc7d1f70b28cbd94d7c1134fecf0e`
- **Installed:** `versionCode=6`, `versionName=0.4.0-a6`, `lastUpdateTime=2026-12-23 21:18:52`

## Auto-Probe on Start (pid 4215)

```
daemon| viosd 0.3.0 starting (protocol 5, pid 4215, uid 0, stub)
identity| rooted uid=0 context=u:r:ksu:s0
reply| hello: viosd 0.3.0, protocol 5, stub (no XNU)
auto: probe after start (read-only)
probe: read-only inventory (no writes; evdev opened read-only for capability ioctls, no events read)
probe: uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564
probe: mali0=yes card0=yes renderD128=no dma_heap_system=yes udmabuf=no
probe: dma_heap=[mtk_2d_fr_region,mtk_3d_fr_region,mtk_gpu,mtk_mdp,mtk_img,mtk_disp,mtk_disp_udmabuf,mtk_ion,mtk_mali,mtk_4k,mtk_camera,mtk_adsp,mtk_vcodec,mtk_vpu,mtk_mdp_udmabuf,mtk_mdp_scp,mtk_mdp_3d,mtk_gpu_3d,mtk_disp_3d,mtk_adsp_3d,mtk_vcodec_3d,mtk_vpu_3d,system,system-uncached]
probe: input_caps 4 devices
probe:   event0: mtk-tpd kpd direct=no x=[0,0] y=[0,0] keys=0x1b4010000001 slots=1
probe:   event1: mtk-tpd-gesture direct=no x=[0,0] y=[0,0] keys=0x40000000 slots=1
probe:   event2: mtk-tpd-fp direct=no x=[0,0] y=[0,0] keys=0x10000000 slots=1
probe:   event3: vivo_ts_fp direct=no x=[0,0] y=[0,0] keys=0x10000000 slots=1
probe:   event4: vivo_ts direct=no x=[0,10799] y=[0,23999] keys=0x0 slots=10
probe: backlight cur=1124 max=3515
probe: battery cap=72 status=Charging health=Good present=yes tech=Li-ion
probe: thermal_zones=37
probe: vintf_manifests=36
probe: probe complete (read-only; no writes, no event reads)
```

- Status line: `running | pid 4215, uid=0 context=u:r:ksu:s0, root, stub, probed 21:19:27.772`

## Hardware Inventory Panel (verbatim from screen)

```
kernel: 5.15.197-android13-8-00025-g1d041f251b70-ab15471564
uid: 0
battery: 72% Charging
backlight: 1124/3515
thermal zones: 37
vintf manifests: 36
touch: event4 vivo_ts 10799x23999 slots=10
gpu: mali0 yes, card0 yes, renderD128 no, udmabuf no
ipc: dma_heap_system yes
```

**Primary touchscreen correctly selected as `event4 vivo_ts ... slots=10`** (the real 10-finger panel), not the fingerprint node `event3 vivo_ts_fp ... slots=1`. Selection logic: most multitouch slots wins (fingerprint/proximity tops at 1; real panel is 10). All devices report `direct=no` (known ioctl-vs-/proc discrepancy on this device; slots is the reliable signal).

## Clean Stop

- Tap **Stop** (810, 893) → `daemon exited (code 0)` log line
- `ps -A | grep viosd` returns empty (no orphan)
- App remains stable; inventory panel clears to placeholder "hardware inventory: not probed yet (start daemon)"

## Screenshots

- `artifacts/a6-shot-running.png` — auto-probe fired, inventory panel populated, status shows `probed 21:19:27.772`