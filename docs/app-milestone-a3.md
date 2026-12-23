# App Milestone A3 — Read-Only Probe and Launcher Controls

**Status:** **verified on the V2440 on 2026-12-23** (A3 APK `0.2.0-a3`, versionCode 3,
CI run `51151713938`). Unprivileged fallback, rooted launch through KazeSU, the protocol-3
read-only `probe`, `Copy log` and `Stop daemon` were all captured on the phone. One A3
launcher bug was found on-device (probe reply blanked the displayed pid to `0`) and is
fixed in A4. The A4 probe extension is tracked separately in
[`docs/app-milestone-a4.md`](app-milestone-a4.md).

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

## On-device verification (V2440, 2026-12-23)

The CI APK was installed in place with `adb install -r` (same project debug key; user
authorized the A3 install). `versionCode=3`, `versionName=0.2.0-a3`,
`lastUpdateTime=2026-12-23 19:06:26`.

1. **Unprivileged fallback (A2):** with `com.vios.launcher` not yet allowlisted in
   KazeSU, pressing Start produced
   `KazeSU spawn failed: IOException: Cannot run program "su": error=13, Permission denied`,
   then `root unavailable; spawned libviosd.so unprivileged (A1 fallback)` and
   `identity| unprivileged (root not obtained) uid=10715 context=u:r:untrusted_app:s0:c203,c258,c512,c768`.
   The daemon banner reported `viosd 0.1.0 starting (protocol 3, pid 10427, uid 10715, stub)`
   and hello/start replies succeeded. Status showed `daemon: running / stub`.
2. **A3 Probe, unprivileged:** press Probe → five `probe:` lines, with
   `kernel=?` (untrusted_app cannot read `/proc/sys/kernel/osrelease`), the 17 `dma_heap`
   names, `vulkan_hal=[/vendor/lib64/hw/vulkan.mali.so]`, `vulkan_icd=[]`,
   `ios_data_dir=yes ios_data_image=no`, and
   `reply| probe: probe complete (read-only; nothing opened, nothing written)`.
   Screenshot: `artifacts/a3-shot-probe-unprivileged.png` (untracked).
3. **Stop daemon, unprivileged:** `shutdown` → `daemon| info: shutdown requested` →
   `reply| shutdown: bye` → `daemon exited (code 0)`; status
   `daemon: not running / stopped`; `ps -A | grep -i viosd` empty (no orphan).
4. **Copy log:** tap showed the `log copied` toast; the clipboard value itself was not
   readable from `adb shell` (`cmd clipboard get` unavailable), so only the toast and the
   code path are claimed.
5. **Rooted launch (A2) after KazeSU allowlist grant:** the KazeSU manager App Profile was
   used to grant root to `com.vios.launcher`; KazeSU then stored the app in
   `/data/adb/ksu/.allowlist` (persistent entry, `u:r:ksu:s0`, file mtime
   2026-12-23 19:19). Pressing Start logged
   `requested KazeSU for libviosd.so; waiting for daemon identity`,
   `viosd 0.1.0 starting (protocol 3, pid 16733, uid 0, stub)`,
   `identity| rooted uid=0 context=u:r:ksu:s0`; `ps -A` showed
   `root 16733 … libviosd.so`. Screenshot: `artifacts/a3-shot-rooted-start.png`.
6. **A3 Probe, rooted:** six lines (five `probe:` + reply) with
   `uid=0 selinux=u:r:ksu:s0 kernel=5.15.197-android13-8-00025-g1d041f251b70-ab15471564`
   and the same GPU/dma-heap/Vulkan presence values. Screenshot:
   `artifacts/a3-shot-rooted-probe.png`. This screenshot also shows the A3 status-line
   bug: `pid 0, uid=0 context=u:r:ksu:s0, root, stub` (probe reply has no `pid`; fixed in
   A4).
7. **Stop daemon, rooted:** `shutdown (#14)` → `shutdown requested` → `reply| shutdown: bye`
   → `daemon exited (code 0)`; status `daemon: not running / stopped`; `ps -A | grep -i
   viosd` empty. No `FATAL EXCEPTION` in logcat.

## Limits

- `probe` checks existence and directory listings only; it does not load Vulkan, query
  driver versions/extensions, open `/dev/dri/card0`, or test dma-buf exchange.
- Directory lists are available only if the daemon's uid/SELinux context can read those
  directories; missing values are reported as `false`/`[]`/`null`.
- No tracker, phone, or commit write was performed by the agent work; the accompanying
  commit/CI/status updates were made separately under the owner's instruction.
