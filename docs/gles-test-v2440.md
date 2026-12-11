# GLES render + readback on vivo V50 Lite 5G V2440

**Date:** 2026-12-11  
**Phone:** vivo V50 Lite 5G, model `V2440`, codename `V2440`  
**SoC:** MediaTek MT6835 / Dimensity 6300  
**GPU:** ARM Mali-G57 MC2  
**Bootloader:** locked; no flashing or device modifications  
**Tested source commit:** `aaa5c2d0415cbca8fdaa12c369cd48bf07bbdfa7`  
**Build:** Android aarch64 `gles-test`, GitHub Actions run `48816790136`, artifact `gles-test-aarch64-android`  
**Binary tested on phone:** `/data/local/tmp/gles-test` (temporary test binary; not a vendor file)

## What was run

The CI-built test was pushed to the phone and run as the Android shell user. It:

1. Loads Android EGL + GLES libraries.
2. Requests an **OpenGL ES 3.1** context.
3. Creates a **64×64 offscreen pbuffer**.
4. Compiles + links a vertex/fragment shader pair (`#version 310 es`).
5. Uploads a colored triangle VBO.
6. Clears the pbuffer, reads the background pixel, draws, reads the center pixel with `glReadPixels`.
7. Checks `glGetError`, verifies the rendered center pixel differs from background, then cleans up.

The test was rebuilt after correcting EGL constants and pbuffer/context attributes. CI compilation itself was not treated as phone proof; this document records the separate phone run.

## Phone result

```text
EGL Vendor: Android
EGL Version: 1.4 Android META-EGL
EGL initialized: 1.4
Loaded EGL from: /system/lib64/libEGL.so
Loaded GLESv2 from: /system/lib64/libGLESv2.so

GLES Version: OpenGL ES 3.2 v1.r38p1
GLES Vendor: ARM
GLES Renderer: Mali-G57 MC2

Vertex shader compiled
Fragment shader compiled
Program linked
VBO created: 1
Readback pixel (center): RGBA [131, 58, 66, 255]; background RGBA [26, 26, 26, 255]
GLES 3.1 vendor lib test: PASSED
```

Attempts to load `/vendor/lib64` / `/vendor/lib64/egl` EGL/GLES libraries failed; rendering worked through `/system/lib64`. The runtime reports **OpenGL ES 3.2**, while the test requests GLES 3.1. **ARM Mali-G57 MC2 acceleration is confirmed for this test**; this is not proof that iOS, CoreAnimation, Metal, Panfrost, or full GPU compositing works.

## Hardware checks (read-only)

- `ro.hardware.egl`: `mali`
- `/dev/mali0`: present, `crw-rw-rw-`, `system:graphics`
- `/dev/dri/card0`: present, `crw-rw----`, `system:system`
- `/dev/input`: `event0`–`event7` present
- `ro.product.model` / `ro.product.device`: `V2440`
- No phone serial, account, location, vendor image, kernel image, or private data recorded.

## Still unproven

- iOS `xnuhost` integration
- CoreAnimation / SpringBoard rendering
- Metal translation
- DRM/KMS display takeover + safe restore
- Panfrost kernel driver vs Android vendor Mali
- GPU compositing area `gpu`
- PanVK
- frame rate / stability / thermals
- touch, audio, Wi-Fi, storage, modem, persistence
- any iOS boot
