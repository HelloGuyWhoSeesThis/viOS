# Getting the iOS image set yourself

ViOS does not ship the iOS files it boots and the app does not download them. The kernel
cache, the OS/System/App volumes and the Data seed are built from **Apple's iOS 27.2.1
(24B156) IPSW for iPhone 18,2** — Apple firmware under Apple's terms. Nothing of Apple's is
committed here or in the OneiOS tree (`inputs/` and `out/` are git-ignored), so everyone
builds their own copy from Apple's download servers with `oneios-tool`, the host tool of
[OneiOS](https://github.com/akshaynexus/OneiOS).

This port uses the fork
[HelloGuyWhoSeesThis/OneiOS](https://github.com/HelloGuyWhoSeesThis/OneiOS) at `c93dfd67`
(the full V2440 stability stack; the CI gate pins the same commit in
[`build-xnuhost-v2440.yml`](../.github/workflows/build-xnuhost-v2440.yml)). The fork is
private today — ask the ViOS repository owner if the link does not open; upstream OneiOS is
MIT. The build docs are `docs/building.md` and `tools/oneios-tool/README.md` in that checkout.

## What you need

A Linux x86_64 PC or WSL2 (Ubuntu). No Mac. `docs/building.md` §0 has the full tool table;
for the whole `build all` flow the essentials are:

- `git`, `curl`, `zstd`, `tmux`, `patch`
- Rust via rustup (1.88+; built with 1.98.0) and a C compiler, plus
  `rustup target add aarch64-linux-android aarch64-unknown-none` and
  `rustup component add rustfmt clippy`
- Android NDK 28.2 (`$HOME/Android/Sdk/ndk/28.2.13676358`, or `$NDK` / `$ANDROID_NDK_HOME`)
- stock `clang` and libdispatch (Linux: `libdispatch-dev libblocksruntime-dev`)
- `apfs-fuse` (reads the volumes for the Data seed)
- the iOS user-space toolchain: Xcode 27 + iOS platform on a Mac, or `xtool` + an Xcode `.xip`
  on Linux (`scripts/setup/ios-toolchain.sh` says what is missing)
- disk space: 10.9 GiB of IPSW members (`inputs/24B156/`) + the 18.5 GB image set + build
  caches — allow ~50 GB free
- HTTPS access to Apple's CDN (`updates.cdn-apple.com`)

## 1. Checkout and build `oneios-tool`

```sh
git clone https://github.com/HelloGuyWhoSeesThis/OneiOS.git
cd OneiOS
git checkout c93dfd67
cargo build --release --manifest-path tools/oneios-tool/Cargo.toml
T=tools/oneios-tool/target/release/oneios-tool
```

## 2. One command builds everything

```sh
$T build all --profile 24B156
```

`build all` reads `profiles/ios-27.2.1-iPhone18,2.toml` (build `24B156`) and runs its lanes:
fetch the IPSW members from Apple's CDN into `inputs/24B156/` and check them against the
profile's pins (size, CRC-32, SHA-256/384); decrypt the AEA OS images; build the hosted
kernel and prelink `kernel.kc`; build the guest plug-ins (Metal, camera), the compatibility
dylibs, the helpers and the `sapd` kit; package the runtime; build the image set (copy
`/private/var` out of the OS volume, apply the root tweaks, stage `sapd` and FairPlay — both on
by default — write `manifest.json`, verify every chunk, pack the archive).

Outputs (all under `out/`, git-ignored):

| Output | Path |
|---|---|
| Image set | `out/image/24B156/` — 61 files, ~18.5 GB: `manifest.json`, `os.img`, `systemos.img`, `app.img`, `data.seed`, `kernel.kc`, `trust/`, `overlay/` |
| Image archive | `out/image/OneiOS_iOS27.2.1_24B156_iPhone18-2.tar.zst` (+ `.sha256`) |
| Runtime package | `out/release/oneios-runtime-0.0.0-dev-arm64.tar.zst` (+ `.sha256`, `.runtime.json`) |
| Phone tool | `out/release/oneios-tool-0.0.0-dev-android-arm64` |

To reuse an IPSW fetch you already have (no second download), run the image stage alone:

```sh
$T build image 'profiles/ios-27.2.1-iPhone18,2.toml' \
  --indir inputs/24B156 --no-fetch --out out/image/24B156
```

`--no-camera`, `--no-sapd`, `--no-fairplay` leave a component out; `$T build image --help`
lists every flag. The package version defaults to the local `0.0.0-dev`.

## 3. Put the set on the phone

On the phone: Origin (Android) intact, KazeSU root granted to `com.vios.launcher`, the ViOS
app installed, USB debugging authorised.

```sh
# unpack the runtime package (flat zstd archive -> out/rt is the runtime dir)
mkdir -p out/rt
zstd -dc out/release/oneios-runtime-0.0.0-dev-arm64.tar.zst | tar -xf - -C out/rt

# oneios-tool shells out to `adb` from PATH; WSL2 has none, so name one (env ADB)
export ADB=/mnt/c/.../adb.exe

$T phone stage runtime out/rt            # -> /data/local/tmp/oneios/runtime
$T phone stage image   out/image/24B156  # -> /data/local/tmp/oneios/image
$T phone image-check                     # expect: image: manifest.json and the 59 files it lists agree
$T phone status                          # expect: @@RESULT ready 1 and @@RESULT session none
```

Then open **ViOS** (`com.vios.launcher`) and tap **Start iOS**. To come back to Origin, hold
**Vol+Up + Vol-Down** for about 3 s, or use **Return to Origin** in the app.

All on-phone writes stay in `/data/local/tmp/oneios` (staged runtime, image, guest Data store,
session). No partition, boot image, NVRAM or vendor file is touched; the bootloader stays
locked.

## What is what

- `kernel.kc` is the hosted XNU: prelinked from the runtime's `xnu.macho` and Apple's decoded
  kernelcache.
- `data.seed` is the OS volume's `/private/var` with the root tweaks and (by default) `sapd`
  and FairPlay staged in; `overlay/` carries the userland files the seed's hook places.
- `os.img`, `systemos.img`, `app.img` and `trust/` are Apple's images and trust caches.
- The runtime package is the host side: `xnuhost`, the bridge tools, the kernel, the profiles,
  guest plug-ins and the phone scripts.
- The ViOS app carries neither the image set nor the runtime: it drives the staged runtime and
  image through `viosd`, and `ios.start` runs the phone-side switch.

`oneios-tool phone` can also build the image on the phone itself (`serve`'s `make-image`
request — the OneOS app's path; see the OneiOS README). The steps above are the PC path this
port was built and booted with.

For the exact on-phone sequence this port used, see [`HANDOFF.md`](../HANDOFF.md) §12.
