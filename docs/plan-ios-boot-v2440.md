# Getting iOS to boot on the vivo V50 Lite 5G — milestone plan

Target: **V2440 / MT6835 (Dimensity 6300) / Mali-G57 MC2**, Android 16, locked bootloader,
temporary root only. Approach: OneiOS hosted XNU (`xnuhost`), `session-mode=hosted`,
`gpu=2d` first.

Status of this document: **plan with progress recorded inline.** M0–M4 are done (M4 evidence:
`artifacts/m4-evidence.md`); M5 (first hosted boot) is next. Each milestone names the log line or
artifact that would prove it; until that exists, the tracker stays as it is.
Sources and tracker refreshed 2026-12-18 (see the last section); the original sections are
kept as written on 2026-12-12/13.

## What upstream OneiOS actually supports (read 2026-12-12)

From `runtime/bridges/hw/host_device.rs` and `docs/`:

- Host rows: Samsung mostly (S24 Ultra, S25, S26, S23, Flip6, A35, A55, A56, S22) and
  **one** non-Samsung row, the Xiaomi Mi A3 (`laurel_sprout`, SM6125, Adreno 610, 4.14
  LineageOS, HIDL vendor). There is **no MediaTek row and no Mali row**.
- 3D host paths that exist: Adreno via `drm2kgsl` on `/dev/kgsl-3d0`, and Xclipse via
  `amdgpu` on `/dev/dri/renderD128`. Mali kbase (`/dev/mali0`) has **no** host 3D path.
  So the first boot must be `gpu=2d` (CPU composited), exactly like the A55/A56 first
  ports.
- Non-Samsung hardware goes through `hw-backend=treble` + `hw-backend-fallback=1`
  (`docs/treble.md`), which is documented for MediaTek but has only ever run on the Mi A3.
- Hosted kernel needs: userfaultfd, memfd, a `binder` device, evdev, DRM nodes, a
  framebuffer path to SurfaceFlinger, and 39-bit user VA (hosted XNU lives at
  `0x2000000000`). Kernel 6.1 Android has been proven (Flip6: `6.1.162-android14-11`).

Conclusion: this is a **new port**, not a configuration change. The Mi A3 row is the
template; the Mali GPU is the part with genuinely no prior art in OneiOS.

## M0 — Read-only hardware inventory (blocked: needs root)

`/dev/dri/card0` is `system system`, and `unprivileged_userfaultfd` is 0 on Android, so both
the DRM probe and `xnuhost` need root. Activate DFRoot/KazeSU once, grant root to Shell.

Collected with `oneios-tool phone hw` plus a few direct reads (all read-only):

| Fact | Why it decides something |
|---|---|
| `uname -r`, `CONFIG_*` if `/proc/config.gz` exists | supported kernel baseline |
| `getconf PAGE_SIZE` | 4 KiB expected; 16 KiB would change buffer maths |
| user VA bits (`/proc/self/maps` top address) | hosted XNU needs room at `0x2000000000` (39-bit) |
| `/proc/sys/vm/unprivileged_userfaultfd` | how `xnuhost` may register guest memory |
| `/dev/dri/*` (`card0`, `renderD128`?), `/dev/mali0` | display vs GPU nodes actually present |
| `/dev/dma_heap/*` or ION nodes | buffer sharing for the display path |
| `/dev/udmabuf` | present = 3D buffers can alias guest RAM; absent = 2D first (Mi A3 case) |
| `drm.txt` (panel modes, `card0-DSI-1`) | `panel-fallback=WxH@Hz` and `width/height/scale/hz` |
| evdev nodes + axes | touch bridge device choice |
| `/vendor/etc/vintf/manifest*.xml` | AIDL vs HIDL for audio, wifi, thermal, brightness |
| backlight path and max | `ONEIOS_BRIGHT_MAX` |
| `ro.soc.model`, `ro.board.platform`, `ro.product.device` | the host-row match keys |

Proof: an inventory file in `docs/`, secrets removed.

## M1 — Prove the hosted machinery on this kernel (no Apple content needed)

`runtime/xnuhost/check-arm64.sh` already builds a **static aarch64-linux-android**
`xnuhost` and a synthetic test kernel whose boot prints `TESTKERNEL: all passed`. That is
the whole vCPU/trap/PSCI/timer path, with no image set and no Apple file.

Plan:

1. CI job (like `build-diag-readonly`) that cross-compiles `xnuhost` static + `testkernel`
   image from a pinned OneiOS commit.
2. Push to `/data/local/tmp` only, run as root, keep the log.
3. Gate: `TESTKERNEL: all passed`, `perf:` lines, no `kernel_panic`.

If this fails, the port stops here cheaply instead of after building an IPSW image set.
If it passes, "hosted XNU runs on MT6835's Android kernel" becomes a fact, which is the
first real milestone of the whole project.

Status (2026-12-13): **CI half done.** Workflow
`.github/workflows/build-xnuhost-v2440.yml` passes on
`HelloGuyWhoSeesThis/viOS` run `49140733759` (OneiOS `bcb5d04`). The OneiOS fork was made
**private** on the same day, so the workflow now reads it with the repository secret
`ONEIOS_TOKEN` (Contents: read on that one repo) — without it the job stops with that
message. Artifact `xnuhost-gate-aarch64` contains, per that run's log:

- `out/xnuhost` — `ELF 64-bit LSB executable, ARM aarch64, statically linked, for
  Android 30, built by NDK r28c`
- `out/testkernel.elf` — 96,336 bytes, sha256 `a4144b84…0a60`
- `out/kernel.kc` — sha256 `9efc02d8…c127`
- `out/os.img` — sha256 `90cefe78…d1f7`

Not yet done: steps 2–3 (push to `/data/local/tmp`, run as root, capture
`TESTKERNEL: all passed`). That needs the phone connected and root granted, so the gate
is still **unproven on hardware**.

### Hardware run, 2026-12-13 (unprivileged: `su` not available)

Artifacts pushed to `/data/local/tmp/xh-gate/` (nothing flashed, nothing outside that
directory). Device: `V2440`, Android 16, kernel
`5.15.197-android13-8-00025-g1d041f251b70-ab15471564`. `xnuhost`'s own line:
`host: page 4096, user VA 39 bits, counter 13000000 Hz, PAC no`.

**The M2 host row matches on the phone** — this is the first hardware evidence for M2:

```
host: vivo-v50-lite-5g (vivo V50 Lite 5G (V2440, MT6835)), matched by ro.product.model=V2440;
read: ro.product.model=V2440 ro.product.device=V2440 ro.board.platform=mt6835
ro.soc.model=MT6835 ro.soc.manufacturer=Mediatek; defaults: gpu=2d, session-mode=hosted, ...
```

`tools/xnuhost-gate-phone.sh` (this repo) runs the five upstream boots. Result: **4 of 5
pass, 1 fails.**

| boot | what | result |
| --- | --- | --- |
| 1 | 3 vCPUs, 256 MiB, `ram-giveback=1` | **PASS** — `guest TESTKERNEL: all passed` |
| 2a | `ram=auto` on a faked 4 GiB host, phone row's 2048 MiB headroom | **PASS** — refuses 1 GiB, as it should (see below) |
| 2b | same with the bare-host 1792 MiB headroom | **PASS** — `the guest gets 1024 MiB`, `TESTKERNEL: all passed` |
| 3 | nine guest restarts in place | **PASS** — exit 3, nine `TESTKERNEL: restart` |
| 4 | SIGUSR1 into a running `xnuhost` | **PASS** — last-words line, status 138 |
| 5 | the trim (`task-trim-idle=1`) | **FAIL** — see below |

Boot 2a is upstream's `check-arm64.sh` expectation, not a defect: on a phone `xnuhost`
takes the host row's `ram-session-reserve=2048M` (as every upstream phone row does), so
on a faked 4 GiB host `(3584 − 2048 − 256 − 256) = 1024 MiB` of fit, less 7 % hold =
957 MiB, is under the 1 GiB floor and `ram=auto` refuses. Upstream's script expects
1024 MiB because a bare Linux host has no host row and keeps the 1792 MiB default — which
is exactly what 2b shows.

**Boot 5 (the trim) fails, and it is upstream's heuristic, not MT6835.** A temporary debug
line (fork commit `fd41049`, reverted as `4e84f12`) in the trim loop printed, once a second:

```
tasks: trim: debug: pid 23776 running 0 trimmed 0 released 24865700 ticks ago (1 s),
  idle 13000000 ticks (1 s), cooldown 1 s, VmPTE 28 KiB, due 1
tasks: trim: debug: pid 23776 running 0 trimmed 1 released 37883409 ticks ago (2 s), ...
  VmPTE 28 KiB, due 0
```

So the trim *does* become due at 1 s idle on this device, and `trim_one` *is* called. It
then reads the task's `VmPTE` as **28 KiB**, which is under upstream's
`TRIM_MIN_PTE_BYTES = 64 KiB` ("an already-empty or stub-only task … skipping tasks at or
below 64 KiB avoids needless `mmap_lock` contention"), so `task.rs` sets `trimmed = 1` and
returns **without an order**. Hence no `tasks: trim: the first` line and the guest's
`FAIL trim: … its run faults at its pc`: the mapping it expects to be gone was never
dropped, on purpose.

This is a test-versus-heuristic mismatch: the test kernel's task maps two pages, whose page
tables are far below the floor the heuristic uses to decide a task is not worth an order.
It is not specific to MT6835 (the number is page-count arithmetic on 4 KiB pages), and it
does not touch the hosted machinery. What remains unproven on hardware is only the trim of
a task *large enough* to be worth one — that needs the fork to log the real-order path or a
guest whose task maps more.

## M2 — Fork OneiOS and add the host row

- Fork `akshaynexus/OneiOS` → `HelloGuyWhoSeesThis/OneiOS` (GPL-compatible: MIT upstream,
  keep notices).
- Add `HostDevice` row `vivo-v50-lite-5g` (`models: ["V2440"]`, `devices: ["V2440"]`,
  soc `MT6835`, platform from `ro.board.platform`) and its CLI mirror
  (`tools/oneios-tool/crates/oneios-phone/src/host.rs`), plus positive/negative tests.
- `profiles/host-vivo-v50-lite-5g-mt6835.toml` and `docs/vivo-v50-lite-5g.md` in M0/M1
  format: facts `[F]`, inferences `[I]`, unknowns `[U]`.
- Initial config: `gpu=2d`, `hw-backend=treble`, `hw-backend-fallback=1`,
  `panel-fallback=` from `drm.txt`, `takeover: false`, RAM terms from `MemTotal`.
- Regenerate `devices.json` with the tool, not by hand.

Gate: `oneios-tool phone status` on the phone selects our row, and the tests pass.

## M3 — Bridge survey on MediaTek (read-only)

Run the existing host-side bridge tools as root and record what MediaTek actually exposes:
`brightctl`, `batteryctl`, `thermalctl`, `sensorctl`, `wifictl`, `bridgectl`, plus the
touch evdev probe. Each either works, needs a path/AIDL variant, or is unknown.

Gate: a table of per-bridge result + the log lines behind it. This is where a MediaTek port
usually differs most from Samsung (HIDL vs AIDL, backlight path, wpa_supplicant flavour).

## M4 — Image set and kernel collection (the long pole)

`oneios-tool build all --profile 24B156` needs a Linux x86_64 machine with ~60 GB free, an
IPSW download, and Apple's AEA decryption as OneiOS does it. On this PC that means WSL2
Ubuntu (or a Linux box); the image set is **never published** and stays in `out/`.

Gate: `oneios-tool phone image-check` passes on the staged set.

Status (2026-12-25): **DONE.** `oneios-tool build all --profile 24B156 --jobs 2` succeeded in
WSL2 Ubuntu (rc=0): image set `out/image/24B156` has 61 files / 18,559,366,282 bytes; manifest
`ca90388e…`, `kernel.kc` `492ff846…`, `data.seed` `1460d73f…`; host `image verify` rc=0. Staged
on V2440 into `/data/local/tmp/oneios` (runtime `0.0.0-dev`; image imported as a fresh set via
`begin/receive/finish image`), then
`oneios-tool phone image-check -s <serial>` printed
`image: manifest.json and the 59 files it lists agree` (rc=0) and `phone status` showed
`@@RESULT ready 1`, session none. Evidence: `artifacts/m4-evidence.md` + `artifacts/m4-logs/`.

## M5 — First hosted boot, 2D

Staged runtime + image in `/data/local/tmp`/the app's stage dir, `session-mode=hosted`,
`gpu=2d`. Watch `phone log --follow --markers`.

Status (2026-12-25): **IN PROGRESS — boot reached the lock screen.** `oneios-tool phone switch`
was run at 11:28:50 UTC: `@@OK switch`, xnuhost (pid 18308/18310, `--set session-mode=hosted`)
is up, `@@RESULT session open running` / `outcome none`, guest Data store created under
`/data/local/tmp/oneios` (32 GiB sparse `data.img`, 2.3 GiB used), guest user-space active
(`SpringBoard[34]`, `PosterBoard`, `backboardd`, `runningboardd`, `iconservicesagent`, widgets),
`oneios-audio`/`oneios-camera` daemons up. The user saw the Apple logo, then the lock screen
(date, clock, "swipe up to open"); a screen off/on cycle re-rendered the clock. Known issue:
AMFI kills `sapd-ios` (`dynamic-codesigning disallowed on non-platform process`) — boot
continues. Evidence: `artifacts/m5-evidence.md` + `artifacts/m5-logs/` (incl. `SHA256SUMS`).
Home Screen with icons confirmed on screen by the user after unlocking (2026-12-25, ~11:50 UTC) —
"visible Home Screen" and "touch" gates met. Observed: background is pure black and UI is very
slow (~"3 fps" user-reported) — consistent with the `gpu=2d` CPU-compositing fallback with no
KVM/Mali 3D path yet; both are M6 items (GPU record + wallpaper layer). Remaining open gate:
clean return to Origin (`phone return`, user confirmation required first). Evidence:
`artifacts/m5-evidence.md` + `artifacts/m5-logs/` (incl. `SHA256SUMS`).

Gate, in this order: boot markers → first frame → visible Home Screen → touch → clean
return to Android. Anything short of that is not "iOS boots".

## M6 — Then, and only then, the rest

1. Input correctness, brightness, battery/thermal, audio, Wi-Fi (no NAT).
2. GPU. This is the real research item: the vendor Mali driver is GLES/Vulkan, nothing is
   KGSL. Candidate order — (a) GLES host renderer that reads back into the guest frame,
   (b) `virglrenderer` on the vendor GLES driver with a guest Mesa `virgl`, (c) Metal via
   `metal2vulkan` on the vendor Vulkan driver, if the phone exposes one. Panfrost is not a
   shortcut: it has no in-tree MT6835 support and cannot be bound to a running kbase
   without unloading the vendor driver.
3. Takeover / standalone Treble last, if ever. Not needed for a first boot.

## What could stop this

| Risk | Effect | Mitigation |
|---|---|---|
| `xnuhost` needs a kernel detail MT6835 lacks | M1 fails | found cheaply, before any image work |
| No `udmabuf`/dma-heap suitable for frame handoff | 2D path needs a different buffer share | Mi A3 shipped 2D without udmabuf; check dma-heap names in M0 |
| Vendor HALs are HIDL-only or MTK-custom | bridges need new code | `treble.md` already has HIDL support; per-bridge work |
| SELinux blocks the daemon's devices | root daemon needs a domain/permissive workaround | temporary only, nothing persistent |
| Image build needs more disk/time than available | M4 stalls | WSL2 with a large disk, or a Linux box |
| Mali 3D has no viable route | iOS runs 2D only (slow UI) | acceptable interim; A55/A56 did the same |

## Immediate next action

M0. It needs root active for one read-only pass. Nothing is written to the phone, nothing
survives a reboot.

## Source and tracker refresh (2026-12-18)

Read-only refresh; no new phone writes, no builds, no tracker writes. Local copies updated:
`.claude/skills/iosonand-tracker/SKILL.md` (17,201 bytes, sha256
`8777f02015df33903c955a54118b77c77bb8fad0495f7dad9b15513655156ba2`) and
`~/.local/share/iosonand/cli.mjs` (82,268 bytes, sha256
`01bd473578a354824cecc6e137054adce4eec01860c5f15bf53d95d8d769e56c`).

### Tracker (hackios.appaiproxy.com)

- `status-get --device vivo-v50-lite-5g`: gles, gpu, touch all `in-progress` (gles/gpu details
  dated 2026-12-18: vendor GLES 3.2 verified on host, first boot plan `gpu=2d`, no iOS frame).
- `porting --codename V2440`: 0 records. `references --chip MT6835`: only `vivo-v50-lite-5g` and
  `xiaoxin-pad-12-1-2025` (Lenovo tablet, same chip; no port record).
- `gpu-get`: chip `Mali-G57 MC2`, family `Mali Valhall (JM)`, `gpu_driver: Panfrost` (chip-table
  label, not present on V2440), no accel record, no GPU issues. `components mali|panfrost` empty.
- `gpu-issues`: no V2440/vivo/G57 issue. Closest MediaTek entries: #40 `poco-x8-pro` black UI
  before GPU compositing (Mali-G720 Panthor not initialized, open, 2026-12-17); `vivo-v27-5g`
  small glyph striping (open, VirtIO-GPU Venus). Counts: black-ui 8 (4 open, 3 fixed,
  1 workaround), white-widgets 2 (both fixed), gpu-fault 1 open, artifacts 13 (4 open), slow 9
  (6 open), crash 5 (1 open), other 2 fixed, out-of-memory 0.
- `references --gpu "Mali-G57 MC2"` lists 11 devices. Useful prior art:
  - `a22-5g` (Galaxy A22 5G, Dimensity 700 MT6833, Mali-G57 MC2): custom XNU kernel with an
    in-kernel Mali-G57 driver + Mesa Panfrost; GLES about 60 fps in normal use, Metal
    experimental 18-28 fps; launchd/backboardd/SpringBoard boot with Android kept. Not hosted
    and needs a custom kernel/boot path (not usable under V2440's locked bootloader).
  - `redmi-note-11-pro` (`viva`, Helio G96 MT6781, Mali-G57 MC2): `Nik300/viva-gpu` (Mesa 26.2.6
    Gallium Panfrost + AIR->NIR/Valhall compiler; `VivaGPUAccelerator` kernel driver on
    `ios-viva`) renders the whole UI at ~37 fps on a heavy home-screen swipe; custom XNU.
  - `realme-8i` (MT6781, Mali-G57 MC2): Open Mapple (Panfrost + `mapple_gpu_mali` +
    `MappleGPU` kernel driver), bare-metal XNU, iOS 18.7.10 WIP.
  - `moto-g31` (Helio G85, Mali-G52 MC2), `pixel-6a`, `pixel-7-pro`, `pixel-9-pro`, `note8`,
    `s20`, `s21-ultra-5g`, `s21-plus`, `redmi-note-9`, `a51`: Panfrost/Panthor/PanVK routes on
    custom XNU/iKernel kernels, mostly not hosted or not on a locked bootloader.
  - `vivo-v27-5g` (Dimensity 7200 MT6886, Mali-G610 MC4): **FuniOS** (`QLEDAndroid/FuniOS`, a
    fork of OneiOS; HEAD `72486b5e`, 2026-12-15) is the closest hosted, locked-bootloader
    reference. It runs iOS 27.0.1 in `session-mode=takeover` with temporary root (ReSukiSU), no
    KVM, no partition flashes, on Android 15/FuntouchOS 15. Boot, touch, haptics, audio,
    Wi-Fi/Safari and VP9 decode work; UI is capped at ~7-10 fps under load by non-KVM hosted
    overhead. GPU is `virtio-gpu` Venus (`runtime/xnuhost/src/gpu3d_venus.rs`), which dlopens the
    vendor `/system/lib64/libvulkan.so` (Vulkan 1.3 on G610), imports dma-bufs through
    `VK_EXT_external_memory_dma_buf` + `VK_KHR_external_fence_fd`, and uses `/dev/dma_heap/system`.
    It also uses `oneios-display` AHB, profile `profiles/host-vivo-v27-mt6886.toml`, and sysfs
    paths for vivo touch/thermal/battery/audio/camera plus documented non-KVM findings.
- New skill guidance adds categorized `repo-lineage` (`--kernel/--boot/--gpu/--drivers/--app/
  --tools/--reference`) and device metadata hygiene. We are maintainer (not admin) of
  `vivo-v50-lite-5g` and both viOS repos. Device metadata still has `family=unknown`,
  `base=other`, and `main_repo`/`main_fork_id` pointing at the pre-rename fork
  `hamzaphone34861-ship-it/viOS` / 778 (admin-only fields; 778 delete still pending admin).
  Proposed writes wait for the user's yes (`updates: ask`).

### Upstream OneiOS and iOSPlus10

- `akshaynexus/OneiOS` HEAD `dbc9655bc15f` (2026-12-18), latest release **OneiOS runtime 0.1.96,
  OneOS 0.5.197** (tag `v0.1.96`; assets runtime 0.1.96 arm64, oneios-tool 0.1.96 android-arm64,
  OneOS APK 0.5.197). Highlights: Galaxy S25 Gunyah engine selection/preflight; faster release
  builds; hosted kernel pins unchanged (24A446/24B156); no automated suites or phone boots
  claimed for this release.
- Our fork `HelloGuyWhoSeesThis/OneiOS` stays pinned at `4e84f122` (2026-12-13, gate commit).
  Upstream is 559 commits ahead of the fork base `645671bc` (300 files in the API compare). Most
  changes are flagship/iKernel/native-VM/iOS 27.3/Adreno work. No MediaTek or Mali host row was
  added upstream; upstream still has no `/dev/mali0` 3D host path.
- Hosted-general changes in `docs/booter.md` / the hosted README: `session-mode=takeover` is now
  accepted on any phone with an "untested" warning (2026-12-18) and `--host-info` reports it;
  identity profile options (`identity-serial`, etc.); non-PAC emulation; 4096-byte boot-args on
  hosted kernels with patch 0130; hosted patches through 0130 (0127 data-vfs-protection, 0128
  display-relbuf-info + AppleKeyStore, 0129 container map/dataprotect, 0130 boot-line-4096).
  None changes the V2440 first-boot recipe (`session-mode=hosted`, `gpu=2d`,
  `hw-backend=treble`). Rebase onto 0.1.96 is an option for M2/M4, not required now; re-run the
  M1 gate if the fork moves.
- New upstream `docs/port-handoff/*` and `docs/port-handoff/small-ports.md` are iKernel-focused;
  `docs/references.md` still lists Panfrost-on-Darwin / a Mali XNU driver as read-only ideas only.
- `akshaynexus/iOSPlus10` HEAD unchanged at `146e8894` (2026-10-28). Its bootlog/panic/USB docs
  (0367 bootlog on userdata, 0360 panic over USB, USB network) remain NEGRONI/NE2211-specific
  references; do not copy partition layouts (they write userdata and are not for V2440).

### Effect on this plan

- M1/M2 stay as written on the pinned fork. Track upstream 0.1.96 as a later rebase candidate;
  do not bump the pin without re-running the gate.
- M0/M3 add read-only probes for the V27-style route: `/system/lib64/libvulkan.so`, the vendor
  Vulkan HAL/ICD, its Vulkan API version/extensions (`VK_EXT_external_memory_dma_buf`,
  `VK_KHR_external_fence_fd`), `/dev/dma_heap/system` and dma-buf import support. If present,
  port FuniOS's `gpu3d_venus` host backend or compare it with the vendor GLES readback route.
- M6 GPU candidates: (a) vendor GLES 3.2 host renderer with readback (verified on host),
  (b) `virglrenderer` on vendor GLES with guest Mesa `virgl`, (c) `virtio-gpu` Venus through the
  vendor Vulkan driver (proven on FuniOS V27/G610), (d) Metal via `metal2vulkan` on vendor Vulkan
  if exposed. Panfrost/custom XNU kernel drivers (VivaGPUAccelerator, a22-5g in-kernel Mali,
  MappleGPU) require a custom kernel/boot path, which the locked V2440 bootloader rules out.
- The tracker's `gpu_driver: Panfrost` label is wrong for V2440; do not record a `gpu-set` accel
  record until an actual GPU path is measured on the phone. Proposed tracker edits stay pending
  user approval.

## M0 / early M3 read-only inventory (2026-12-23)

Root read-only survey captured in [`docs/hw-inventory-v2440.md`](hw-inventory-v2440.md)
(unprivileged survey would miss `/proc/config.gz`, `/proc/bus/input/devices`, DRM sysfs and
the backlight max). Key facts for the plan:

- Kernel 5.15.197, page 4096, `CONFIG_ARM64_VA_BITS=39`; `USERFAULTFD=y` but
  `unprivileged_userfaultfd=0`; `MEMFD_CREATE=y`; binder/binderfs, ashmem, `DMABUF_HEAPS=y`,
  `INPUT_EVDEV=y`; no `CONFIG_UDMABUF`, `CONFIG_ION`, `CONFIG_DRM_PANFROST`,
  `CONFIG_DRM_MALI`, `CONFIG_DRM_MEDIATEK` line in `/proc/config.gz`.
- `/dev/dri/card0` exists (no `renderD128`), `/dev/mali0` exists, no `/dev/udmabuf`,
  17 `/dev/dma_heap` entries including `system` and `system-uncached`; `/dev/binder`,
  `/dev/hwbinder`, `/dev/vndbinder` and `/dev/ashmem` exist.
- DRM `card0-DSI-1`: `connected`, `enabled`, `dpms On`; `modes` lists 4× `1080x2392`
  (no refresh-rate suffix exposed). Panel timings still open.
- Input: 8 evdev devices `event0..event7`; `event4` = `vivo_ts` (candidate primary
  touchscreen), `event3` = `vivo_ts_fp`, key/headset/prox/fingerprint devices on the rest.
- Backlight: no `/sys/class/backlight`; `/sys/class/leds/lcd-backlight` with
  `max_brightness=3515` (brightness 1445 at capture). Battery sysfs present; 37 thermal
  zones; AIDL `android.hardware.sensors` v1 multi-HAL.
- VINTF: HIDL-heavy (audio 7.1, thermal 1.0/2.0, graphics allocator/mapper 4.0, wifi 1.6,
  camera 2.6, …) plus AIDL composer3 v1, light v2, vibrator v2, power v3, health v1,
  sensors v1, wifi supplicant/hostapd, fingerprint v2, usb v1.

Status: **M0 inventory captured**; **M3 bridge survey done** read-only/passive with OneiOS
0.1.114 tools (`docs/m3-bridge-survey-v2440.md`): `hw-backend=treble` recommended
(battery via AIDL health works, thermal falls back to sysfs, haptics AIDL v2 caps `0x0`),
no Gunyah/KVM, no `kgsl-3d0`/`udmabuf` (GPU 2D-first), `brightctl` misses the
`lcd-backlight` LEDs path, QRTR absent, `wifictl status/p2p` work via AIDL supplicant,
`getevent -lp event4` read `INPUT_PROP_DIRECT` + 10 MT slots + X 10799 / Y 23999.
`bridgectl cpu` reports `isa=armv8.1/8.2-nopac`: **no hardware PAC**, so M4 needs an
arm64 iOS image (e.g. 16.5 20F66) or PAC-lowered userland. No KMS write, no evdev event
read/grab, no GPU context, no kernel load attempted. Any DRM/KMS modeset/page-flip or
kernel module load still needs explicit owner approval first.

### A3/A4 launcher status

- A3 (`0.2.0-a3`, protocol 3, CI run `51151713938`) is installed and verified on the V2440
  in both unprivileged fallback and rooted KazeSU modes (`docs/app-milestone-a3.md`).
- A4 (`0.3.0-a4`, versionCode 4, daemon `0.2.0` protocol 4, CI run `51396246785`) is
  installed and verified on the V2440 rooted: fixes the probe-reply pid display bug, adds a
  Status button, and extends the read-only probe with input devices/binder/ashmem/backlight
  max (7 lines; on phone `input_devices` = 8 devices, `backlight_max=3515`). See
  `docs/app-milestone-a4.md`, `docs/probe-protocol.md`.
- A5 (`0.4.0-a5`, versionCode 5, daemon `0.3.0` protocol 5) source + host checks done:
  fixes the `selinux_context` trailing NUL and adds probe fields `input_caps` (read-only
  evdev capability ioctls), `backlight_brightness`, `battery_capacity`/`battery_status`,
  `thermal_zones`, `vintf_manifests` (9 probe lines); 18 host tests + self-test + Gradle
  build pass. CI/APK install pending (`docs/app-milestone-a5.md`).
- A8 (`0.6.0-a8`, versionCode 8, daemon `0.5.0` protocol 7): app-driven iOS session. The
  launcher's Session status / Start iOS / Return to Origin buttons send `ios.status` /
  `ios.start` / `ios.stop`; viosd runs the staged root script `oneios_root.sh`
  (`status`, `switch <versionCode> 1`, `return`) - the same contract as the host tool's
  `phone status/switch/return` - and parses its `@@` lines (`@@REFUSED`/`@@OK switch`,
  `switch.log` epoch fallback, `@@OK return nothing|started`). Local build (WSL cargo +
  NDK 28.2 + Gradle with the project keystore); APK installed in place without launching
  the session. On-device test pending KazeSU root re-apply. Returning from inside iOS is
  the built-in Volume Up + Volume Down 3 s chord (switch watcher's `getevent` reader ->
  `session/return.request` -> `oneios_return.sh`), not the app's Origin-side button. See
  `docs/app-milestone-a8.md`.
- KazeSU allowlist now has a persistent `com.vios.launcher` entry granted through the
  manager UI; root itself is still temporary per boot.
