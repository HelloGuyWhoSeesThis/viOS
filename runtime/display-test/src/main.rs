// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 HelloGuyWhoSeesThis
//! Minimal DRM/KMS display test for MediaTek MMSYS on vivo V50 Lite 5G
//! Tests: open card0, find DSI connector, mode-set, dumb buffer, page-flip, draw gradient.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr;
use std::slice;
use libc::{c_int, c_uint, c_ulong, c_void, mmap, munmap, MAP_SHARED, PROT_READ, PROT_WRITE};
use nix::fcntl::{open, OFlag};
use nix::sys::stat::Mode;
use thiserror::Error;

const DRM_IOCTL_BASE: c_ulong = 0x44;
const DRM_IOCTL_MODE_GETRESOURCES: c_ulong = DRM_IOCTL_BASE | (0x00 << 13);
const DRM_IOCTL_MODE_GETCONNECTOR: c_ulong = DRM_IOCTL_BASE | (0x03 << 13);
const DRM_IOCTL_MODE_GETENCODER: c_ulong = DRM_IOCTL_BASE | (0x04 << 13);
const DRM_IOCTL_MODE_GETCRTC: c_ulong = DRM_IOCTL_BASE | (0x05 << 13);
const DRM_IOCTL_MODE_SETCRTC: c_ulong = DRM_IOCTL_BASE | (0x06 << 13);
const DRM_IOCTL_MODE_ADDFB: c_ulong = DRM_IOCTL_BASE | (0x07 << 13);
const DRM_IOCTL_MODE_RMVB: c_ulong = DRM_IOCTL_BASE | (0x08 << 13);
const DRM_IOCTL_MODE_PAGE_FLIP: c_ulong = DRM_IOCTL_BASE | (0x09 << 13);
const DRM_IOCTL_MODE_CREATE_DUMB: c_ulong = DRM_IOCTL_BASE | (0x0c << 13);
const DRM_IOCTL_MODE_MAP_DUMB: c_ulong = DRM_IOCTL_BASE | (0x0e << 13);
const DRM_IOCTL_MODE_DESTROY_DUMB: c_ulong = DRM_IOCTL_BASE | (0x0f << 13);

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_card_res {
    fb_id_ptr: u64,
    crtc_id_ptr: u64,
    connector_id_ptr: u64,
    encoder_id_ptr: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_get_connector {
    connector_id: u32,
    encoders_ptr: u64,
    modes_ptr: u64,
    props_ptr: u64,
    prop_values_ptr: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    _pad: [u32; 3],
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_modeinfo {
    clock: u32,
    hdisplay: u32,
    hsync_start: u32,
    hsync_end: u32,
    htotal: u32,
    hsqe: u32,
    vdisplay: u32,
    vsync_start: u32,
    vsync_end: u32,
    vtotal: u32,
    vsqe: u32,
    vscan: u32,
    vrefresh: u32,
    flags: u32,
    type_: u32,
    name: [u8; 32],
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_get_encoder {
    encoder_id: u32,
    encoder_type: u32,
    crtc_id: u32,
    possible_crtcs: u32,
    possible_clones: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_crtc {
    crtc_id: u32,
    fb_id: u32,
    x: u32,
    y: u32,
    gamma_size: u32,
    mode_valid: u32,
    mode: drm_mode_modeinfo,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_create_dumb {
    height: u32,
    width: u32,
    bpp: u32,
    flags: u32,
    handle: u32,
    pitch: u32,
    size: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_map_dumb {
    handle: u32,
    pad: u32,
    offset: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_destroy_dumb {
    handle: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_fb_cmd {
    fb_id: u32,
    width: u32,
    height: u32,
    pitch: u32,
    bpp: u32,
    depth: u32,
    handle: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
struct drm_mode_page_flip {
    crtc_id: u32,
    fb_id: u32,
    flags: u32,
    reserved: u32,
    user_data: u64,
}

#[derive(Error, Debug)]
enum Error {
    #[error("ioctl failed: {0}")]
    Ioctl(String),
    #[error("no connector found")]
    NoConnector,
    #[error("no suitable mode")]
    NoMode,
    #[error("mmap failed")]
    Mmap,
    #[error("stdin: {0}")]
    StdIo(#[from] std::io::Error),
    #[error("nix: {0}")]
    Nix(#[from] nix::Error),
}

type Result<T> = std::result::Result<T, Error>;

fn ioctl(fd: c_int, request: c_ulong, arg: *mut c_void) -> Result<c_int> {
    let ret = unsafe { libc::ioctl(fd, request.try_into().unwrap(), arg) };
    if ret < 0 {
        Err(Error::Ioctl(format!("ioctl {:#x} failed: {}", request, std::io::Error::last_os_error())))
    } else {
        Ok(ret)
    }
}

struct DrmDevice {
    fd: OwnedFd,
}

impl DrmDevice {
    fn open(path: &str) -> Result<Self> {
        let fd = open(path, OFlag::O_RDWR | OFlag::O_CLOEXEC, Mode::empty())?;
        // nix::fcntl::open returns RawFd (i32), convert to OwnedFd
        let owned_fd = unsafe { OwnedFd::from_raw_fd(fd) };
        Ok(Self { fd: owned_fd })
    }

    fn get_resources(&self) -> Result<drm_mode_card_res> {
        let mut res = drm_mode_card_res::default();
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_GETRESOURCES, &mut res as *mut _ as *mut c_void)?;
        Ok(res)
    }

    fn get_connector(&self, connector_id: u32) -> Result<drm_mode_get_connector> {
        let mut conn = drm_mode_get_connector::default();
        conn.connector_id = connector_id;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_GETCONNECTOR, &mut conn as *mut _ as *mut c_void)?;
        Ok(conn)
    }

    fn get_encoder(&self, encoder_id: u32) -> Result<drm_mode_get_encoder> {
        let mut enc = drm_mode_get_encoder::default();
        enc.encoder_id = encoder_id;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_GETENCODER, &mut enc as *mut _ as *mut c_void)?;
        Ok(enc)
    }

    fn get_crtc(&self, crtc_id: u32) -> Result<drm_mode_crtc> {
        let mut crtc = drm_mode_crtc::default();
        crtc.crtc_id = crtc_id;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_GETCRTC, &mut crtc as *mut _ as *mut c_void)?;
        Ok(crtc)
    }

    fn set_crtc(&self, crtc: &mut drm_mode_crtc) -> Result<()> {
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_SETCRTC, crtc as *mut _ as *mut c_void)?;
        Ok(())
    }

    fn create_dumb(&self, width: u32, height: u32, bpp: u32) -> Result<drm_mode_create_dumb> {
        let mut req = drm_mode_create_dumb::default();
        req.width = width;
        req.height = height;
        req.bpp = bpp;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_CREATE_DUMB, &mut req as *mut _ as *mut c_void)?;
        Ok(req)
    }

    fn map_dumb(&self, handle: u32) -> Result<u64> {
        let mut req = drm_mode_map_dumb::default();
        req.handle = handle;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_MAP_DUMB, &mut req as *mut _ as *mut c_void)?;
        Ok(req.offset)
    }

    fn destroy_dumb(&self, handle: u32) -> Result<()> {
        let mut req = drm_mode_destroy_dumb::default();
        req.handle = handle;
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_DESTROY_DUMB, &mut req as *mut _ as *mut c_void)?;
        Ok(())
    }

    fn add_fb(&self, fb: &mut drm_mode_fb_cmd) -> Result<()> {
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_ADDFB, fb as *mut _ as *mut c_void)?;
        Ok(())
    }

    fn page_flip(&self, crtc_id: u32, fb_id: u32) -> Result<()> {
        let mut req = drm_mode_page_flip::default();
        req.crtc_id = crtc_id;
        req.fb_id = fb_id;
        req.flags = 0; // DRM_MODE_PAGE_FLIP_EVENT
        ioctl(self.fd.as_raw_fd(), DRM_IOCTL_MODE_PAGE_FLIP, &mut req as *mut _ as *mut c_void)?;
        Ok(())
    }
}

const CONNECTOR_TYPE_DSI: u32 = 16; // DRM_MODE_CONNECTOR_DSI

fn main() -> Result<()> {
    println!("=== MediaTek MMSYS DRM/KMS Display Test ===");
    println!("Target: vivo V50 Lite 5G (V2440) - MT6835 Mali-G57");
    println!("DRM device: /dev/dri/card0");
    println!();

    // Open DRM device
    let drm = DrmDevice::open("/dev/dri/card0")?;
    println!("Opened /dev/dri/card0 (fd={})", drm.fd.as_raw_fd());

    // Get resources
    let res = drm.get_resources()?;
    println!("Resources: {} connectors, {} CRTCs, {} encoders, {} FBs",
        res.count_connectors, res.count_crtcs, res.count_encoders, res.count_fbs);
    println!("  Min/Max: {}x{} - {}x{}", res.min_width, res.min_height, res.max_width, res.max_height);

    // Read connector IDs
    let mut connector_ids = vec![0u32; res.count_connectors as usize];
    if res.connector_id_ptr != 0 {
        unsafe {
            ptr::copy_nonoverlapping(res.connector_id_ptr as *const u32, connector_ids.as_mut_ptr(), res.count_connectors as usize);
        }
    }

    // Find DSI connector
    let mut dsi_connector_id = None;
    let mut dsi_connector = None;
    let mut dsi_mode = None;

    for &conn_id in &connector_ids {
        let conn = drm.get_connector(conn_id)?;
        println!("Connector {}: type={}, id={}, connected={}, modes={}, encoder={}",
            conn_id, conn.connector_type, conn.connector_type_id, conn.connection, conn.count_modes, conn.encoder_id);

        if conn.connector_type == CONNECTOR_TYPE_DSI && conn.connection == 1 { // connected
            dsi_connector_id = Some(conn_id);
            dsi_connector = Some(conn);

            // Read modes
            if conn.count_modes > 0 && conn.modes_ptr != 0 {
                let mut modes = vec![drm_mode_modeinfo::default(); conn.count_modes as usize];
                unsafe {
                    ptr::copy_nonoverlapping(conn.modes_ptr as *const drm_mode_modeinfo, modes.as_mut_ptr(), conn.count_modes as usize);
                }
                for m in &modes {
                    let name = String::from_utf8_lossy(&m.name).trim_end_matches('\0').to_string();
                    println!("  Mode: {}x{} @{}Hz flags={:#x} type={:#x} name={}",
                        m.hdisplay, m.vdisplay, m.vrefresh, m.flags, m.type_, name);
                    // Look for 1080x2392 or closest
                    if m.hdisplay == 1080 && m.vdisplay == 2392 {
                        dsi_mode = Some(*m);
                        println!("    -> SELECTED (exact match 1080x2392)");
                    }
                }
                if dsi_mode.is_none() && !modes.is_empty() {
                    dsi_mode = Some(modes[0]);
                    println!("    -> SELECTED first mode: {}x{}", modes[0].hdisplay, modes[0].vdisplay);
                }
            }
            break;
        }
    }

    let connector_id = dsi_connector_id.ok_or(Error::NoConnector)?;
    let connector = dsi_connector.ok_or(Error::NoConnector)?;
    let mode = dsi_mode.ok_or(Error::NoMode)?;

    println!("\nSelected connector: {} (DSI)", connector_id);
    println!("Mode: {}x{} @{}Hz", mode.hdisplay, mode.vdisplay, mode.vrefresh);

    // Get encoder
    let encoder = drm.get_encoder(connector.encoder_id)?;
    println!("Encoder: {} (crtc={})", encoder.encoder_id, encoder.crtc_id);

    // Get CRTC and SAVE original state for restoration
    let mut original_crtc = drm.get_crtc(encoder.crtc_id)?;
    println!("CRTC: {} (fb={}, x={}, y={})", original_crtc.crtc_id, original_crtc.fb_id, original_crtc.x, original_crtc.y);
    println!("  Original mode: {}x{} @{}Hz", original_crtc.mode.hdisplay, original_crtc.mode.vdisplay, original_crtc.mode.vrefresh);

    let mut crtc = original_crtc;

    // Create dumb buffer
    println!("\nCreating dumb buffer: {}x{} 32bpp...", mode.hdisplay, mode.vdisplay);
    let dumb = drm.create_dumb(mode.hdisplay, mode.vdisplay, 32)?;
    println!("  Handle: {}, Pitch: {}, Size: {}", dumb.handle, dumb.pitch, dumb.size);

    // Map dumb buffer
    let offset = drm.map_dumb(dumb.handle)?;
    println!("  Offset: {:#x}", offset);

    let fb_ptr = unsafe {
        mmap(ptr::null_mut(), dumb.size as usize, PROT_READ | PROT_WRITE, MAP_SHARED, drm.fd.as_raw_fd(), offset as i64)
    };
    if fb_ptr == libc::MAP_FAILED {
        return Err(Error::Mmap);
    }
    let fb_slice = unsafe { slice::from_raw_parts_mut(fb_ptr as *mut u32, (dumb.size / 4) as usize) };
    println!("  Mapped at {:p}, {} pixels", fb_ptr, fb_slice.len());

    // Draw gradient test pattern
    println!("Drawing gradient test pattern...");
    for y in 0..mode.vdisplay {
        for x in 0..mode.hdisplay {
            let idx = (y * dumb.pitch / 4 + x) as usize;
            let r = (x * 255 / mode.hdisplay) as u32;
            let g = (y * 255 / mode.vdisplay) as u32;
            let b = ((x + y) * 255 / (mode.hdisplay + mode.vdisplay)) as u32;
            fb_slice[idx] = (r << 16) | (g << 8) | b | 0xFF000000; // ARGB8888
        }
    }
    println!("Pattern drawn.");

    // Add framebuffer
    let mut fb_cmd = drm_mode_fb_cmd::default();
    fb_cmd.width = mode.hdisplay;
    fb_cmd.height = mode.vdisplay;
    fb_cmd.pitch = dumb.pitch;
    fb_cmd.bpp = 32;
    fb_cmd.depth = 24;
    fb_cmd.handle = dumb.handle;
    drm.add_fb(&mut fb_cmd)?;
    println!("Framebuffer created: fb_id={}", fb_cmd.fb_id);

    // Set CRTC with new framebuffer
    crtc.fb_id = fb_cmd.fb_id;
    crtc.x = 0;
    crtc.y = 0;
    crtc.mode = mode;
    crtc.mode_valid = 1;
    drm.set_crtc(&mut crtc)?;
    println!("CRTC set with new framebuffer.");

    // Page flip
    println!("Page flipping...");
    drm.page_flip(crtc.crtc_id, fb_cmd.fb_id)?;
    println!("Page flip submitted!");

    // Wait for user to see it
    println!("\n*** Test pattern should be visible on screen ***");
    println!("Press Enter to restore original display and exit...");
    let mut _input = String::new();
    std::io::stdin().read_line(&mut _input)?;

    // RESTORE original CRTC state BEFORE cleanup
    println!("Restoring original display...");
    drm.set_crtc(&mut original_crtc)?;
    println!("Original CRTC restored.");

    // Cleanup: destroy dumb buffer, unmap
    println!("Cleaning up test resources...");
    unsafe { munmap(fb_ptr, dumb.size as usize); }
    drm.destroy_dumb(dumb.handle)?;
    println!("Done. Display should be back to normal.");

    Ok(())
}