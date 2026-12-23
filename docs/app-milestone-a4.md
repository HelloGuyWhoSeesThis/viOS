# App Milestone A4 — Status Identity Fix, Status Button, Richer Read-Only Probe

**Status:** source + local host checks complete (2026-12-23). CI build and on-device
verification on the V2440 are pending (section at the end).

A3 was verified on the phone first; see
[`docs/app-milestone-a3.md`](app-milestone-a3.md) for the captured unprivileged/rooted
evidence. A4 fixes the one launcher bug that evidence exposed and extends the same
read-only probe.

## What A4 adds

### Launcher (`com.vios.launcher`, `0.3.0-a4`, versionCode 4)

- **Fix status/identity clobbering.** `MainActivity` now remembers the daemon identity
  (`pid`, `uid`, `root`, SELinux context) from replies that carry the full facts
  (`hello`/`status`). A `probe` reply has no `pid`, so A3's `describe()` rendered
  `pid 0, …`; A4 keeps the last known pid and only fills the identity from `probe` if no
  full reply has arrived yet. After Probe the status line stays e.g.
  `daemon: running` / `pid 16733, uid=0 context=u:r:ksu:s0, root, stub`.
- **New `Status` button** sends `{"cmd":"status"}` and logs the refreshed facts plus
  `identity| …`. Button rows are now: Start/Stop, Ping/Status, Probe/Copy log, Clear log.
- Version/subtitle/labels updated to milestone A4; A2/A3 behavior is unchanged
  (`su -c` launch, uid/context reporting, unprivileged fallback, Stop/destroy suppression,
  read-only probe, log copy).

### Daemon (`viosd` 0.2.0, protocol 4)

- `probe` extended (still strictly read-only):
  - `input_nodes`: sorted `/dev/input` entry names (no `/dev` node is opened).
  - `input_devices`: records parsed from `/proc/bus/input/devices` (`name`, `handlers`,
    `event`); text file read only, records without a name dropped, file order preserved.
  - `present` gains `binder`, `hwbinder`, `vndbinder`, `ashmem`, `proc_config_gz`.
  - `backlight_max`: trimmed `/sys/class/leds/lcd-backlight/max_brightness` (text read,
    `null` if unreadable).
  - Events grow from five to seven `probe:` info lines; reply message is unchanged.
- Protocol bumped `3 -> 4`; `hello`/`status`/`start`/`stop`/`shutdown` unchanged.
- Exact schema, event lines and safety properties: [`docs/probe-protocol.md`](probe-protocol.md).
- `--self-test` also checks that `probe` stays read-only and leaves state `idle`.

## Safety

- Safety rule (AGENTS.md) unchanged: no partition/NVRAM/persist writes, no KMS/DRM
  modeset, no unlock/reflash/remount, no destructive `/data` writes.
- A4's new probe reads two fixed text files (`/proc/bus/input/devices`,
  `/sys/class/leds/lcd-backlight/max_brightness`), `stat`s five more fixed paths and lists
  `/dev/input` directory entries; it opens no device node (`/dev/input` is read as a
  directory only), reads no evdev events and writes nothing.
- Still no XNU, no image set, no GPU context, no elevation: root is whatever KazeSU gives
  the daemon process; the app only reports the daemon's own uid/context.

## Local checks (2026-12-23)

```powershell
Set-Location E:\ViOS\daemon
& "C:\Users\hamza\.cargo\bin\cargo.exe" +stable-x86_64-pc-windows-gnu test
& "C:\Users\hamza\.cargo\bin\cargo.exe" +stable-x86_64-pc-windows-gnu run --quiet -- --self-test

Set-Location E:\ViOS\app
.\gradlew.bat :launcher:assembleDebug --offline
```

- Rust: **16 passed** (13 lib + 3 bin), 0 failed; new tests
  `parse_input_devices_reads_names_handlers_and_event`,
  `parse_input_devices_skips_records_without_name` and
  `parse_input_devices_takes_name_verbatim_between_quotes`.
- `viosd --self-test`: **PASS** (15 checks, including probe read-only/idle check).
- Android: `:launcher:assembleDebug --offline` → `BUILD SUCCESSFUL`.
- These are host checks only; on-device A4 behavior is still unverified.

## CI / On-device verification (pending)

1. Push to `master`, let `.github/workflows/build-app-v2440.yml` build the signed
   `vios-launcher-a4-debug-apk`, and record the run id.
2. Install the A4 APK in place (`adb install -r`), confirm `versionName=0.3.0-a4`,
   `versionCode=4`.
3. Start (rooted via KazeSU) → expect `viosd 0.2.0 starting (protocol 4, …)` and
   `identity| rooted uid=0 context=u:r:ksu:s0`.
4. Press `Status` → `reply| status: state=running` and identity line.
5. Press `Probe (read-only)` → seven `probe:` lines, including
   `probe: input_nodes=[event0,…,event7] input_devices=[mtk-kpd=event0;…;vivo_fp=event7]`
   and `probe: binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515`;
   status line must keep the real pid (not `pid 0`).
6. Stop → `daemon exited (code 0)`, no orphan; no `FATAL EXCEPTION`.

## Limits

- `probe` still checks presence/readability only; it does not open evdev or DRM nodes,
  query Vulkan/GLES versions, read kernel config contents, or test any bridge.
- Input device names are emitted raw as read from `/proc` (no unescaping); only the JSON
  array (not the human-readable event line) is authoritative if a name contains `;` or `=`.
- A4 remains a stub: no XNU, no image set, no device access.
