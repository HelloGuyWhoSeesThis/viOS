# CLAUDE.md — ViOS Project Context

**Before starting any work on this project, READ `HANDOFF.md` first.** It contains the current project state, verified findings, blockers, and next steps. A fresh session must be able to continue from HANDOFF.md without relying on previous conversation.

---

This project ports iOS to the vivo V50 Lite 5G (V2440, Dimensity 6300 / MT6835, Mali-G57 MC2) with a LOCKED bootloader.

## Non-Negotiable Constraints
- Bootloader MUST remain locked — no unlocking, no flashing that requires unlock
- iOS must be launchable from the phone itself (Android app, one-tap)
- Root setup: DFRoot + KazeSU (KernelSU-based) — verify capabilities, don't replace without approval
- Convenience: one-tap Start/Stop/Return, progress, logs, persistent data, crash recovery

## Architecture: Hosted XNU (process-based) with OpenGL ES 3.1 via Panfrost
- xnuhost (adapted from OneiOS) runs XNU as Linux process
- onebridges MediaTek backends: display (DRM/KMS), GPU (GLES 3.1 → Panfrost), codecs (MediaCodec), audio (AAudio), input (evdev), sensors (IIO), network (nl80211)
- Android launcher app (Kotlin) + root daemon (Rust) manage lifecycle
- iOS rootfs in loop-mounted sparse image on /data (no repartition)

## Key Repositories to Follow
- OneiOS (akshaynexus/OneiOS) — xh-core, xnuhost-abi, xnuloader, onebridges, xnuhost crates (MIT)
- UniXNU-tb365fc (LittleStar-OuO/UniXNU-tb365fc) — MT6835 device tree, UEFI, XNU bring-up
- hakios-mt6768 / xnu-kernel-mtk-helio — MediaTek XNU patches (MT6768/69, Mali-G52)

## Tracker
Device slug: vivo-v50-lite-5g
Repo: HelloGuyWhoSeesThis/viOS (renamed from hamzaphone34861-ship-it/viOS for privacy; old URL redirects)
