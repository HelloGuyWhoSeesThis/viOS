# App Milestone A3 — Read-Only Probe and Launcher Controls

**Status:** source + local host checks complete (2026-12-22). **Not installed or run on the
V2440 yet**; every on-device claim below is still unverified. A1 is the last build verified
on the phone; A2 (KazeSU launch/identity/fallback) and A3 are in source and CI only.

## What A3 adds

### Daemon (`viosd`, protocol 3)

- New `probe` command (case/space-insensitive like all commands). Works in `idle` and
  `running` without changing state.
- Returns a read-only inventory of fixed paths and small `/proc/sys` text values: GPU/DRM
  nodes, `dma_heap`, `udmabuf`, Vulkan loader/HAL/ICD paths, kernel release,
  `unprivileged_userfaultfd`, and `/data/iOS_data` presence.
- Only `stat`/`metadata`, `read_to_string` on two `/proc/sys` files, and `read_dir` on fixed
  prefixes for the directory listings. No device nodes opened, no KMS/DRM, no process
  spawn, no network, no writes.
- Emits five `probe:` info log lines before the reply.
- Protocol bumped `2 -> 3`; `hello`/`status`/`start`/`stop`/`shutdown` behavior is unchanged.
- Exact schema, safety properties and event lines: [`docs/probe-protocol.md`](probe-protocol.md).

### Launcher (`com.vios.launcher`, `0.2.0-a3`, versionCode 3)

- New `Probe (read-only)` button sends `{"cmd":"probe"}` over the same stdio JSON pipe.
- New `Copy log` button copies the visible log via Android `ClipboardManager` and shows a
  toast; no new Android permission.
- Layout now uses three button rows (Start/Stop, Ping/Probe, Copy log/Clear log).
- Subtitle and device facts label updated to milestone A3.
- A2 behavior preserved: `su -c` launch with quoted path, actual `uid`/SELinux context
  display, root claimed only when `uid=0` and `root=true`, unprivileged fallback when
  `su` fails/exits before handshake, Stop/destroy suppression.

## Safety

- Safety rule (AGENTS.md) unchanged: no partition/NVRAM/persist writes, no KMS/DRM modeset,
  no unlock/reflash/remount, no destructive `/data` writes.
- A3 adds no writes to the phone and opens no device node. The daemon's only access to
  `/data` remains the existing read-only presence check for `/data/iOS_data` and `ios.img`.
- Still no XNU, no image set, no GPU context, no root claim change: `probe` reports the
  daemon's own `uid`/`selinux_context`; it does not elevate anything.

## Local checks (2026-12-22)

Run from `E:\ViOS`:

```powershell
Set-Location E:\ViOS\daemon
& "C:\Users\hamza\.cargo\bin\cargo.exe" +stable-x86_64-pc-windows-gnu test

Set-Location E:\ViOS\app
.\gradlew.bat :launcher:assembleDebug --offline
```

- Rust: **13 passed** (10 lib + 3 bin), 0 failed; new tests
  `probe_reports_read_only_inventory`, `probe_does_not_change_state`, and
  `probe_command_is_case_and_space_insensitive`.
- Android: `:launcher:assembleDebug --offline` -> `BUILD SUCCESSFUL`.
- GitHub Actions `Build ViOS launcher (V2440)` run **`51151713938`** (commit `a12331f`) is
  **green**: host cargo tests, aarch64 `viosd` cross-compile, APK build with the project
  debug key, APK contains `lib/arm64-v8a/libviosd.so`, artifact uploaded as
  `vios-launcher-a3-debug-apk`.
- These are host/CI checks only; they do not prove any behavior on the V2440.

## On-device verification still needed (owner's yes for APK install)

1. Install the CI APK (`adb install -r`; persistent change, needs explicit yes).
2. A2 checks: grant KazeSU -> expect `identity| rooted uid=0 context=...`; deny -> expect
   `root unavailable` + unprivileged fallback without claiming root.
3. Start daemon, press `Probe (read-only)`: expect the five `probe:` lines plus
   `reply| probe: probe complete (read-only; nothing opened, nothing written)`; confirm
   values match the phone (do not infer Vulkan version/extensions from presence checks).
4. Press `Copy log`: toast + clipboard content.
5. Press `Stop daemon`: `shutdown` reply, `daemon exited (code 0)`, no orphan process.
6. No `FATAL EXCEPTION` in logcat.

## Limits

- `probe` checks existence and directory listings only; it does not load Vulkan, query
  driver versions/extensions, open `/dev/dri/card0`, or test dma-buf exchange.
- Directory lists are available only if the daemon's uid/SELinux context can read those
  directories; missing values are reported as `false`/`[]`/`null`.
- No tracker, phone, or commit write was performed by the agent work; the accompanying
  commit/CI/status updates were made separately under the owner's instruction.
