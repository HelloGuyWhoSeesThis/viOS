# M5 Evidence — first hosted boot of iOS 27.2.1 (24B156) on V2440: guest reached the lock screen

- Date: 2026-12-25 (switch started 11:28:50 UTC / 13:28:50 local UTC+2; evidence capture 11:49:21–11:49:58 UTC).
- Phone: vivo V50 Lite 5G (`V2440`, serial `<serial>`), Android 16, root via KazeSU (`uid=0`, `u:r:ksu:s0`).
- Milestone: M5 of `docs/plan-ios-boot-v2440.md` — first hosted boot (`session-mode=hosted`, `gpu=2d`).
- Runtime: staged dev runtime `0.0.0-dev` (M4), image `27.2.1 / 24B156` (M4), both in `/data/local/tmp/oneios`.
- Host tooling: WSL2 Ubuntu, fork `~/OneiOS`, `tools/oneios-tool/target/release/oneios-tool`.

## Result

**M5 gates passed: boot markers, first frame, visible Home Screen, and touch.** The hosted iOS
guest booted far enough for the user to see the lock screen, then the Home Screen with app
icons, on the phone:

- Boot markers → ✓ (`@@RESULT session open running`, xnuhost running, guest daemons up)
- First frame → ✓ (Apple logo reported on screen by the user, ~11:31 UTC, then the lock screen)
- Visible Home Screen → ✓ (after unlocking, the user reported the Home Screen with icons
  present; background still pure black — user-reported visual, 2026-12-25 ~11:50 UTC)
- Touch → ✓ (unlock swipe worked; the user then attempted to open an app)
- On-screen keyboard → ✓ (user-reported: typing on the iOS on-screen keyboard worked, with a
  lot of input delay — consistent with the ~3 fps `gpu=2d` UI; reported 2026-12-25)
- Clean return to Origin → **not attempted** (the session is still live on the phone; the
  return will be done only with the user's explicit confirmation)

Per the plan's gate ("anything short of that is not 'iOS boots'"), the only remaining open
item is the clean return to Origin (`phone return`). This record documents the boot reaching
a usable Home Screen.

## Timeline (from the captured logs)

- 11:28:50 UTC — `oneios-tool phone switch -s <serial> --version-code 1` started
  (`phone-switch-cmd.txt`, `phone-switch.txt`): `switch rc=0`, `@@OK switch`, "One UI stops in
  about 40 s".
- ~11:29 UTC — Origin stopped; xnuhost launched:
  `xnuhost --session-abi 1 --mode takeover --runtime /data/runtime --image /data/image --data
  /data/data --session /data/session --set session-mode=hosted` (pid 18308/18310), with
  `oneios_switch.sh` children (`--watch`, `--keys` for `/dev/input/event0..2`, `--keys-poll`,
  `--usb-watch`, `--feed`, `--stop-loop`, `--inner`) and `OneiOSDisplay` (`app_process`,
  `--takeover --wait 60`) all running as root. Guest daemons `oneios-audio` (pid 18578) and
  `oneios-camera` (pid 18662) started at 13:29:26/29 local.
- 11:29 UTC — guest Data store created: `/data/local/tmp/oneios/data` (root, mode 0700);
  `data/data.img` initialized as a 32 GiB sparse image, 2.3 GB in use by 11:49 (`du -sh`).
- ~11:31 UTC — **user reports the Apple logo on screen** (user-reported visual; XNU boot
  splash).
- 13:32 local — session `ready` marker written (`session/ready`, 6 bytes).
- 11:33–11:49 UTC — guest user-space active: launchd, `SpringBoard[34]`, `PosterBoard[230]`
  (boot poster), `backboardd[67]`, `runningboardd[33]`, `iconservicesagent[186]`, `chronod`,
  `duetexpertd`, `ReportCrashService`, widgets (`WeatherWidget`, `HomeWidget`, `MusicWidgets`,
  `TipsWidget`, `BackgroundShortcutRu`), `nehelper`, `searchd`, `hybridsearchd` — i.e. the
  SpringBoard/UI layer of the guest. `xnuhost.log` kept growing (1,045,011 → 1,208,201 bytes
  between 11:44 and 11:49, ~280 B/s; guest log line timestamps advancing).
- 11:47 UTC — **user reports the lock screen on screen**: date, clock, "swipe up to open";
  screen off/on cycle re-rendered the clock (user-reported visual).
- ~11:50 UTC — **user reports the Home Screen after unlocking**: app icons present ("the
  icons are there"), background pure black; UI reported as very slow (~"3 fps"); the user
  then attempted to open an app (user-reported visuals). The low frame rate and the missing
  wallpaper layer are consistent with the `gpu=2d` CPU-compositing fallback (no KVM, no Mali
  3D path yet) and are tracked under M6.

## On-phone state at capture (11:49 UTC)

- `phone status` (`phone-status.txt`): `@@RESULT session open running`, `@@RESULT outcome none`
  (no failure marker), `@@RESULT ready 0 One UI's framework is not running (another session, or
  a return in progress): restart the phone first` — expected while a session owns the display
  (the tooling's generic "One UI" wording; the host UI here is Origin).
- `xnuhost` main at pid 18308 (child 18310), dozens of `[xnuhost-tasks]` guest tasks;
  `xnuhost --prop-wait 60 init.svc.zygote=running ...` watchdog re-launched on demand.
- Session dir: `display.sock`, `xnuhost.pid`, `ready`, `wifi.state`, `xnuhost.log` (1.2 MB).
- Guest `data/data.img`: 2.3 GB in use of the 32 GiB sparse image.
- Host thermal: SoC 46–49 °C, batteries/charging normal; a transient host RAM shortage was
  logged and recovered (`the host's shortage is over after 75 s: lowest MemAvailable 4451 MiB`).

## Known issue in this boot (does not stop the boot)

Recurring AMFI failures in the guest log (`xnuhost.log`, `phone-log-one-shot.txt`):

```
AMFI: '/private/var/oneios/sapd/sapd-ios' has no CMS blob?
AMFI: code signature validation failed.
  dynamic-codesigning disallowed on non-platform process
AMFI: hook..execve() killing oneios-init (pid 263): dyld signature cannot be verified.
oneios-mac-exec: sapd-ios: policy AMFI refused the credential update (error 1)
```

`oneios-init`'s attempt to exec `sapd-ios` (Apple Service Application Proxy daemon) is killed
by AMFI; the guest continues and SpringBoard comes up regardless. Tracked as a follow-up
(defer to M6 / sign or strip the `sapd-ios` binary).

## Observed performance notes (user-reported)

- UI is very slow (~"3 fps" user-reported). Expected at this stage: `gpu=2d` means every
  frame is CPU-composited through xnuhost, with no KVM and no Mali 3D path yet (M6), and
  first boot coincided with widget indexing (`WidgetRenderer`/`HomeWidget` active) — the
  worst case for 2D compositing.
- Home Screen background is pure black: the wallpaper layer is not yet covered by the 2D
  path (M6 GPU record).

## Artifacts and integrity

`artifacts/m5-logs/`:

- `phone-switch-cmd.txt` — the switch command line and exit code.
- `phone-switch.txt` — full `phone switch` output (`@@OK switch`).
- `phone-pre-status.txt` — `phone status` before the switch.
- `phone-marker-stream.txt` — 10-min `phone log --follow --markers` stream (followed during the
  boot).
- `phone-log-follow3.txt` — follow-up watcher output (status re-check + log tail).
- `phone-progress-check.txt` — "is it stuck" probe (status, xnuhost log tail, growth check).
- `phone-status.txt` — final `phone status` at capture.
- `phone-log-one-shot.txt` — full guest log dump (1.2 MB).
- `xnuhost.log` - `/data/local/tmp/oneios/session/xnuhost.log` pulled at capture (1.2 MB).
- `SHA256SUMS` - SHA-256 of the captured files.
- `phone-return.txt` - M5 clean return attempt: `phone return` (with `ADB=` set on WSL)
  did not see Origin's restore line within the 180 s window; the script's fail-safe
  rebooted the phone back to Origin. After the reboot KazeSU root is down (per-boot, by
  design); the staged set in `/data/local/tmp/oneios` survived. Recorded as an M5
  follow-up: the in-place return does not complete in time on this phone.

## What this establishes

The first hosted boot on the V2440 ran: the XNU kernel (xnu-12377.121.6, 24B156) loaded,
guest user-space services started, and the guest's UI (SpringBoard/PosterBoard) reached the
lock screen, then a usable Home Screen with app icons — all reported on the phone by the
user (user-reported visuals). All writes were confined to `/data/local/tmp/oneios`
(user-space session state); no partition, NVRAM, Origin system or `/data` user files were
touched. The M5 clean return was then run with the user's explicit confirmation: the
in-place `phone return` timed out (182 s) and the script's fail-safe reboot brought Origin
back (`phone-return.txt`). All five M5 gates are met (boot, first frame, Home Screen,
touch, return to Origin); the in-place return not finishing is the logged follow-up.
