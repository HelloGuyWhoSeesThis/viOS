# display-test

Minimal DRM/KMS test for MediaTek MMSYS on vivo V50 Lite 5G (MT6835).

## What it does

1. Opens `/dev/dri/card0` (MediaTek MMSYS DRM driver)
2. Enumerates connectors, finds the DSI panel connector
3. Selects 1080×2392 mode (or first available)
4. Creates a dumb buffer, maps it, draws an RGB gradient
5. Creates a KMS framebuffer, sets CRTC, page-flips
6. Waits for Enter, then restores original display

## Build

```bash
# Requires Android NDK and rustup target
rustup target add aarch64-linux-android
./build.sh
```

## Run on device

```bash
adb push target/aarch64-linux-android/release/display-test /data/local/tmp/
adb shell "chmod +x /data/local/tmp/display-test"
adb shell "su -c '/data/local/tmp/display-test'"
```

You should see a color gradient on the phone screen. Press Enter in the ADB shell to exit.

## Expected output

```
=== MediaTek MMSYS DRM/KMS Display Test ===
Target: vivo V50 Lite 5G (V2440) - MT6835 Mali-G57
DRM device: /dev/dri/card0

Opened /dev/dri/card0 (fd=3)
Resources: 1 connectors, 1 CRTCs, 1 encoders, 0 FBs
  Min/Max: 0x0 - 4096x4096
Connector 58: type=16, id=0, connected=1, modes=1, encoder=57
  Mode: 1080x2392 @60Hz flags=0x0 type=0x1 name=1080x2392
    -> SELECTED (exact match 1080x2392)
Encoder: 57 (crtc=56)
CRTC: 56 (fb=0, x=0, y=0)

Creating dumb buffer: 1080x2392 32bpp...
  Handle: 1, Pitch: 4320, Size: 10337280
  Offset: 0x0
  Mapped at 0x7b80000000, 2584320 pixels
Drawing gradient test pattern...
Pattern drawn.
Framebuffer created: fb_id=1
CRTC set with new framebuffer.
Page flipping...
Page flip submitted!

*** Test pattern should be visible on screen ***
Press Enter to restore original display and exit...
```

## Notes

- Uses raw `libc::ioctl` with standard DRM ioctl numbers (kernel 5.15 compatible)
- DSI connector type = 16 (`DRM_MODE_CONNECTOR_DSI`)
- ARGB8888 format (32bpp, 24-bit depth)
- Requires root (for DRM master access)
- Tested on MediaTek MT6835 kernel 5.15.197