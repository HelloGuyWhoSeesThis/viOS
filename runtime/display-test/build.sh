#!/bin/bash
# Build display-test for Android aarch64
# Requires: rustup target add aarch64-linux-android
#           Android NDK (for linker)

set -e

echo "Building display-test for aarch64-linux-android..."

# Check if target is installed
if ! rustup target list --installed | grep -q "aarch64-linux-android"; then
    echo "Installing aarch64-linux-android target..."
    rustup target add aarch64-linux-android
fi

# Build
cargo build --release --target aarch64-linux-android

echo ""
echo "Build complete!"
echo "Binary: target/aarch64-linux-android/release/display-test"
echo ""
echo "To run on device:"
echo "  adb push target/aarch64-linux-android/release/display-test /data/local/tmp/"
echo "  adb shell \"chmod +x /data/local/tmp/display-test\""
echo "  adb shell \"su -c '/data/local/tmp/display-test'\""