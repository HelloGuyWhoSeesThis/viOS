# App milestone A1 — Kotlin launcher + unprivileged daemon stub

Status: **built in CI** (workflow [`build-app-v2440.yml`](../.github/workflows/build-app-v2440.yml)).
Not yet installed or run on the phone.

## What A1 is

The first Android deliverable on the way to the app:

| Piece | Path | What it does |
|---|---|---|
| Launcher UI | `app/launcher/src/main/kotlin/com/vios/launcher/MainActivity.kt` | one screen: device facts, daemon state, Start / Stop / Ping / Clear, timestamped log |
| Android project | `app/` (`settings.gradle.kts`, `gradle.properties`, wrapper 8.13, AGP 8.13.2, Kotlin 2.1.21) | builds `com.vios.launcher` (`launcher-debug.apk`) with compileSdk/targetSdk 36, minSdk 29 |
| Daemon | `daemon/` (`viosd` 0.1.0, Rust, MIT crates `serde`/`serde_json`) | JSON-lines state machine on stdin/stdout |
| Packaging | `libviosd.so` in `jniLibs/arm64-v8a/` | CI renames the cross-compiled `viosd` to `libviosd.so` so AGP packages it; `useLegacyPackaging` extracts it to `nativeLibraryDir` as a real executable |

A1 is a **stub**. It loads no kernel, no image set, no device node, writes no file and
asks for no root. "Start" moves a state word from `idle` to `running` and says so.

## Channel: stdio JSON lines

The app spawns `libviosd.so --stdio` from its `nativeLibraryDir` (no root, same uid as
the app) and writes one JSON object per line to the child's stdin; the daemon writes one
JSON object per line to stdout (stderr is merged in, and non-JSON lines are shown as
plain `daemon| ...` in the log).

Why pipes and not a socket:

- **No permissions.** No `INTERNET` for a loopback port, no shared path to traverse.
- **Parent-death.** When the app dies the pipe closes, the daemon sees EOF and exits.
  There is no orphan to track down.
- **SELinux is unproven either way.** Whether the daemon's future `u:r:ksu:s0` domain can
  open `/dev/dri/card0`, `/dev/mali0` or evdev is not tested yet; a socket between two
  untrusted domains would just add a second unknown. `su -c` keeps stdin/stdout as the
  channel, so A2 changes the spawn, not the protocol.

Protocol (v1):

| App -> daemon | Daemon -> app |
|---|---|
| `{"id":1,"cmd":"hello"}` | reply with `data`: name, version, protocol, pid, uid, root, arch, stub, state, ios_data_dir, ios_data_image |
| `{"id":2,"cmd":"start"}` | `log` events (`start requested`, `milestone A1: stub - no XNU, no image set, no device access`, iOS data read-only check, `state=running (stub)`) then reply `state=running` |
| `{"id":3,"cmd":"stop"}` | `log` event (`stop requested (was running)`) then reply `state=idle` |
| `{"id":4,"cmd":"status"}` | reply with the same `data` as `hello` |
| `{"id":5,"cmd":"shutdown"}` | reply, then exit 0 |

The **Stop daemon** button sends `shutdown` (it ends the daemon process, which is what
stopping means in A1); `stop` is the session-level idle transition, covered by the unit
tests and `--self-test`, and becomes the button's job once the daemon stays up across
sessions (A2).

A reply is `{"id":..,"cmd":..,"ok":bool,"state":"idle"|"running","message":"..","data"?}`.
An event is `{"event":"log","level":"info"|"warn","line":".."}`. Unknown commands get
`ok:false` and do not exit. EOF on stdin exits 0. Request lines over 64 KiB are drained and dropped without being buffered (so one unterminated line cannot exhaust memory).

## What it proves, and what it does not

Proved by CI on every push to this path:

- `cargo test` (10 tests: 7 protocol/state + 3 bounded line reader) and `viosd --self-test` pass on the host (also run locally on Windows with rustc 1.100.1: 10 passed, self-test PASS).
- `viosd` cross-compiles for `aarch64-linux-android` (API 29 linker).
- The debug APK builds and contains `lib/arm64-v8a/libviosd.so` (the workflow checks
  the APK listing).

**Not proved yet** (needs the phone, after the owner agrees to install the APK):

- that the app installs and opens on V2440;
- that the app's uid may `exec` the extracted `libviosd.so` from `nativeLibraryDir`
  (standard Android behavior for packaged native code, but nothing here has run it);
- anything about root, SELinux domains, devices, XNU, iOS or graphics.

The daemon's facts are read-only and honest about failure: `/data/iOS_data` is reported
"absent or not readable" when the `stat` fails, because a denied stat is not proof of
absence.

## Safety

- No permission is declared in the manifest (besides the launcher intent).
- No root, no `su`, no device node, no `/data` write, no network, no bootloader/partition
  access.
- Installing the APK is persistent (it survives a reboot) and is the user's decision; it
  installs as an ordinary user app and is removed by uninstalling it.

## Build

CI: run **Build ViOS launcher (V2440)**; download `vios-launcher-a1-debug-apk`.

Locally (needs Android SDK 36, JDK 17, and Rust only if the daemon should be inside):

```sh
cd daemon && cargo test && cargo run -- --self-test
cargo build --release --target aarch64-linux-android   # NDK linker env vars as in the workflow
cp target/aarch64-linux-android/release/viosd ../app/launcher/src/main/jniLibs/arm64-v8a/libviosd.so
cd ../app && ./gradlew :launcher:assembleDebug
```

Without the `cp`, the APK still builds; Start then logs `daemon missing` and points at
the CI build.

## Milestone A2 — KazeSU launch and runtime identity

Launcher starts the same `libviosd.so --stdio` through `su -c`, with the executable path
shell-quoted. Pipes remain the newline-delimited JSON transport. Daemon protocol v2 adds
read-only `selinux_context` from `/proc/self/attr/current` alongside effective `uid`
from `/proc/self/status`; hello/status show both in the log and status. Root is claimed
only when daemon data reports `uid=0` and `root=true`.

If `su` cannot be spawned or exits without a JSON handshake (missing, denied or grant
error), the launcher logs `root unavailable: grant this app root in KazeSU and retry for
a rooted daemon` and falls back to spawning the daemon directly, unprivileged, as in A1.
Stop/destroy suppresses that fallback. KazeSU grant prompts and actual device identity
(e.g. `uid=0 context=u:r:ksu:s0`) still require device verification; do not infer a
domain name until the device reports it. No device nodes, persistent writes, or XNU
loading are part of A2.

Local checks (2026-12-18): `cargo +stable-x86_64-pc-windows-gnu test` in `daemon/`
passed 7 lib + 3 bin tests; `.\gradlew.bat :launcher:assembleDebug --offline` in `app/`
succeeded. On-device verification still needed: grant/deny behavior, confirm daemon
identity, exercise hello/start/stop/shutdown and verify pipe EOF cleanup.

## Next (A2 device verification)

- Install the A2 APK (owner's yes) and read the log: does `hello` echo back pid/uid plus
  SELinux context, does `start`/`stop` flip the state, does `shutdown` exit cleanly, and
  does a denied KazeSU grant fall back unprivileged without claiming root.
- Then the first privileged step, still a stub: start the same daemon through KazeSU
  (`su -c`) and report the uid/context it actually gets, read-only.

## Evidence (2026-12-18)

- CI run `50380229730` on `e34a009` (workflow `build-app-v2440.yml`): all steps green.
  - host tests: `7 passed` (`lib`) + `3 passed` (`main`), `PASS self-test: 0 check(s) failed`
  - cross-compile: `viosd: ELF 64-bit LSB pie executable, ARM aarch64, dynamically linked,
    interpreter /system/bin/linker64, for Android 29, built by NDK r28c (13676358), stripped`
  - APK listing: `lib/arm64-v8a/libviosd.so` 449640 bytes uncompressed
  - `launcher-debug.apk` sha256 `bf3c2f4e5a25bd112906978336ba2886544bb17574650348a376cd3a92c88b5b`
    (matches the downloaded artifact)
- Downloaded (gitignored) to `artifacts/a1-apk/app/launcher/build/outputs/apk/debug/launcher-debug.apk`.
- **Not installed on the phone yet.** Nothing in A1 has run on the V2440.

## On the phone (V2440, 2026-12-18)

Installed from CI artifact run `50381909263` (`9fe01f9`), sha256
`093e596f0c02d6fcab8814b03a0a00c5591b7f092bf83f5415d78607659057a4`:

- `adb install -r` -> `Success`; `dumpsys package com.vios.launcher`: versionName
  `0.1.0-a1`, `primaryCpuAbi=arm64-v8a`, `targetSdk=36`.
- `libviosd.so` extracted to `/data/app/.../lib/arm64/libviosd.so`, 449640 bytes,
  `-rwxr-xr-x system system`.
- App opens, no `FATAL EXCEPTION` in logcat. Screen shows: `device vivo V2440 (V2440)`,
  `android 16 (API 36)`, `abi arm64-v8a`, `page 4096 bytes`, `iOS data present`,
  `launcher 0.1.0-a1 (A1)`.
- **Start daemon**: log shows `spawned libviosd.so (...)`, `app| hello (#1)`,
  `daemon| viosd 0.1.0 starting (protocol 1, pid 8101, uid 10713, stub)`,
  `reply| hello: viosd 0.1.0, protocol 1, stub (no XNU)`; status becomes
  `daemon: idle / pid 8101, uid 10713, unprivileged, stub`.
- **Ping (hello)**: repeated taps each answered with the same reply.
- **Stop daemon**: `app| shutdown`, `daemon| info: shutdown requested`,
  `reply| shutdown: bye`, `daemon exited (code 0)`; status `daemon: not running / exited`.
- Screenshots: `artifacts/a1-shot1.png` (launched), `a1-shot2-start.png` (after Start +
  Ping), `a1-shot3-stop.png` (after Stop).

Two things seen on the device and fixed in the next build: the Start button only sent
`hello` (state stayed `idle`; it now sends `hello` then `start`, so the state reaches
`running`), and the layout drew under the status bar (`fitsSystemWindows` added).

## Signing (debug builds)

CI signs with a project debug key so builds update in place (`adb install -r` works across
runs), instead of the runner's throwaway debug key:

- Key: RSA 2048, alias `vios`, `CN=ViOS debug`; stored in repo secrets `VIOS_KEYSTORE_B64`
  (base64 of the keystore) and `VIOS_KEYSTORE_PASSWORD`.
- `app/launcher/build.gradle.kts` uses it only when `-Pvios.keystore=...` is passed
  (plus `-Pvios.keystorePassword` and `-Pvios.keyAlias`); local builds without those
  properties keep using `~/.android/debug.keystore`.
- The workflow decodes the secret into `$RUNNER_TEMP` and prints `apksigner verify
  --print-certs` so the certificate is in the CI log.
- This is a **debug** key, not a release key; `*.keystore` / `*.jks` are gitignored.

## After the update (V2440, 2026-12-18 22:44)

CI run `50384035331` (`19aaf23`, first build signed with the project debug key,
`CN=ViOS debug`, APK sha256 `0bb03d3fb71fd4de6c894c4f4ea8a8b19c60e2956b4c5d162e6845753e52b04d`)
was installed once over the old throwaway-key build (uninstall + install, since the keys
differ). Repeating the whole flow on that build:

- Launch: title clears the status bar; facts unchanged (`vivo V2440`, API 36, arm64-v8a,
  page 4096, `iOS data present`).
- **Start daemon**: status `daemon: running / stub`; log shows `hello (#1)`, `start (#2)`,
  `viosd 0.1.0 starting (protocol 1, pid 15460, uid 10715, stub)`, hello reply, `start requested`,
  `stub - no XNU, no image set, no device access`,
  `iOS data: /data/iOS_data present, no ios.img (read-only check, nothing is written)`,
  `state=running (stub)`, `reply start: stub started; nothing is loaded`.
- **Stop daemon**: `shutdown (#3)` -> `shutdown requested` -> `reply shutdown: bye` ->
  `daemon exited (code 0)`; status `daemon: not running / exited`.
- No `FATAL EXCEPTION` in logcat. Screenshots `artifacts/a1-shot6-updated-start.png`,
  `a1-shot7-updated-stop.png`.
- Later updates can now use plain `adb install -r` (same signing key).
