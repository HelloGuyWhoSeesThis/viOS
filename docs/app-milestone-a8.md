# App milestone A8 - app-driven iOS session (protocol 7)

Launcher `0.6.1-a8` (versionCode 9; `0.6.0-a8` = versionCode 8 plus the chord hint), daemon `viosd 0.5.0` (protocol 7). The ViOS app itself
starts, inspects and returns the hosted iOS session on the phone - no host `oneios-tool`
needed. Built, installed **without** launching the session (install-only, as requested);
on-device start/stop verification waits for KazeSU root to be re-applied (root is per-boot
and was lost in the M5 return's fail-safe reboot).

## What it adds

Three new daemon commands, run as the staged root script under
`/data/local/tmp/oneios` (the same verb contract the host tool's `phone status/switch/return`
use - `oneios-tool` `phone.rs` / `adb.rs`):

| command | script / check | meaning |
| --- | --- | --- |
| `ios.status` | `sh /data/local/tmp/oneios/bin/oneios_root.sh status` + the host's session check (`session/xnuhost.pid` is a live xnuhost) | read-only session state: `session_open`, `stage`, `ready`, `ready_detail`, `session`, `outcome`, `script_ok`, all `@@` lines |
| `ios.start` (optional `arg` = decimal versionCode) | `{busybox} setsid sh {ROOT_SH} switch <versionCode> 1` | preflight + detached hosted switch; without `arg` the installed OneOS app's (`com.fahadali.oneos`) versionCode is read with `dumpsys package` |
| `ios.stop` | `sh {ROOT_SH} return` | `@@OK return nothing` / `@@OK return started` (in-place return detaches; the fail-safe restart is its backstop) |

Reply details:

- `ios.status`: `data = { session_open, stage, ready, ready_detail, session, outcome, script_ok, lines[] }`;
  `message` is one summary line (`session open (open running); ready 0: <detail>`).
- `ios.start`: mirrors the host's logic - first `@@REFUSED`/`@@ERROR`/`@@USAGE` line is a
  refusal; `@@OK switch` is success; otherwise `switch.log`'s latest `epoch` line
  (`>=` the phone clock read before starting) is the fallback success (setsid lets the
  wrapper return before the script answers); 90 s poll. `data = { versionCode, started, via, epoch? }`.
- `ios.stop`: `data = { returned, reason }` (`reason`: `nothing` / `started`).

`Daemon::handle` stays pure (host-testable): it only parses `ios.*` into an `Action`
(`IosStatus` / `IosStart { code: Option<u64> }` / `IosStop`); the stdio loop calls
`viosd::ios::execute` (unix targets only) and folds the script answer into the reply.
`Action` replaces the A7 `StreamAction` enum (same variants for touch: `TouchStart`/`TouchStop`).

### On-phone execution

`viosd` is already root (spawned by KazeSU `su -c`), so it runs `sh -c` lines directly:

- Each call redirects stdout+stderr to `/data/local/tmp/viosd-ios-<pid>.out` (a file, not a
  pipe: the detached session inherits fd 1 and would hold a pipe open forever) and waits
  for the direct child (timeout kills it). The capture file is removed afterwards.
- No `/data` writes by the daemon itself; the script's own writes stay under
  `/data/local/tmp/oneios` (incl. `switch.out`/`switch.log` as usual).

## Launcher UI

- New row: **Session status** / **Start iOS** / **Return to Origin** + a monospace session
  panel (`iOS session: OPEN (open running)  stage=present  ready=0 ...`).
- `ios.status` fills the panel; a successful `ios.start` / `ios.stop` reply triggers one
  automatic `ios.status` refresh. Everything from A7 (touch stream, probe, inventory, log)
  is unchanged; the touch stream is still read-only and never grabs.

### Returning from inside iOS (Origin is stopped there)

Once `ios.start` switches, Origin's framework is stopped, so the ViOS app is gone and its
"Return to Origin" button cannot be tapped from inside iOS. That button is Origin-side only
(abort/clean up while Origin still runs, or after a return). The way back from inside the
iOS session is the built-in chord handled by the switch's host-side watcher
(`oneios_switch.sh --keys` / `--keys-poll`, `runtime/scripts/oneios_switch.sh` lines
1627-1730): **hold Volume Up + Volume Down for 3 s**. The watcher reads the keys with
`getevent` without grabbing (poll fallback covers split key devices and grabs), writes
`/data/local/tmp/oneios/session/return.request`, and runs `oneios_return.sh` (in place, or
the fail-safe reboot). Other automatic paths: iOS shuts down / xnuhost exits, the guest
never gets ready within `ONEIOS_RETURN_MAX` (600 s), a guest app or shutdown writes
`session/return.request`, or the thermal/battery level-3 request.

V2440 keys as `getevent -pl` reports them: Volume Up on `/dev/input/event0` (`mtk-kpd`),
Volume Down on `/dev/input/event1` (`mtk-pmic-keys`), both also advertised by
`/dev/input/event2` (headset jack) - the poll loop is what makes the cross-device hold work.
The switch preflight refuses to start unless `getevent` sees both volume keys, so a session
that started (M5 did) has this path armed.

From the host (PC + adb, e.g. when testing): `oneios-tool phone return`, or write
`session/return.request` in the stage. A software trigger *inside* iOS (a guest-side
affordance writing the return request) is a possible future addition; the chord already
covers phone-native return without the app.

## Build and install (2026-12-25, local)

- Host checks (WSL Ubuntu, cargo 1.101.0): `cargo test` -> 27 lib + 3 bin tests pass, 0
  warnings; `cargo run --quiet -- --self-test` -> PASS (28 checks incl. 4 new `ios.*` checks).
- Cross-compile: `cargo build --release --target aarch64-linux-android` with NDK
  `28.2.13676358` (`aarch64-linux-android29-clang`) -> stripped ARM64 PIE, 627,552 bytes,
  staged as `app/launcher/src/main/jniLibs/arm64-v8a/libviosd.so`
  (`sha256 05ec791ca286e42471ea4a66ed9a2d96db0d28620e473d7aea53b037f13250dc`).
- Gradle: `.\gradlew.bat --no-daemon :launcher:assembleDebug -Pvios.keystore=artifacts/vios-debug.keystore -Pvios.keystorePassword=... -Pvios.keyAlias=vios`
  -> BUILD SUCCESSFUL; `launcher-debug.apk` 3,104,626 bytes
  (`sha256 7036049170b8f447eb90258ecb72de567392e7e5d241ab9fb4a2d668cca42f7c`), contains
  `lib/arm64-v8a/libviosd.so`.
- Install only (no launch): `adb -s <serial> install -r launcher-debug.apk` -> `Success`;
  `versionCode=8`, `versionName=0.6.0-a8`; `pidof com.vios.launcher` rc=1 (not started);
  no session was started, phone stayed on Origin.
- Follow-up wording fix (`0.6.1-a8`, versionCode 9): added the chord hint under the
  session panel ("From inside iOS, Origin is stopped and this app is gone: hold Volume Up
  + Volume Down for 3 s to return. This button only works while Origin is running.").
  Rebuilt with Gradle (2,775,788 bytes, `sha256
  c62455ce95d7607d71218cf9ed61f21364c08db56d2d9a0f8326bf32f8243b31`, contains
  `lib/arm64-v8a/libviosd.so` 627,552 bytes) and installed in place -> `Success`,
  `versionCode=9`, `versionName=0.6.1-a8`, `pidof com.vios.launcher` rc=1 (not launched).

## Not yet verified on-device

- `ios.status` / `ios.start` / `ios.stop` through the app: requires KazeSU root re-applied
  (per-boot) and a user tap on Start iOS / Return to Origin, or the Session status button.
- The in-place return not finishing within the host's 180 s window (M5 follow-up): the
  app's `ios.stop` asks for the same return; the script's fail-safe restart covers it.
