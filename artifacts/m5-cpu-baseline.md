# M5 CPU baseline + performance A/B plan (V2440, iOS 27.2.1 / 24B156, gpu=2d)

- Date: 2026-12-25 (same session as `m5-evidence.md`).
- Source log: `artifacts/m5-logs/xnuhost.log` (7,373 lines, pulled from
  `/data/local/tmp/oneios/session/xnuhost.log`).
- OneiOS fork: `~/OneiOS` (HelloGuyWhoSeesThis), commits landed this session below.

## What this documents

`m5-evidence.md` recorded the user's visual report: Home Screen reachable but
"very slow (~3 fps)". This note turns that into a **measured root cause** from
the guest's own `oneios-cpu` telemetry, and records the host-table fix + a
measurable A/B plan. Nothing here is a phone claim; it is log-derived.

## Baseline: the guest is CPU-pinned, the UI is starved

From `xnuhost.log` (guest `oneios-cpu` / `oneios-cpu-sys` 10 s samples):

- **vCPU layout** (line 65): `6 E + 2 P vCPUs on the host's 6 E + 2 P cores;
  each vCPU ... on one core (cpu-pin=1)`. So 8 vCPUs, each pinned to one host
  core. MT6835 = 2×A76 (P) + 6×A55 (E).
- **Total guest CPU is at the ceiling every sample**: the `oneios-cpu` "all N%"
  sum reads **799–800%** (8 vCPU × 100 %) in samples at log lines 1443, 1506,
  1581, 1673, 1771, 1826, 2016, 2214 — i.e. the guest has **no CPU headroom**.
- **SpringBoard is starved**, not the cause: `SpringBoard[34]` shows only
  **8–24%** across the samples while background daemons fill the cores:
  - `logd_helper[107]` 68–131% (log flooding; worst single hog),
  - `lsd[131]` 77–121%, `identityservicesd[60]` 87–99%,
  - `audiomxd[124]` 72%, `CommCenter[97]`, `routined[37]` 110%,
  - `kernel_task[0]` a constant 20–28 % (host-side syscalls/scheduling).
- **cameracaptured[65] is anomalous**: ~27 % in one sample, and it is the
  process the guest's own VM diagnostic names repeatedly —
  `vm: host_statistics64() count is larger than expected (actual:104 >
  HOST_VM_INFO64_COUNT:62). This is most likely a bug in cameracaptured [65]`
  (log lines 1398, 1515, 1753, 1826, 1833, 2016, 2189, 2232, 2259, 2280, 2303,
  2342). It is hammering `host_statistics64` abnormally — a hot retry loop,
  the same class of spin as S24 issue #28 (cameracaptured spinning on a
  gpu-less Metal config, fixed upstream in OneiOS PR #165 / docs/switches.md).

**Conclusion (log-derived):** at ~3 fps, the UI is not slow because of the 2D
compositor alone — it is slow because the 8 vCPUs are pinned at ~800 % by a
background-daemon storm, and SpringBoard is scheduled onto whatever cores are
free, without the P vCPUs ordered onto the fast A76 cores. `ONEIOS_CPU_FAST_FIRST`
and a camera-disable are both missing from this boot.

## The host-table fix landed this session (OneiOS fork)

Commit **`e3a9ba54`** — `V2440 (vivo-v50-lite-5g): lift the CPU pinning + stop
the cameracaptured spin`. The V2440 row in `oneios-phone/src/host.rs` and its
mirror `runtime/bridges/hw/host_device.rs` (kept in sync by
`host::tests::table_matches_the_bridges`) went from `env: &[]` / no boot-args to:

| field | before | after | rationale (log) |
|---|---|---|---|
| `env` | `&[]` | `ONEIOS_CPU_FAST_FIRST=1, ONEIOS_CPU_PIN_CORE_CTL=1` | order the 2 P vCPUs onto the A76 cores first; matches every other major row |
| `config` | — | `display-ack=send` | keeps the guest tick on the 1/hz grid; faster than the per-frame `=done` copy |
| `config` | — | `boot-args-add=oneios-disable-jobs-add=com.apple.cameracaptured` | removes the `host_statistics64` retry loop (S24 #28 / PR #165; 0133-restore-camera-daemon.patch skips the restore when it is in the disable list) |

`devices.json` was regenerated because the `vivo-v50-lite-5g` entry was missing.
`cargo check` + `cargo test -p oneios-phone`: green except one pre-existing item,
fixed next.

Commit **`c93dfd67`** — `oneios-phone kb: include the classes record in
sources()`. `kernel/prelink` gained a 7th named record, `classes-{build}-v54.json`
(commit `7c638f0e`), but `kb::sources()` still listed only six, so it returned 8
while `kb::tests::every_build_has_its_records` expects 9 (six named + classes + the
two shared `match/fixtures` filesets). Added the record; `is_file()` guards it.
**`oneios-phone` is now 96/96 green.**

Both commits are local on the fork (`main` is 3 ahead of pushed `origin/main`
`e538fd77`: `24f25bdb` → `e3a9ba54` → `c93dfd67`). Push pending user awareness.

## Measurable A/B plan (to run on the phone, root + user yes required)

Method: after each step, capture the same three signals from
`artifacts/m5-logs/xnuhost.log` and compare. Target metrics:

- **fps**: guest frame interval → p50 / p95 ms (the compositor's per-frame
  cadence). Baseline ~333 ms p50 (~3 fps).
- **CPU ceiling**: the `oneios-cpu` "all N%" sum — baseline pinned 799–800 %.
- **SpringBoard share**: `SpringBoard[34]` % per sample — baseline 8–24 %.
- **cameracaptured warnings**: count of `host_statistics64 ... bug in
  cameracaptured` lines — baseline ~12 in the captured window.
- **thermal**: host SoC °C (M5 capture: 46–49 °C) and any guest thermal
  throttle.

| # | config | change from baseline | expected delta |
|---|---|---|---|
| A0 | M5 as booted | — (baseline) | ~3 fps; 800 %; SB 8–24 %; camera warnings ~12 |
| A1 | + `e3a9ba54` host row | `cpu-fast-first` + `pin-core-ctl` + `display-ack=send` + camera-off | CPU ceiling well under 800 % (P vCPUs on A76; camera loop gone); SB share up; camera warnings → 0; fps up |
| A2 | A1 + native-res guest frame | verify guest frame/panel mode = native panel, not a downscaled logical display | S24 history: a hosted 720p mis-scale caused lag; correct the guest frame width/height to the panel's mode. fps up further |
| A3 | A2 + sapd re-sign repack | M4 `image sapd-patch`/`sapd-place` re-registers the 2-ent sapd CDHash (from `24f25bdb`, via `addonmerge::finish`→`hash_list`) into `owner-trust.json` + `manifest.json` + `data.seed` | the M5 AMFI kill loop ends; `sapd` stays up; `logd_helper` log flooding drops → CPU ceiling drops further |

A1 is a host-table change only (no phone write) and is the first thing to A/B.
A2/A3 need the on-device session (KazeSU re-applied + explicit user approval) and,
for A3, the M4 image repack.

## Blocked (needs phone root + user yes; offline work continues)

- **On-device A/B** (A1–A3): KazeSU root was lost at the M5 fail-safe reboot;
  re-applying root + starting a session is a `/data`-surviving change → ask first.
- **M4 image repack** (A3): host-side `oneios-tool` pipeline; `out/` x86-64
  `oneios-tool` exists in WSL but the aarch64-linux-android target that runs on
  the phone is what applies it. The authoritative sapd CDHash must come from the
  pipeline's `hash_list` (the re-sign hash is not byte-reproducible), not
  hand-registered.
- **Push** of `24f25bdb` / `e3a9ba54` / `c93dfd67` to the fork.
- Tracker: no `gpu-set` yet (record still `accel: null` — only with observed
  GPU evidence, per prefs).
