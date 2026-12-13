# Getting iOS to boot on the vivo V50 Lite 5G — milestone plan

Target: **V2440 / MT6835 (Dimensity 6300) / Mali-G57 MC2**, Android 16, locked bootloader,
temporary root only. Approach: OneiOS hosted XNU (`xnuhost`), `session-mode=hosted`,
`gpu=2d` first.

Status of this document: **plan only.** Nothing below is done yet. Each milestone names the
log line or artifact that would prove it; until that exists, the tracker stays as it is.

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

## M5 — First hosted boot, 2D

Staged runtime + image in `/data/local/tmp`/the app's stage dir, `session-mode=hosted`,
`gpu=2d`. Watch `phone log --follow --markers`.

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
