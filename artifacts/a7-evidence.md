# A7 On-Device Evidence (2026-12-23)

Read-only multitouch stream: `touch.on` / `touch.off` start and stop a daemon-side
reader thread that tails the primary `/dev/input/eventN` and emits unsolicited
`{"event":"touch"}` frames. The node is opened `O_RDONLY|O_NONBLOCK`, **never
grabbed** — Android's own input path is unaffected. Frames update the launcher's
live readout only; they are **never** appended to the log ring.

## APK Installation

- **CI run:** `51422070515` (commit `b047d51`, docs commit `7553e85`)
- **APK sha256:** `1c6b07201563c379e8abb4625e8cbc36df7eaa2357efc386cf02ae2a3929073a`
- **Artifact:** `vios-launcher-a7-debug-apk` (1,088,479 bytes)
- **Installed:** `versionCode=7`, `versionName=0.5.0-a7`, `lastUpdateTime=2026-12-23 22:26:49`

## Direct protocol test (bypassing the UI)

`/data/local/tmp/a7-test.sh` drives the daemon binary straight (`libviosd.so --stdio`)
as a JSON-line script. Full capture (clean, reproducible):

```
viosd 0.4.0 starting (protocol 6, pid 3238, uid 0, stub)
{"id":1,"cmd":"hello","ok":true,"state":"idle",... "protocol":6,"root":true,"selinux_context":"u:r:ksu:s0","uid":0,"version":"0.4.0"}
{"id":2,"cmd":"start","ok":true,"state":"running","message":"stub started; nothing is loaded"}
{"id":3,"cmd":"touch","ok":true,... "data":{"streaming":false}}
{"event":"log","level":"info","line":"touch: streaming event4 (read-only O_RDONLY, no grab, no writes)"}
{"id":4,"cmd":"touch.on","ok":true,... "data":{"node":"event4","streaming":true}}
{"id":5,"cmd":"touch","ok":true,... "data":{"events":0,"frames":0,"node":"event4","streaming":true}}
{"event":"log","level":"info","line":"touch: stream on /dev/input/event4 ended (0 frames, 0 events)"}
{"event":"log","level":"info","line":"touch: stopping event4 (0 frames, 0 events)"}
{"id":6,"cmd":"touch.off","ok":true,... "data":{"events":0,"frames":0,"node":"event4","streaming":false}}
{"id":7,"cmd":"touch","ok":true,... "data":{"streaming":false}}
{"id":8,"cmd":"shutdown","ok":true,"state":"running","message":"bye"}
exit=0
```

- Protocol 6, uid 0, `u:r:ksu:s0`, clean `exit=0`.
- `touch` before start → `streaming:false`; after `touch.on` → `streaming:true, node:event4`;
  after `touch.off` → back to `streaming:false`. (0 frames here: the script ran in <1 s
  and nobody touched the screen.)
- `ps -A -o pid,comm | grep viosd` → **no orphan** after the test.

## UI test (launcher, rooted)

1. **Start (rooted via KazeSU)** → daemon pid 3706, `uid=0 context=u:r:ksu:s0`;
   auto-probe fires (`auto: probe after start (read-only)`), inventory panel populates:

   ```
   kernel 5.15.197-android13-8-00025-g1d041f251b70-ab15471564  uid 0
   battery 69% Charging  bl 1154/3515
   thermal 37 zones  vintf 36
   touch event4 vivo_ts 10799x23999 slots=10  (8 event nodes)
   mali0 yes  card0 yes  vulkan yes  gles yes
   binder yes  hwbinder yes  ashmem yes  udmabuf no
   ```

   Status line: `running | pid 3706, uid=0 context=u:r:ksu:s0, root, stub, probed 22:31:33.892`.

2. **Touch on** → readout flips to `touch stream: on (event4)`; log lines:
   ```
   app| touch.on (#4)
   daemon| info: touch: streaming event4 (read-only O_RDONLY, no grab, no writes)
   touch| stream started on event4 (read-only, no grab)
   reply| touch.on: touch stream started on event4
   ```

3. **Physical tap** on the screen (~10 taps) → the live readout updates in real time:
   ```
   touch stream: on (event4)  last seq=100 down=1  s0=5356,9751
   ```
   Coordinates are in the panel's native axis space (`10799 x 23999`). `down=1` = one
   slot active. The **log ring stayed clean** (30 lines total, ending at the `touch.on`
   reply) — zero per-frame lines, confirming frames only feed the readout.

   Synthetic `input tap` via adb does **not** produce frames: it injects into
   Android's InputManagerService stack, a different path from the raw kernel evdev node
   the daemon tails. Only a physical touch generates raw `event4` data. (Read-only check,
   no device writes.)

4. **Touch off** → readout back to `touch stream: off (read-only; Android keeps input)`;
   log lines with real counters:
   ```
   app| touch.off (#5)
   daemon| info: touch: stream on /dev/input/event4 ended (70 frames, 478 events)
   daemon| info: touch: stopping event4 (70 frames, 478 events)
   touch| stream stopped
   reply| touch.off: touch stream stopped
   ```
   478 raw `input_event`s parsed → 70 Multitouch-protocol-B frames emitted → reader thread
   joined.

5. **Stop** → clean shutdown:
   ```
   app| shutdown (#6)
   daemon| info: shutdown requested
   reply| shutdown: bye
   daemon exited (code 0)
   ```
   `ps -A -o pid,comm | grep viosd` → **no-orphan-daemon**. No `FATAL EXCEPTION`.

## Second start (screenshot session)

Restarted for the live capture: pid 5115, `probed 22:35:39.383`; Touch on; ~3 taps →
readout `last seq=410 down=1 s0=8938,5212`. Screenshot taken, then Touch off + Stop →
`daemon exited (code 0)`, no orphan.

## Screenshots

- `artifacts/a7-shot-live.png` — daemon running (pid 5115), inventory populated, and the
  live readout showing `touch stream: on (event4)  last seq=410 down=1 s0=8938,5212`.

## Safety properties observed on device

- Node opened read-only (`O_RDONLY|O_NONBLOCK`); never `EVIOCGRAB`'d — Android input
  stayed fully functional throughout.
- No MTK partition / NVRAM / partition writes; no modeset/DRM/KMS writes; no flashing.
- Frames never reach the log ring; only the bounded readout updates per frame.
- Every start/stop cycle ended `code 0` with no orphan `libviosd.so` process.
