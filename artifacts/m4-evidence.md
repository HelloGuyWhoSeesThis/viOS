# M4 Evidence — hosted image set built and staged on V2440 (image-check gate)

- Date: 2026-12-25 (build finished 2026-12-24/25 in WSL2 Ubuntu; staged on phone 2026-12-25).
- Phone: vivo V50 Lite 5G (`V2440`, serial `<serial>`), root via KazeSU (`uid=0`, `u:r:ksu:s0`).
- Milestone: M4 of `docs/plan-ios-boot-v2440.md` — build the iOS 27.2.1 (24B156) image set and pass
  `oneios-tool phone image-check` on the staged set.
- Host build: WSL2 Ubuntu, fork `~/OneiOS` (`HelloGuyWhoSeesThis/OneiOS`), profile `24B156`.
- Build command: `~/OneiOS/tools/oneios-tool/target/release/oneios-tool build all --profile 24B156 --jobs 2` (rc=0).

## Result

**M4 gate met — `phone image-check` passes on the staged image set.**

```
$ tools/oneios-tool/target/release/oneios-tool phone image-check -s <serial>
image: manifest.json and the 59 files it lists agree
(rc=0)
```

`manifest.json` lists 60 entries; 1 is the mutable session config `overlay/userland/xnuhost.conf`,
which `image-check` skips by design, and the other 59 agree with the staged files.

## Host build artifacts

- Image set: `out/image/24B156/` — 61 files, 18,559,366,282 bytes (18 GB).
- Build end line:
  `[image] ok: 61 files, format 1, iOS 27.2.1 (24B156), 18559366282 bytes; manifest.json ca90388e34fef05c36ce429ab7954488a274c0d399cf5463af1b0029b305c1a2, kernel.kc 492ff8463a48bf7a00cec461caace54dfca0b6fc640c7c13699628edb15ed180, data.seed 1460d73ffe3d44251dbceff01921fb8aac5d08783d5dbab9f870f29e20a7972a`
- Host read-only verification (`oneios-tool image verify out/image/24B156`):
  `ok: ios-27.2.1-24B156-iPhone18-2 format 1, 60 files, 18559348235 bytes` (the 60 listed files;
  `manifest.json` itself makes the 61-file set).
- Manifest SHA-256 `ca90388e34fef05c36ce429ab7954488a274c0d399cf5463af1b0029b305c1a2`
  (60 entries, format 1, version 27.2.1, build 24B156).
- Kernel collection `kernel.kc` SHA-256 `492ff8463a48bf7a00cec461caace54dfca0b6fc640c7c13699628edb15ed180`.
- Data seed `data.seed` SHA-256 `1460d73ffe3d44251dbceff01921fb8aac5d08783d5dbab9f870f29e20a7972a`.
- Runtime package: `out/release/oneios-runtime-0.0.0-dev-arm64.tar.zst` (sha256
  `b1ea0f48bf7e7ace1aa29564e6d04bae2a49984aa1a5a5a5db87f16251b4ff0a`), unpacked to `out/m4-runtime/`.
- Archive: `out/image/OneiOS_iOS27.2.1_24B156_iPhone18-2.tar.zst` (11,529,737,140 bytes, sha256
  `c263a2f832923ae11de5dc2dc723648f1b26eabb1b296f1daa69e88e43b97005`) + `.sha256`.
- Fork fixes carried by the build: `66858ba4` (prelink pair name), `772cf063` (`ios-clang`
  `-Wno-unknown-attributes`), `e538fd77` (`corefp-stage.sh` requires `libCoreFP.so`).

## On-phone staging (user-space only)

Phone state before staging: `/data/local/tmp/oneios` did not exist, no session open
(`su` pid check: none), `/data` free `65,737,968 KiB` (~62.7 GiB).

1. Created only `/data/local/tmp/oneios` (root:root, mode 0700).
2. Installed the fork scripts with `oneios-tool app stage-scripts -s <serial>`:
   - `oneios_switch.sh` `be2831cd7ae8b3660c18fe5260e5d8ed47778bace19e49486176f7fdbf5466dc`
   - `oneios_return.sh` `d68aecd656303b0b98ca22c2a2b716aa4abb76d38201f3f55883aba0cd80f402`
   - `bin/oneios_root.sh` `30afbff468d92fe5f65e1bf125abacce6f2b5bbe0528c133a034fb6fec490810`
3. Staged the runtime with `oneios-tool phone stage runtime out/m4-runtime`:
   `@@OK finish runtime 0.0.0-dev` (48 s, 76 files, 104 MB). `runtime.conf`: version `0.0.0-dev`,
   session_abi 1, xnuhost `bin/xnuhost`, image_formats 1, placeholder 0, kernel build id
   `xnu-12377.121.6-ios-27.2.1-24B156-529782de4370`.
4. Staged the image set with `oneios-tool phone stage image out/image/24B156` (first import through
   `oneios_root.sh begin/receive/finish image`, 9m55s): `@@OK finish image 27.2.1`.
   `image.conf`: version `27.2.1`, format 1, build `24B156`, bytes `18559366282`.
   The staging temp folder `/data/local/tmp/oneios-stage-tmp` was removed.
5. `phone status -s <serial>` now reports:
   - `@@RESULT stage present`
   - `@@RESULT runtime 0.0.0-dev 1 bin/xnuhost 1 0`
   - `@@RESULT image 1 27.2.1 24B156 18559366282`
   - `@@RESULT kernel image unknown 492ff8463a48bf7a00cec461caace54dfca0b6fc640c7c13699628edb15ed180 0`
   - `@@RESULT session none never`
   - `@@RESULT ready 1`
6. `/data` after staging: `48,251,300 KiB` free at finish (2026-12-25T11:21:53Z), `47,714,160 KiB`
   (~45.5 GiB) at the evidence capture a minute later; 80% used. No session was started.

Staged key files' SHA-256 read back from the phone (`phone sums` / `sha256sum`):
- `image/kernel.kc` `492ff8463a48bf7a00cec461caace54dfca0b6fc640c7c13699628edb15ed180`
- `image/kernel.kc.hashes` `a019ca25ebf058fd8b1b607ed11c8a0d5678ec3e39cc15858d7128009ae6a89d`
- `image/manifest.json` `ca90388e34fef05c36ce429ab7954488a274c0d399cf5463af1b0029b305c1a2`
- `image/os.img` `dbd4bad7728c37d0ba727aa2001c9927d83f05aa8783837f63a70a1a6bff9be8`
- `image/systemos.img` `351e055403cbdbc44f8908b8bb98d5104f3297a0054df21a875cdc4b48145bbb`
- `image/app.img` `9c3cb1579bd2a740191d9c0d3345319ce4f6f960be0e872614fa4cfaee4de011`
- `image/data.seed` `1460d73ffe3d44251dbceff01921fb8aac5d08783d5dbab9f870f29e20a7972a`

All match the host set byte-for-byte.

## Artifacts and integrity

- `artifacts/m4-logs/build-tail.txt` — last 100 lines of the successful build log.
- `artifacts/m4-logs/image-listing.txt`, `manifest-summary.txt`, `image-verify.txt`, `release-info.txt`,
  `fork-commits.txt` — host image set, manifest summary and verification.
- `artifacts/m4-logs/phone-image-check.txt` — exact `phone image-check` output and rc.
- `artifacts/m4-logs/phone-stage-*.txt`, `phone-status.txt`, `phone-sums.txt`,
  `phone-stage-state.txt`, `phone-staged-sha256.txt` — phone staging logs and staged hashes.
- `artifacts/m4-logs/SHA256SUMS` — SHA-256 of the captured log files.

## What this establishes

The hosted iOS 27.2.1 (24B156) image set and the dev runtime are built and staged on the V2440 in
`/data/local/tmp/oneios`, and the staged set passes `oneios-tool phone image-check` with `ready 1`.
Writes were confined to `/data/local/tmp/oneios` (user-space staging); no partition, bootloader,
NVRAM, One UI or `/data` user files were touched, and no session was opened. M5 (first hosted boot)
has not been attempted yet.
