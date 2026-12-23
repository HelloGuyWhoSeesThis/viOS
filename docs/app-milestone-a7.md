# Milestone A7 — Read-Only Touch Stream (2026-12-23)

**Daemon:** `0.4.0`, protocol 6. **Launcher:** `0.5.0-a7` (versionCode 7).

The daemon gains a read-only multitouch stream, and the launcher gains the "Touch
on (read-only)" / "Touch off" buttons plus a live touch readout. The reader is a
background thread in the daemon that opens the chosen `/dev/input/eventN` with
`O_RDONLY | O_NONBLOCK`, never grabs it, and coalesces raw evdev records into
multitouch frames that flow out on the **same** stdout JSON channel as the replies.
Because the node is only read, Android's own input stack keeps the device and full
input for the lifetime of the stream.

## What changed from A6

- **Daemon (0.3.0 → 0.4.0, protocol 5 → 6):**
  - Optional `arg` request field (an `eventX` node name for `touch.on`).
  - Three new commands: `touch` (stream status), `touch.on` (start the reader thread),
    `touch.off` (stop it). All read-only; no grab, no writes, no XNU.
  - A reader thread (`viosd-touch-<node>`) that `poll`s the node, decodes whole
    24-byte `struct input_event` records, and runs a pure Multitouch-protocol-B
    (plus legacy slot-0) tracker. A frame is emitted only at an `EV_SYN` boundary
    and only while at least one slot is down, so an idle finger costs zero lines.
  - A shared `LineSink = Arc<Mutex<Box<dyn Write + Send>>>` lets the stdio loop and the
    reader thread interleave one JSON line at a time on stdout; a `LineWriter` flushes
    each line so frames arrive in near real time.
  - `touch.off`, `shutdown` and stdin EOF all set a stop flag, join the thread, and leave
    a clean `touch: stream … ended (N frames, M events)` line — no orphan reader.
  - The tracker and the byte parser are pure (no I/O, no `cfg`) and unit-tested on any
    host; only the `poll` loop is unix-cfg.
- **Launcher (0.4.0-a6 → 0.5.0-a7, versionCode 6 → 7):**
  - Two new buttons and a live monospace readout under the hardware inventory panel.
  - **Touch on** sends `touch.on` with no `arg`, so the daemon re-runs the same
    primary-node ranking the probe uses (most multitouch slots → area → `direct`)
    and streams from that node (`event4 vivo_ts` on this device). **Touch off**
    sends `touch.off`.
  - Unsolicited `{"event":"touch",…}` lines update the live readout and are
    deliberately **not** appended to the 400-line log ring (frames can arrive many
    per second while a finger moves; they would scroll away the useful output).
  - The readout resets to "off" when the daemon stops, exits, or falls back to
    unprivileged.

## Behavior

1. Press **Start** → daemon handshake + auto-probe (A6 behavior unchanged).
2. Press **Touch on (read-only)** → the daemon logs
   `touch: streaming event4 (read-only O_RDONLY, no grab, no writes)` and the reply
   carries `data {streaming:true, node:"event4"}`. The live readout shows
   `touch stream: on (event4)`.
3. Touch the screen → the readout fills with the last frame:
   `touch stream: on (event4)  last seq=N down=1  s0=<x>,<y>` (coordinates are in the
   panel's native axis space `0..10799` × `0..23999`, not screen pixels).
4. Press **Touch off** → the daemon logs `touch: stopping event4 (N frames, M events)`,
   joins the reader, and the readout shows `touch stream: off (read-only; Android keeps
   input)` with the final counters.
5. Press **Stop** → `shutdown` first tears down any running stream (info line
   `touch: stopping event4 (process exit; N frames, M events)`), then exits `0`.

## Safety

- Read-only throughout: no `EVIOCGRAB`, no `write()`, no `mmap()`, no DRM/KMS, no
  partition or `nvram` access; Android input is untouched.
- `touch.on` only accepts `event` + ASCII digits (or the daemon-computed primary node),
  so it can never be pointed at an unexpected path.
- The stream is a daemon-side reader thread; the process still exits cleanly on
  `shutdown`/EOF, and no reader is left behind.

## CI / On-device verification

**CI (2026-12-23, commit `b047d51`, run `51422070515`):** GREEN in 3m10s.
Artifact `vios-launcher-a7-debug-apk` (1,088,479 bytes). APK SHA256
`1c6b07201563c379e8abb4625e8cbc36df7eaa2357efc386cf02ae2a3929073a`.

**On-device (2026-12-23, phone free) — VERIFIED.** Full details in
[`artifacts/a7-evidence.md`](../artifacts/a7-evidence.md) (screenshot
`artifacts/a7-shot-live.png`).

1. `adb install -r` → `versionName=0.5.0-a7`, `versionCode=7`. ✓
2. Killed lingering old daemons; fresh start via KazeSU. ✓
3. Start (rooted) → auto-probe, inventory populated (`touch event4 vivo_ts
   10799x23999 slots=10`). ✓
4. **Touch on** → `touch: streaming event4` log line, readout `on (event4)`. ✓
5. Physical taps → live readout `last seq=100 down=1 s0=5356,9751` (then `seq=410
   s0=8938,5212` on the second run); log ring stayed at 30 lines, no per-frame lines. ✓
   (Synthetic `input tap` produces no frames — it takes Android's input-stack path, not
   the raw evdev node the daemon tails, confirming the reader is genuinely on the kernel
   node.)
6. **Touch off** → `touch: stopping event4 (70 frames, 478 events)`, readout `off`. ✓
7. **Stop** → `daemon exited (code 0)`, `ps` shows no orphan `libviosd.so`. ✓

Also: a direct `/data/local/tmp/a7-test.sh` protocol script drove `libviosd.so --stdio`
straight through `hello/start/touch/touch.on/touch/touch.off/touch/shutdown` → clean
`exit=0`, no orphan.

## Files

- `daemon/src/lib.rs`: protocol 6; `Request.arg`; `StreamAction`/`StreamCtl`/`LineSink`/
  `write_line`; `touch`/`touch.on`/`touch.off` handlers; `INPUT_EVENT_SIZE` /
  `InputEventRaw` / `parse_input_events`; `TouchTracker`/`TouchFrame`;
  `primary_touch_node()`; `pub mod stream` (unix-cfg `poll` loop);
  `Daemon::{stream,forget_stream}`.
- `daemon/src/main.rs`: `LineSink`-based `run_stdio`; stream spawn/join on `Start`/`Stop`;
  stop-and-join on EOF/`exit`; updated help; A7 self-test checks.
- `daemon/Cargo.toml`: `0.4.0`, description now notes the A7 touch stream.
- `app/launcher/build.gradle.kts`: `versionCode=7`, `versionName=0.5.0-a7`.
- `app/launcher/src/main/res/layout/activity_main.xml`: `@+id/touch_on`,
  `@+id/touch_off`, `@+id/touch_live` row.
- `app/launcher/src/main/res/values/strings.xml`: subtitle "milestone A7 (read-only
  touch stream)" + `touch_on`/`touch_off`/`touch_live_off`.
- `app/launcher/src/main/kotlin/com/vios/launcher/MainActivity.kt`: A7 touch-stream UI,
  unsolicited `{"event":"touch"}` handling, `sendCommand(arg)`, reset on stop/exit/fallback.
- `docs/probe-protocol.md`: protocol 6 section.
- `.github/workflows/build-app-v2440.yml`: artifact `vios-launcher-a7-debug-apk`.
