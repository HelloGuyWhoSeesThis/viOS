# App Milestone A4 — Status Identity Fix, Status Button, Richer Read-Only Probe

**Status:** **verified on the V2440 on 2026-12-23** (CI run `51396246785`, commit
`446c43a`; APK `0.3.0-a4`, versionCode 4, sha256
`807587f9bb1bc772610df415ce5f4e540db9f0c80eca63736aa76c92f5445fd4`, signed `CN=ViOS
debug`, cert SHA-256 `8b1d941a…09cbc4`). Rooted launch, Status, 7-line Probe, the
pid-preserving status line, clean Stop and no `FATAL EXCEPTION` were captured on the
phone. Local host checks: 16 Rust tests, `--self-test`, Gradle build all pass.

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

## CI / On-device verification (V2440, 2026-12-23)

1. **CI:** `Build ViOS launcher (V2440)` run `51396246785` on commit `446c43a` completed
   green: host tests, aarch64 `viosd` build, APK build, `lib/arm64-v8a/libviosd.so`
   check (490376 bytes), artifact `vios-launcher-a4-debug-apk` (`launcher-debug.apk`,
   sha256 `807587f9bb1bc772610df415ce5f4e540db9f0c80eca63736aa76c92f5445fd4`,
   `apk-SHA256SUMS` matches). `apksigner verify --print-certs` reports `CN=ViOS debug`
   with SHA-256 `8b1d941acb2d84af58044f6cd3bcdbf6dcdb0272c1bf641b2a0fbc432709cbc4`
   (the project debug key, so the in-place update works).
2. **Install:** `adb install -r` → `Success` (in-place update from A3);
   `dumpsys package com.vios.launcher` shows `versionCode=4`, `versionName=0.3.0-a4`,
   `lastUpdateTime=2026-12-23 19:40:23`.
3. **Rooted start:** `Start daemon` (KazeSU allowlist still present) →
   `requested KazeSU for libviosd.so; waiting for daemon identity`,
   `viosd 0.2.0 starting (protocol 4, pid 25547, uid 0, stub)`,
   `identity| rooted uid=0 context=u:r:ksu:s0`,
   `reply| hello: viosd 0.2.0, protocol 4, stub (no XNU)`, run state `running`;
   `ps -A` shows `root 25547 … libviosd.so`; status line
   `daemon: running / pid 25547, uid=0 context=u:r:ksu:s0, root, stub`.
   Screenshot: `artifacts/a4-shot-rooted-start.png` (untracked).
4. **Status button:** tap `Status` → `app| status (#3)`,
   `identity| rooted uid=0 context=u:r:ksu:s0`,
   `reply| status: state=running`; status line unchanged (`pid 25547`).
   Screenshot: `artifacts/a4-shot-status.png`.
5. **Probe (read-only):** tap `Probe (read-only)` → seven `probe:` lines + reply,
   including
   `probe: input_nodes=[event0,event1,event2,event3,event4,event5,event6,event7]`
   `input_devices=[mtk-kpd=event0;mtk-pmic-keys=event1;mt6835-mt6377 Headset Jack=event2;vivo_ts_fp=event3;vivo_ts=event4;algo-prox=event5;goodixfp=event6;vivo_fp=event7]`
   and
   `probe: binder=yes hwbinder=yes vndbinder=yes ashmem=yes proc_config_gz=yes backlight_max=3515`.
   The status line kept `pid 25547` (the A3 bug is fixed; no `pid 0`).
   Screenshot: `artifacts/a4-shot-probe-rooted.png`.
6. **Direct protocol-4 capture:** ran the packaged `libviosd.so --stdio` as root with
   `hello`/`probe`/`shutdown` piped in (read-only) to capture the exact JSON:
   `artifacts/a4-direct-protocol4-output.txt`. It confirms the 13 `present` keys,
   8 parsed `input_devices` (names/handlers/event), 17 `dma_heap` entries,
   `backlight_max="3515"`, `unprivileged_userfaultfd="0"`, kernel release, and
   `read_only:true`. It also exposed an A2 residue: `selinux_context` from
   `/proc/self/attr/current` contains a trailing NUL, serialized as `"u:r:ksu:s0\u0000"`.
   The launcher display hides it (NUL renders invisibly), but exact JSON consumers see
   it; fix by trimming NULs in the daemon (tracked for the next daemon/app revision).
7. **Stop:** tap `Stop daemon` → `app| shutdown (#5)`, `shutdown requested`,
   `reply| shutdown: bye`, `daemon exited (code 0)`; status `daemon: not running /
   stopped`; `ps -A | grep -i viosd` empty; no `FATAL EXCEPTION` in logcat.
   Screenshot: `artifacts/a4-shot-stop.png`.

## Limits

- `probe` still checks presence/readability only; it does not open evdev or DRM nodes,
  query Vulkan/GLES versions, read kernel config contents, or test any bridge.
- Input device names are emitted raw as read from `/proc` (no unescaping); only the JSON
  array (not the human-readable event line) is authoritative if a name contains `;` or `=`.
- Known A2 residue still present in the 0.2.0 daemon: `selinux_context` ends in a trailing
  NUL (`u:r:ksu:s0\u0000` in JSON) because only whitespace is trimmed; fix in the next
  daemon revision (plus an assertion that no NUL is serialized).
- A4 remains a stub: no XNU, no image set, no device access.
