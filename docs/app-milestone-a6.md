# Milestone A6 — Auto-probe on Start (2026-12-23)

**Launcher:** `0.4.0-a6` (versionCode 6) — daemon unchanged: `0.3.0` protocol 5.

## What changed from A5

- **Auto-probe on start**: when the launcher sends `hello` + `start` and the daemon
  replies with `state="running"`, the launcher automatically fires one read-only `probe`
  so the hardware inventory appears without pressing the Probe button.
- **Probe freshness in status line**: after any successful probe (auto or manual), the
  status line shows `, probed HH:MM:SS.SSS` so you know how current the inventory is.
- **No daemon changes**: the daemon stays at 0.3.0/protocol 5; all A6 logic is in the
  Kotlin launcher.

## Behavior

1. Press **Start** → launcher spawns `libviosd.so` via KazeSU.
2. Daemon handshake: `hello` → `start`.
3. When the daemon replies `{"state": "running", "cmd": "start", "ok": true, ...}`,
   the launcher logs `auto: probe after start (read-only)` and sends `probe`.
4. Daemon returns the 9 read-only probe lines (uid/selinux/kernel, input_caps,
   backlight/battery/thermal_zones/vintf_manifests) and final `probe complete…`.
5. Status line updates to `running | pid X, uid=0 context=u:r:ksu:s0, root, stub, probed HH:MM:SS.SSS`.
6. Press **Stop** → clean shutdown; next **Start** re-arms auto-probe.
7. Manual **Probe** button still works and clears the auto flag so you don't double-probe.

## Safety

- Read-only: no writes to storage, no DRM/KMS modeset, no partition access.
- The auto-probe is a single `probe` command — same as the manual button — so it
  inherits all A5 safety properties.
- Fallback to unprivileged spawn still arms auto-probe (same inventory, just no root
  context).

## CI / On-device verification (pending)

1. Push to `master`, let `.github/workflows/build-app-v2440.yml` build the signed
   `vios-launcher-a6-debug-apk`, and record the run id, APK sha256 and `libviosd.so` size.
2. Install in place (`adb install -r`), confirm `versionName=0.4.0-a6`, `versionCode=6`.
3. Start (rooted via KazeSU) → expect `auto: probe after start (read-only)` immediately
   after the `start` reply, followed by the 9 `probe:` lines.
4. Status line should end with `probed HH:MM:SS.SSS`.
5. Direct `libviosd.so --stdio` JSON capture: confirm `protocol: 5`, version `0.3.0`,
   auto-probe still just a normal `probe` command from the launcher.
6. Stop → `daemon exited (code 0)`, no orphan, no `FATAL EXCEPTION`.

## Files

- `app/launcher/build.gradle.kts`: `versionCode=6`, `versionName=0.4.0-a6`
- `app/launcher/src/main/res/values/strings.xml`: subtitle "milestone A6 (auto-probe on start)"
- `app/launcher/src/main/kotlin/com/vios/launcher/MainActivity.kt`: A6 auto-probe + freshness logic
- `.github/workflows/build-app-v2440.yml`: artifact `vios-launcher-a6-debug-apk`