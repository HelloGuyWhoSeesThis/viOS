# AGENTS.md — ViOS (vivo V50 Lite 5G / Dimensity 6300)

## UI naming (user rule, 2026-12-25)
The phone runs **Origin OS** (vivo's "Origin" UI). Do **not** call it "One UI" (that is Samsung's).
When referring to the host Android UI, say "Origin". (OneiOS tooling logs use "One UI" as a generic
term for the host framework — quote those logs as-is, but use "Origin" in our own wording.)

## Safety Rule (highest priority — user rule, 2026-12-12; clarified 2026-12-18)
**If anything has a chance of bricking the phone or losing data (files deleted, overwritten or lost on storage), stop immediately.**
- "Chance" is enough to stop, not just "likely." Stop immediately, ask the user, and wait for an explicit yes when any risk exists.
- **What "data loss" means (user clarification, 2026-12-18):** files deleted/overwritten/lost on storage. Transient in-memory / active-process state (running processes, RAM) is excluded — do not count it as data loss. The concern is bricking the phone or losing persistent files/data.
- **Persistence test (user, 2026-12-12): if an action leaves nothing behind after a reboot, it is allowed — but still ask first.** Everything that survives a reboot (partition/NVRAM writes, flashed images, installed system apps, `/data` changes meant to last) is treated as a brick/data-loss risk and needs an explicit yes.
- Assume non-zero risk unless a read-only, unprivileged, reversible test proves otherwise.
- Never modeset/write DRM/KMS state, never write MTK partitions or `nvram`/`nvdata`/`nvcfg`/`protect1`/`protect2`/`persist`, never reflash, never unlock, never `adb remount`, never repartition, never format/wipe `/data`.
- Never overwrite or delete a working component (`diag`, vendor blobs, boot assets) in place; test a copy in memory / `/data/local/tmp` only.
- `/data` is user data: no destructive writes, no unbounded allocations that could trigger LMKD/panic or fill storage.
- Prefer plans that survive a full phone restart with Android fully intact.

## iOSOnAnd Tracker
This port is tracked at: https://hackios.appaiproxy.com/device/vivo-v50-lite-5g
Follow the iosonand-tracker skill (.claude/skills/iosonand-tracker/SKILL.md; latest at https://hackios.appaiproxy.com/SKILL.md).

### Tracker Update Preferences
Ask once how tracker updates and release posts should go (auto, ask, off in ~/.config/iosonand/agent-prefs.json).
Update after a phone boot or release as chosen.
Always ask and show the file and caption before uploading any image or video.
Only claim what a log, capture or pushed document shows.
Also write the language and crate-import rule from step 11 there.

## Language & Crate Import Rules (from project spec §11)

1. **Popular crates.io libraries first** — use standard libraries for formats and protocols:
   uefi, ndroid-sparse, lzfse_rust, lzma-rs, late2, zip, plist, simple_asn1, object, goblin, gimli, ddr2line, macos-unifiedlogs, ureq, clap, etc.

2. **OneiOS library crates** — import kshaynexus/OneiOS library crates directly in Cargo.toml as Cargo git dependencies (MIT):
   `
   oneios-image = { git = "https://github.com/akshaynexus/OneiOS", rev = "<commit>" }
   `
   Cargo discovers both workspaces automatically.
   Host/phone tooling (	ools/oneios-tool/crates/*, Rust 1.95+):
   - oneios-image, oneios-imagebuild, oneios-tweaks, oneios-ios, oneios-sym, oneios-ksym
   - oneios-log, oneios-ioslog, oneios-a64, oneios-prelink, oneios-kernel
   - oneios-phone, oneios-package, oneios-serve, oneios-conf, oneios-json, oneios-common
   On-device runtime (untime/*, Rust 1.85+):
   - xh-core, xnuhost-abi, xnuloader, onebridges, onecamera, oneencoder
   - oneios-display, oneios-switches, xnuhost, oneios-gunyah, drm2kgsl-sys

3. **Existing CLIs** — install and call existing Rust CLIs instead of reimplementing:
   - cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool
   - cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool

4. **Only when nothing above covers it** — write new code in Rust for boot tools, loaders, UEFI applications, host and flashing tools, daemons, services and driver logic behind a thin C/C++ shim.
   Keep licenses and credit every imported or reused crate.
   Use C or C++ only where Rust cannot go: XNU itself, IOKit's C++ interfaces, patches to existing C/C++ code, vendor ABIs.
   No Python in anything that ships or runs on the device. Python is fine for small development scripts.

5. **Android launcher** — use Kotlin for the application UI. Keep privileged operations in a clearly separated backend (Rust daemon).
