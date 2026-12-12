// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 HelloGuyWhoSeesThis
//! Diagnostic: probe what DRM ioctls are supported on this device

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use libc::{c_int, c_ulong, c_void};
use nix::fcntl::{open, OFlag};
use nix::sys::stat::Mode;

const DRM_IOCTL_BASE: c_ulong = 0x44;

// Test standard DRM ioctls
const IOCTLS: &[(&str, c_ulong)] = &[
    ("DRM_IOCTL_VERSION", DRM_IOCTL_BASE | (0x00 << 13)),
    ("DRM_IOCTL_GET_MAGIC", DRM_IOCTL_BASE | (0x01 << 13)),
    ("DRM_IOCTL_MODE_GETRESOURCES", DRM_IOCTL_BASE | (0x00 << 13)), // same as version
    ("DRM_IOCTL_MODE_GETCONNECTOR", DRM_IOCTL_BASE | (0x03 << 13)),
    ("DRM_IOCTL_MODE_GETENCODER", DRM_IOCTL_BASE | (0x04 << 13)),
    ("DRM_IOCTL_MODE_GETCRTC", DRM_IOCTL_BASE | (0x05 << 13)),
    ("DRM_IOCTL_MODE_SETCRTC", DRM_IOCTL_BASE | (0x06 << 13)),
    ("DRM_IOCTL_MODE_ADDFB", DRM_IOCTL_BASE | (0x07 << 13)),
    ("DRM_IOCTL_MODE_RMVB", DRM_IOCTL_BASE | (0x08 << 13)),
    ("DRM_IOCTL_MODE_PAGE_FLIP", DRM_IOCTL_BASE | (0x09 << 13)),
    ("DRM_IOCTL_MODE_CREATE_DUMB", DRM_IOCTL_BASE | (0x0c << 13)),
    ("DRM_IOCTL_MODE_MAP_DUMB", DRM_IOCTL_BASE | (0x0e << 13)),
    ("DRM_IOCTL_MODE_DESTROY_DUMB", DRM_IOCTL_BASE | (0x0f << 13)),
    ("DRM_IOCTL_PRIME_HANDLE_TO_FD", DRM_IOCTL_BASE | (0x17 << 13)),
    ("DRM_IOCTL_PRIME_FD_TO_HANDLE", DRM_IOCTL_BASE | (0x18 << 13)),
];

fn main() {
    println!("=== MediaTek DRM Ioctl Probe ===");

    // Open DRM device
    let fd = match open("/dev/dri/card0", OFlag::O_RDWR | OFlag::O_CLOEXEC, Mode::empty()) {
        Ok(fd) => {
            println!("Opened /dev/dri/card0 (fd={})", fd);
            unsafe { OwnedFd::from_raw_fd(fd) }
        }
        Err(e) => {
            eprintln!("Failed to open /dev/dri/card0: {}", e);
            return;
        }
    };

    println!("\nTesting standard DRM ioctls (ENOTTY = not supported):\n");

    for (name, code) in IOCTLS {
        let ret = unsafe { libc::ioctl(fd.as_raw_fd(), *code as i32, std::ptr::null_mut::<c_void>()) };
        let err = std::io::Error::last_os_error();
        let supported = ret >= 0;
        println!("  {:<35} {:#010x} : {} ({})", name, code,
            if supported { "OK" } else { "ENOTTY" }, err);
    }

    // Also try to read the driver name via sysfs
    if let Ok(name) = std::fs::read_to_string("/sys/class/drm/card0/device/driver/module/name") {
        println!("\nDriver module: {}", name.trim());
    }
}