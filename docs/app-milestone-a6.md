# Milestone A6 — Auto-probe on Start (2026-12-23)

**Launcher:** `0.4.0-a6` (versionCode 6) — daemon unchanged: `0.3.0` protocol 5.

## What changed from A5

- **Auto-probe on start**: when the launcher sends `hello` + `start` and the daemon
  replies with `state="running"`, the launcher automatically fires one read-only `probe`
  so the hardware inventory appears without pressing the Probe button.
- **Probe freshness in status line**: after any successful probe (auto or manual), the
  status line shows `, probed HH:MM:SS.SSS` so you know how current the inventory is.
- **Hardware inventory panel**: a dedicated monospace block below the status line renders
  the key hardware facts straight from the probe reply's structured `data` object
  (battery, backlight, thermal/VINTF counts, the primary touchscreen, GPU/IPC presence).
  Absent values show `?` rather than a false `0`. The "primary touchscreen" is chosen as
  the input node with the most multitouch slots (a fingerprint/proximity sensor tops out
  at 1; the real panel is 10), so on this device it correctly reports `event4 vivo_ts
  10799x23999 slots=10` rather than the `vivo_ts_fp` fingerprint node.
- **Thread-safety hardening**: the daemon reader thread feeds every UI write through the
  main-looper handler; the log ring (`ArrayDeque`) and the shared `SimpleDateFormat` are now
  guarded by a lock, and all view mutations are posted to the UI thread. This removes the
  earlier latent risk of touching a TextView from the reader thread.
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
6. The hardware inventory panel fills in with battery, backlight, thermal/VINTF counts,
   the primary touchscreen, and GPU/IPC presence.
7. Press **Stop** → clean shutdown; next **Start** re-arms auto-probe.
8. Manual **Probe** button still works and clears the auto flag so you don't double-probe.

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
- `app/launcher/src/main/res/values/strings.xml`: subtitle "milestone A6 (auto-probe on start)" + `inventory_placeholder`
- `app/launcher/src/main/res/layout/activity_main.xml`: dedicated `@+id/inventory` panel below the status line
- `app/launcher/src/main/kotlin/com/vios/launcher/MainActivity.kt`: A6 auto-probe + freshness logic, structured inventory parse, thread-safe log/UI
- `.github/workflows/build-app-v2440.yml`: artifact `vios-launcher-a6-debug-apk`