# Read-only DRM diagnostic on vivo V50 Lite 5G V2440

**Date:** 2026-12-11  
**Phone:** vivo V50 Lite 5G, model `V2440`, codename `V2440`  
**SoC:** MediaTek MT6835 / Dimensity 6300  
**GPU:** ARM Mali-G57 MC2  
**Bootloader:** locked; no flashing or partition changes  
**Source commit tested:** `f627737`  
**Build:** Android aarch64 `diag-readonly`, GitHub Actions run `48821119803`, artifact `diag-readonly-aarch64-android`  
**Temporary binary:** `/data/local/tmp/diag-readonly`; **existing `/data/local/tmp/diag`, repo `diag`, and `diag-readonly` source were not replaced by any other test**  
**Correction:** existing repo `diag` remains unchanged; only separate `diag-readonly` was added.

## Implementation

`runtime/display-test/src/diag-readonly.c` is a **separate read-only diagnostic**, not a replacement for `diag.rs`.

It uses documented Linux DRM UAPI (`drm.h`, `drm_mode.h`), not arbitrary ioctl numbers. It:

- opens `/dev/dri/card0` **`O_RDONLY`**
- reports real `ret`, `errno`, symbolic `errno_name`, and `strerror`
- does **not** misreport all failures as `ENOTTY`
- queries `DRM_IOCTL_VERSION`
- queries `DRM_IOCTL_GET_CAP`
- queries `DRM_IOCTL_MODE_GETRESOURCES`, with allocated ID arrays
- queries `DRM_IOCTL_MODE_GETCRTC`, **without changing it**
- queries `DRM_IOCTL_MODE_GETCONNECTOR`, two-pass, modes/properties/encoders
- uses `count_modes=1` + temporary mode for count retrieval to avoid forced probe
- queries `DRM_IOCTL_MODE_GETPROPERTY`
- queries `DRM_IOCTL_MODE_GETENCODER`
- queries `DRM_IOCTL_MODE_GETPLANERESOURCES`
- queries `DRM_IOCTL_MODE_GETPLANE`, two-pass supported formats
- reads driver module name from sysfs read-only
- **does not** `DRM_IOCTL_MODE_SETCRTC`, `ADDFB`, `ADDFB2`, `RMFB`, `PAGE_FLIP`, `SETPROPERTY`, `OBJ_SETPROPERTY`, `CREATE_DUMB`, `DESTROY_DUMB`, `MAP_DUMB`, `SET_MASTER`, `DROP_MASTER`, `MODE_ATOMIC`, or any flashing/write operation
- **no display modeset**, no buffer creation, no page flip, no CRTC restore/write attempted

CI job `build-diag-readonly` **compiles successfully**; compilation alone is not phone proof.

## Phone result

The test binary was pushed to temporary Android storage and run as the normal Android shell user. It was not run with `fastboot`, `su`, `adb root`, remount, or device modification.

```text
=== diag-readonly: documented read-only DRM probing ===
device=/dev/dri/card0 open=O_RDONLY; no display modeset; no writes
open failed ret=-1 errno=13 (EACCES; name=EACCES) strerror='Permission denied'
```

**Result:** `EACCES` (`errno=13`, permission denied); **no DRM resources read**. This itself verifies accurate error reporting, but does not verify connector/mode/plane output.

### Device-node check (read-only)

```text
/dev/dri/card0: crw-rw---- system system
```

On the connected phone, shell user `shell` cannot open it. `adb root` is unavailable on this production build; `su`, `/system/bin/su`, `/sbin/su`, `/vendor/bin/su`, and accessible KernelSU `su` routes checked in this session were not available. The reported DFRoot + KazeSU session may need to be re-activated with Shell permission granted.

## Blocked

- DRM driver name/version
- capabilities
- connector `DSI`, `connected`, panel mode `1080x2392`, `120 Hz`
- encoder/CRTC current framebuffer + mode
- plane formats
- safe restore not needed because no state was changed

## Next

Re-run **only** `/data/local/tmp/diag-readonly` after active temporary root grants `shell`/root read access to `/dev/dri/card0`. **Keep existing `diag`; don’t replace it.** No modeset, flashing, wiping, reboot, or bricking.
