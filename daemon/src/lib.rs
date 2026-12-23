// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol and state machine for `viosd`.
//!
//! Milestone A1 was a stub on purpose: it existed to prove the app <-> daemon channel and
//! the lifecycle contract before anything privileged was involved. Milestone A3 adds a
//! read-only `probe` command on top of that stub; milestone A4 extends that probe with
//! `/proc/bus/input/devices` parsing, binder/ashmem/config presence and the backlight max
//! value. None of it loads a kernel, opens a device node, writes a file, spawns a process
//! or asks for root; `probe` only `stat`s fixed paths (some under `/dev`), reads small
//! text files and lists fixed directories (including `/dev/input`). See
//! `docs/probe-protocol.md`.
//!
//! The channel is newline-delimited JSON over the daemon's own stdin/stdout. That keeps
//! the daemon a child of the app (a closed stdin is a parent that went away, so the
//! daemon cannot outlive it) and it survives the later switch to `su -c`, where a socket
//! would have to cross SELinux domains that are not proven to allow it.

use serde::{Deserialize, Serialize};

/// Protocol revision. Bumped whenever a request or reply changes meaning.
pub const PROTOCOL: u32 = 4;
/// Daemon name used in `hello`.
pub const NAME: &str = "viosd";
/// Crate version, reported by `hello` and `--version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the iOS data set is expected to live later. Read-only, only ever `stat`ed.
pub const IOS_DATA_DIR: &str = "/data/iOS_data";

/// What the daemon is doing. A1 knows two states and neither of them runs anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Idle,
    Running,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Running => "running",
        }
    }
}

/// One request line from the app.
#[derive(Debug, Deserialize)]
pub struct Request {
    /// Echoed back so the app can pair a reply with the command it sent.
    #[serde(default)]
    pub id: Option<u64>,
    pub cmd: String,
}

/// One reply line to the app.
#[derive(Debug, Serialize)]
pub struct Reply {
    pub id: Option<u64>,
    pub cmd: String,
    pub ok: bool,
    pub state: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// An unsolicited log line. The app shows these in its log view.
#[derive(Debug, Serialize)]
pub struct Event {
    pub event: &'static str,
    pub level: &'static str,
    pub line: String,
}

impl Event {
    pub fn info(line: impl Into<String>) -> Self {
        Self { event: "log", level: "info", line: line.into() }
    }

    pub fn warn(line: impl Into<String>) -> Self {
        Self { event: "log", level: "warn", line: line.into() }
    }
}

/// What a single request produced.
pub struct Outcome {
    pub events: Vec<Event>,
    pub reply: Reply,
    /// `shutdown`: answer first, then leave the loop.
    pub exit: bool,
}

/// Daemon state. Deliberately tiny; A1 has nothing to run.
#[derive(Debug, Default)]
pub struct Daemon {
    state: Option<State>,
}

impl Daemon {
    pub fn new() -> Self {
        Self { state: Some(State::Idle) }
    }

    pub fn state(&self) -> State {
        self.state.unwrap_or(State::Idle)
    }

    /// Handle one request. No writes and no spawns anywhere in here; `probe` only stats and
    /// lists fixed paths, so the whole protocol stays unit-testable on the host.
    pub fn handle(&mut self, req: Request) -> Outcome {
        let cmd = req.cmd.trim().to_ascii_lowercase();
        let id = req.id;

        match cmd.as_str() {
            "hello" => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: format!("{NAME} {VERSION}, protocol {PROTOCOL}, stub (no XNU)"),
                    data: Some(self.facts()),
                },
                exit: false,
            },
            "status" => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: format!("state={}", self.state().as_str()),
                    data: Some(self.facts()),
                },
                exit: false,
            },
            // A3: read-only inventory. Works in `idle` and `running`, changes no state.
            "probe" => {
                let report = ProbeReport::collect();
                Outcome {
                    events: report.events(),
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: self.state().as_str(),
                        message: "probe complete (read-only; nothing opened, nothing written)"
                            .to_string(),
                        data: Some(report.json()),
                    },
                    exit: false,
                }
            }
            "start" => {
                if self.state() == State::Running {
                    return Outcome {
                        events: Vec::new(),
                        reply: Reply {
                            id,
                            cmd,
                            ok: true,
                            state: "running",
                            message: "already running (stub)".to_string(),
                            data: None,
                        },
                        exit: false,
                    };
                }
                self.state = Some(State::Running);
                Outcome {
                    events: vec![
                        Event::info("start requested"),
                        Event::info("milestone A2: stub - no XNU, no image set, no device access"),
                        Event::info(format!(
                            "iOS data: {} (read-only check, nothing is written)",
                            ios_data_summary()
                        )),
                        Event::info("state=running (stub)"),
                    ],
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: "running",
                        message: "stub started; nothing is loaded".to_string(),
                        data: None,
                    },
                    exit: false,
                }
            }
            "stop" => {
                let was = self.state();
                self.state = Some(State::Idle);
                Outcome {
                    events: vec![Event::info(format!(
                        "stop requested (was {})",
                        was.as_str()
                    ))],
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: "idle",
                        message: "stopped; nothing was loaded, so nothing is left behind".to_string(),
                        data: None,
                    },
                    exit: false,
                }
            }
            "shutdown" => Outcome {
                events: vec![Event::info("shutdown requested")],
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: "bye".to_string(),
                    data: None,
                },
                exit: true,
            },
            other => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd: other.to_string(),
                    ok: false,
                    state: self.state().as_str(),
                    message: format!("unknown command {other:?}"),
                    data: None,
                },
                exit: false,
            },
        }
    }

    fn facts(&self) -> serde_json::Value {
        let (dir, image) = ios_data_presence();
        serde_json::json!({
            "name": NAME,
            "version": VERSION,
            "protocol": PROTOCOL,
            "pid": std::process::id(),
            "uid": current_uid(),
            "root": current_uid() == Some(0),
            "selinux_context": current_selinux_context(),
            "arch": std::env::consts::ARCH,
            "stub": true,
            "state": self.state().as_str(),
            "ios_data_dir": dir,
            "ios_data_image": image,
        })
    }
}

/// `(directory exists, ios.img exists)`. A failed `stat` (EACCES, ENOENT) is `false`;
/// nothing here claims a directory is absent when it might only be unreadable, so the
/// two flags are reported as seen, not as truth about the phone.
pub fn ios_data_presence() -> (bool, bool) {
    let dir = std::fs::metadata(IOS_DATA_DIR).map(|m| m.is_dir()).unwrap_or(false);
    let image = std::fs::metadata(format!("{IOS_DATA_DIR}/ios.img"))
        .map(|m| m.is_file())
        .unwrap_or(false);
    (dir, image)
}

fn ios_data_summary() -> String {
    match ios_data_presence() {
        (true, true) => format!("{IOS_DATA_DIR} present with ios.img"),
        (true, false) => format!("{IOS_DATA_DIR} present, no ios.img"),
        (false, _) => format!("{IOS_DATA_DIR} absent or not readable"),
    }
}

/// Effective uid from `/proc/self/status`. `None` if it cannot be read.
pub fn current_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

/// Current SELinux domain, read from procfs. `None` when unavailable or denied.
pub fn current_selinux_context() -> Option<String> {
    let context = std::fs::read_to_string("/proc/self/attr/current").ok()?;
    let context = context.trim();
    (!context.is_empty()).then(|| context.to_string())
}

/// Safe read of a small text file from proc/sys or a fixed sysfs attribute. Returns trimmed
/// content or `None`.
fn read_trimmed_text(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Entry names in a directory (sorted), or `None` if the directory or any entry cannot be
/// read. All-or-nothing keeps a failed listing from looking like a complete empty/partial one.
fn dir_entries(path: &str) -> Option<Vec<String>> {
    let entries = std::fs::read_dir(path).ok()?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.ok()?;
        names.push(entry.file_name().into_string().ok()?);
    }
    names.sort();
    Some(names)
}

/// One record parsed from `/proc/bus/input/devices` (text only; no device node is opened).
#[derive(Debug, Clone, PartialEq, Eq)]
struct InputDevice {
    name: String,
    handlers: Vec<String>,
    event: Option<String>,
}

fn is_event_handler(token: &str) -> bool {
    token
        .strip_prefix("event")
        .map(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or(false)
}

fn flush_input_device(
    name: &mut Option<String>,
    handlers: &mut Vec<String>,
    devices: &mut Vec<InputDevice>,
) {
    if let Some(name) = name.take() {
        let event = handlers.iter().find(|h| is_event_handler(h)).cloned();
        devices.push(InputDevice { name, handlers: std::mem::take(handlers), event });
    } else {
        handlers.clear();
    }
}

/// Parse the kernel's `/proc/bus/input/devices` text. Tolerant of malformed lines; a record
/// without an `N: Name="..."` line is dropped. Order follows the file. The name is the raw
/// text between the outer double quotes: the kernel prints device names verbatim, so no
/// backslash/quote unescaping is applied.
fn parse_input_devices(text: &str) -> Vec<InputDevice> {
    let mut devices = Vec::new();
    let mut name: Option<String> = None;
    let mut handlers: Vec<String> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            flush_input_device(&mut name, &mut handlers, &mut devices);
        } else if let Some(rest) = line.strip_prefix("N: Name=") {
            flush_input_device(&mut name, &mut handlers, &mut devices);
            let raw = rest.trim();
            let n = raw.strip_prefix('"').unwrap_or(raw);
            let n = n.strip_suffix('"').unwrap_or(n);
            if !n.is_empty() {
                name = Some(n.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
            handlers = rest.split_whitespace().map(str::to_string).collect();
        }
    }
    flush_input_device(&mut name, &mut handlers, &mut devices);
    devices
}

/// Input device records from `/proc/bus/input/devices`; `[]` if the file is unreadable.
fn read_input_devices() -> Vec<InputDevice> {
    std::fs::read_to_string("/proc/bus/input/devices")
        .map(|text| parse_input_devices(&text))
        .unwrap_or_default()
}

/// Probe report with events and JSON payload. Collects only; never writes.
struct ProbeReport {
    uid: Option<u32>,
    root: bool,
    selinux_context: Option<String>,
    kernel_release: Option<String>,
    unprivileged_userfaultfd: Option<String>,
    present: PresentFlags,
    dma_heap: Vec<String>,
    vulkan_icd: Vec<String>,
    vulkan_hal: Vec<String>,
    input_nodes: Vec<String>,
    input_devices: Vec<InputDevice>,
    backlight_max: Option<String>,
    ios_data_dir: bool,
    ios_data_image: bool,
}

struct PresentFlags {
    mali0: bool,
    dri_card0: bool,
    dri_render_d128: bool,
    dma_heap_system: bool,
    udmabuf: bool,
    libvulkan: bool,
    vendor_libvulkan: bool,
    lib_glesv2: bool,
    binder: bool,
    hwbinder: bool,
    vndbinder: bool,
    ashmem: bool,
    proc_config_gz: bool,
}

impl ProbeReport {
    fn collect() -> Self {
        let uid = current_uid();
        let root = uid == Some(0);
        let selinux_context = current_selinux_context();
        let kernel_release = read_trimmed_text("/proc/sys/kernel/osrelease");
        let unprivileged_userfaultfd = read_trimmed_text("/proc/sys/vm/unprivileged_userfaultfd");
        let backlight_max =
            read_trimmed_text("/sys/class/leds/lcd-backlight/max_brightness");

        let present = PresentFlags {
            mali0: std::fs::metadata("/dev/mali0").is_ok(),
            dri_card0: std::fs::metadata("/dev/dri/card0").is_ok(),
            dri_render_d128: std::fs::metadata("/dev/dri/renderD128").is_ok(),
            dma_heap_system: std::fs::metadata("/dev/dma_heap/system").is_ok(),
            udmabuf: std::fs::metadata("/dev/udmabuf").is_ok(),
            libvulkan: std::fs::metadata("/system/lib64/libvulkan.so").map(|m| m.is_file()).unwrap_or(false),
            vendor_libvulkan: std::fs::metadata("/vendor/lib64/libvulkan.so").map(|m| m.is_file()).unwrap_or(false),
            lib_glesv2: std::fs::metadata("/system/lib64/libGLESv2.so").map(|m| m.is_file()).unwrap_or(false),
            binder: std::fs::metadata("/dev/binder").is_ok(),
            hwbinder: std::fs::metadata("/dev/hwbinder").is_ok(),
            vndbinder: std::fs::metadata("/dev/vndbinder").is_ok(),
            ashmem: std::fs::metadata("/dev/ashmem").is_ok(),
            proc_config_gz: std::fs::metadata("/proc/config.gz").map(|m| m.is_file()).unwrap_or(false),
        };

        let dma_heap = dir_entries("/dev/dma_heap").unwrap_or_default();
        let input_nodes = dir_entries("/dev/input").unwrap_or_default();
        let input_devices = read_input_devices();

        let mut vulkan_icd = Vec::new();
        for base in ["/system/etc/vulkan/icd.d", "/vendor/etc/vulkan/icd.d", "/product/etc/vulkan/icd.d"] {
            if let Some(entries) = dir_entries(base) {
                for e in entries {
                    if e.ends_with(".json") {
                        let full = format!("{base}/{e}");
                        if std::fs::metadata(&full).map(|m| m.is_file()).unwrap_or(false) {
                            vulkan_icd.push(full);
                        }
                    }
                }
            }
        }
        vulkan_icd.sort();

        let mut vulkan_hal = Vec::new();
        for base in ["/system/lib64/hw", "/vendor/lib64/hw"] {
            if let Some(entries) = dir_entries(base) {
                for e in entries {
                    if e.starts_with("vulkan.") && e.ends_with(".so") {
                        let full = format!("{base}/{e}");
                        if std::fs::metadata(&full).map(|m| m.is_file()).unwrap_or(false) {
                            vulkan_hal.push(full);
                        }
                    }
                }
            }
        }
        vulkan_hal.sort();

        let (ios_data_dir, ios_data_image) = ios_data_presence();

        Self {
            uid,
            root,
            selinux_context,
            kernel_release,
            unprivileged_userfaultfd,
            present,
            dma_heap,
            vulkan_icd,
            vulkan_hal,
            input_nodes,
            input_devices,
            backlight_max,
            ios_data_dir,
            ios_data_image,
        }
    }

    fn events(&self) -> Vec<Event> {
        let uid_str = self.uid.map(|u| u.to_string()).unwrap_or_else(|| "?".to_string());
        let se = self.selinux_context.as_deref().unwrap_or("?");
        let kr = self.kernel_release.as_deref().unwrap_or("?");
        let yes = |b: bool| if b { "yes" } else { "no" };
        let input_devices = self
            .input_devices
            .iter()
            .map(|d| format!("{}={}", d.name, d.event.as_deref().unwrap_or("?")))
            .collect::<Vec<_>>()
            .join(";");

        vec![
            Event::info("probe: read-only inventory (no device nodes opened, nothing written)"),
            Event::info(format!("probe: uid={uid_str} selinux={se} kernel={kr}")),
            Event::info(format!(
                "probe: mali0={} card0={} renderD128={} dma_heap_system={} udmabuf={}",
                yes(self.present.mali0), yes(self.present.dri_card0), yes(self.present.dri_render_d128),
                yes(self.present.dma_heap_system), yes(self.present.udmabuf)
            )),
            Event::info(format!(
                "probe: dma_heap=[{}] vulkan_icd=[{}] vulkan_hal=[{}]",
                self.dma_heap.join(","),
                self.vulkan_icd.join(","),
                self.vulkan_hal.join(",")
            )),
            Event::info(format!(
                "probe: libvulkan={} vendor_libvulkan={} libGLESv2={} ios_data_dir={} ios_data_image={}",
                yes(self.present.libvulkan), yes(self.present.vendor_libvulkan), yes(self.present.lib_glesv2),
                yes(self.ios_data_dir), yes(self.ios_data_image)
            )),
            Event::info(format!(
                "probe: input_nodes=[{}] input_devices=[{}]",
                self.input_nodes.join(","),
                input_devices
            )),
            Event::info(format!(
                "probe: binder={} hwbinder={} vndbinder={} ashmem={} proc_config_gz={} backlight_max={}",
                yes(self.present.binder), yes(self.present.hwbinder), yes(self.present.vndbinder),
                yes(self.present.ashmem), yes(self.present.proc_config_gz),
                self.backlight_max.as_deref().unwrap_or("?")
            )),
        ]
    }

    fn json(&self) -> serde_json::Value {
        let input_devices: Vec<serde_json::Value> = self
            .input_devices
            .iter()
            .map(|d| {
                serde_json::json!({
                    "name": d.name,
                    "handlers": d.handlers,
                    "event": d.event,
                })
            })
            .collect();

        serde_json::json!({
            "read_only": true,
            "uid": self.uid,
            "root": self.root,
            "selinux_context": self.selinux_context,
            "kernel_release": self.kernel_release,
            "unprivileged_userfaultfd": self.unprivileged_userfaultfd,
            "present": {
                "mali0": self.present.mali0,
                "dri_card0": self.present.dri_card0,
                "dri_renderD128": self.present.dri_render_d128,
                "dma_heap_system": self.present.dma_heap_system,
                "udmabuf": self.present.udmabuf,
                "libvulkan": self.present.libvulkan,
                "vendor_libvulkan": self.present.vendor_libvulkan,
                "libGLESv2": self.present.lib_glesv2,
                "binder": self.present.binder,
                "hwbinder": self.present.hwbinder,
                "vndbinder": self.present.vndbinder,
                "ashmem": self.present.ashmem,
                "proc_config_gz": self.present.proc_config_gz,
            },
            "dma_heap": self.dma_heap,
            "vulkan_icd": self.vulkan_icd,
            "vulkan_hal": self.vulkan_hal,
            "input_nodes": self.input_nodes,
            "input_devices": input_devices,
            "backlight_max": self.backlight_max,
            "ios_data_dir": self.ios_data_dir,
            "ios_data_image": self.ios_data_image,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(cmd: &str) -> Request {
        Request { id: Some(7), cmd: cmd.to_string() }
    }

    #[test]
    fn hello_reports_protocol_and_stub() {
        let mut d = Daemon::new();
        let out = d.handle(req("hello"));
        assert!(out.reply.ok);
        assert_eq!(out.reply.id, Some(7));
        assert_eq!(out.reply.state, "idle");
        let data = out.reply.data.expect("hello carries facts");
        assert_eq!(data["protocol"], PROTOCOL);
        assert_eq!(data["stub"], true);
        assert!(data["uid"].is_number() || data["uid"].is_null());
        assert!(data["selinux_context"].is_string() || data["selinux_context"].is_null());
        assert!(!out.exit);
    }

    #[test]
    fn start_and_stop_move_the_state() {
        let mut d = Daemon::new();
        assert_eq!(d.state(), State::Idle);
        let start = d.handle(req("start"));
        assert!(start.reply.ok);
        assert_eq!(start.reply.state, "running");
        assert_eq!(d.state(), State::Running);
        assert!(start.events.iter().any(|e| e.line.contains("stub")));

        let stop = d.handle(req("stop"));
        assert_eq!(stop.reply.state, "idle");
        assert_eq!(d.state(), State::Idle);
    }

    #[test]
    fn start_twice_is_harmless() {
        let mut d = Daemon::new();
        d.handle(req("start"));
        let again = d.handle(req("start"));
        assert!(again.reply.ok);
        assert!(again.reply.message.contains("already running"));
        assert_eq!(again.reply.state, "running");
    }

    #[test]
    fn shutdown_asks_to_exit() {
        let mut d = Daemon::new();
        let out = d.handle(req("shutdown"));
        assert!(out.reply.ok);
        assert!(out.exit);
    }

    #[test]
    fn unknown_command_fails_without_exiting() {
        let mut d = Daemon::new();
        let out = d.handle(req("boot-ios"));
        assert!(!out.reply.ok);
        assert!(!out.exit);
        assert_eq!(out.reply.state, "idle");
    }

    #[test]
    fn commands_are_case_and_space_insensitive() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: None, cmd: "  STATUS ".to_string() });
        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "status");
    }

    #[test]
    fn id_is_optional() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: None, cmd: "status".to_string() });
        assert_eq!(out.reply.id, None);
    }

    #[test]
    fn probe_reports_read_only_inventory() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: Some(9), cmd: "probe".to_string() });

        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "probe");
        assert_eq!(out.reply.message, "probe complete (read-only; nothing opened, nothing written)");
        assert!(!out.exit);
        assert_eq!(out.reply.state, "idle"); // state unchanged

        let data = out.reply.data.clone().expect("probe carries data");
        let obj = data.as_object().expect("probe data is an object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        let mut expected_keys = vec![
            "read_only",
            "uid",
            "root",
            "selinux_context",
            "kernel_release",
            "unprivileged_userfaultfd",
            "present",
            "dma_heap",
            "vulkan_icd",
            "vulkan_hal",
            "input_nodes",
            "input_devices",
            "backlight_max",
            "ios_data_dir",
            "ios_data_image",
        ];
        expected_keys.sort_unstable();
        assert_eq!(keys, expected_keys);

        assert_eq!(data["read_only"], true);
        assert!(data["uid"].is_number() || data["uid"].is_null());
        assert!(data["root"].is_boolean());
        assert_eq!(data["root"], data["uid"].as_u64().unwrap_or(1) == 0);
        assert!(data["selinux_context"].is_string() || data["selinux_context"].is_null());
        assert!(data["kernel_release"].is_string() || data["kernel_release"].is_null());
        assert!(data["unprivileged_userfaultfd"].is_string() || data["unprivileged_userfaultfd"].is_null());

        let present = &data["present"];
        let present_obj = present.as_object().expect("present is an object");
        let mut present_keys: Vec<&str> = present_obj.keys().map(String::as_str).collect();
        present_keys.sort_unstable();
        let mut expected_present = vec![
            "mali0",
            "dri_card0",
            "dri_renderD128",
            "dma_heap_system",
            "udmabuf",
            "libvulkan",
            "vendor_libvulkan",
            "libGLESv2",
            "binder",
            "hwbinder",
            "vndbinder",
            "ashmem",
            "proc_config_gz",
        ];
        expected_present.sort_unstable();
        assert_eq!(present_keys, expected_present);
        for key in &expected_present {
            assert!(present[*key].is_boolean(), "present.{key} must be bool");
        }

        for key in ["dma_heap", "vulkan_icd", "vulkan_hal", "input_nodes"] {
            let arr = data[key].as_array().unwrap_or_else(|| panic!("{key} must be an array"));
            let mut sorted: Vec<&serde_json::Value> = arr.iter().collect();
            sorted.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            assert_eq!(arr.iter().collect::<Vec<_>>(), sorted, "{key} must be sorted strings");
            assert!(arr.iter().all(|v| v.is_string()), "{key} entries must be strings");
        }
        let input_devices =
            data["input_devices"].as_array().expect("input_devices must be an array");
        for device in input_devices {
            let obj = device.as_object().expect("input device must be an object");
            let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, vec!["event", "handlers", "name"]);
            assert!(device["name"].is_string());
            assert!(device["handlers"].is_array());
            assert!(device["handlers"]
                .as_array()
                .unwrap()
                .iter()
                .all(|h| h.is_string()));
            assert!(device["event"].is_string() || device["event"].is_null());
        }
        assert!(data["backlight_max"].is_string() || data["backlight_max"].is_null());
        assert!(data["ios_data_dir"].is_boolean());
        assert!(data["ios_data_image"].is_boolean());

        // Exactly seven info events, in the required order and format.
        assert_eq!(out.events.len(), 7);
        assert!(out.events.iter().all(|e| e.event == "log" && e.level == "info"));
        let line = |i: usize| out.events[i].line.as_str();
        let yes = |b: bool| if b { "yes" } else { "no" };
        let uid_str = data["uid"].as_u64().map(|u| u.to_string()).unwrap_or_else(|| "?".to_string());
        let se = data["selinux_context"].as_str().unwrap_or("?");
        let kr = data["kernel_release"].as_str().unwrap_or("?");
        let join = |key: &str| {
            data[key]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(","))
                .unwrap_or_default()
        };
        assert_eq!(line(0), "probe: read-only inventory (no device nodes opened, nothing written)");
        assert_eq!(line(1), format!("probe: uid={uid_str} selinux={se} kernel={kr}"));
        assert_eq!(
            line(2),
            format!(
                "probe: mali0={} card0={} renderD128={} dma_heap_system={} udmabuf={}",
                yes(present["mali0"].as_bool().unwrap_or(false)),
                yes(present["dri_card0"].as_bool().unwrap_or(false)),
                yes(present["dri_renderD128"].as_bool().unwrap_or(false)),
                yes(present["dma_heap_system"].as_bool().unwrap_or(false)),
                yes(present["udmabuf"].as_bool().unwrap_or(false)),
            )
        );
        assert_eq!(
            line(3),
            format!(
                "probe: dma_heap=[{}] vulkan_icd=[{}] vulkan_hal=[{}]",
                join("dma_heap"),
                join("vulkan_icd"),
                join("vulkan_hal")
            )
        );
        assert_eq!(
            line(4),
            format!(
                "probe: libvulkan={} vendor_libvulkan={} libGLESv2={} ios_data_dir={} ios_data_image={}",
                yes(present["libvulkan"].as_bool().unwrap_or(false)),
                yes(present["vendor_libvulkan"].as_bool().unwrap_or(false)),
                yes(present["libGLESv2"].as_bool().unwrap_or(false)),
                yes(data["ios_data_dir"].as_bool().unwrap_or(false)),
                yes(data["ios_data_image"].as_bool().unwrap_or(false)),
            )
        );
        let device_pairs = input_devices
            .iter()
            .map(|d| {
                format!(
                    "{}={}",
                    d["name"].as_str().unwrap_or(""),
                    d["event"].as_str().unwrap_or("?")
                )
            })
            .collect::<Vec<_>>()
            .join(";");
        assert_eq!(
            line(5),
            format!("probe: input_nodes=[{}] input_devices=[{}]", join("input_nodes"), device_pairs)
        );
        assert_eq!(
            line(6),
            format!(
                "probe: binder={} hwbinder={} vndbinder={} ashmem={} proc_config_gz={} backlight_max={}",
                yes(present["binder"].as_bool().unwrap_or(false)),
                yes(present["hwbinder"].as_bool().unwrap_or(false)),
                yes(present["vndbinder"].as_bool().unwrap_or(false)),
                yes(present["ashmem"].as_bool().unwrap_or(false)),
                yes(present["proc_config_gz"].as_bool().unwrap_or(false)),
                data["backlight_max"].as_str().unwrap_or("?"),
            )
        );
    }

    #[test]
    fn parse_input_devices_reads_names_handlers_and_event() {
        let text = r#"I: Bus=0019 Vendor=0000 Product=0000 Version=0000
N: Name="mtk-kpd"
P: Phys=
H: Handlers=event0 perfmgr vts_log_handle
B: PROP=0

I: Bus=0000 Vendor=0000 Product=0000 Version=0000
N: Name="vivo_ts"
H: Handlers=idleexit event4 perfmgr
B: EV=b

I: Bus=0000 Vendor=0000 Product=0000 Version=0000
N: Name="no-event-dev"
H: Handlers=input0 perfmgr
"#;
        let devices = parse_input_devices(text);
        assert_eq!(
            devices,
            vec![
                InputDevice {
                    name: "mtk-kpd".to_string(),
                    handlers: vec![
                        "event0".to_string(),
                        "perfmgr".to_string(),
                        "vts_log_handle".to_string(),
                    ],
                    event: Some("event0".to_string()),
                },
                InputDevice {
                    name: "vivo_ts".to_string(),
                    handlers: vec![
                        "idleexit".to_string(),
                        "event4".to_string(),
                        "perfmgr".to_string(),
                    ],
                    event: Some("event4".to_string()),
                },
                InputDevice {
                    name: "no-event-dev".to_string(),
                    handlers: vec!["input0".to_string(), "perfmgr".to_string()],
                    event: None,
                },
            ]
        );
    }

    #[test]
    fn parse_input_devices_takes_name_verbatim_between_quotes() {
        let text = "N: Name=\"raw\\\"name\"\nH: Handlers=event2\n\nN: Name=\"plain name\"\nH: Handlers=event3\n";
        let devices = parse_input_devices(text);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "raw\\\"name");
        assert_eq!(devices[1].name, "plain name");
    }

    #[test]
    fn parse_input_devices_skips_records_without_name() {
        let text = "H: Handlers=event9\n\nN: Name=quoted-name\nH: Handlers=event10\n\nN: Name=\nH: Handlers=event11\n";
        let devices = parse_input_devices(text);
        assert_eq!(
            devices,
            vec![InputDevice {
                name: "quoted-name".to_string(),
                handlers: vec!["event10".to_string()],
                event: Some("event10".to_string()),
            }]
        );
    }

    #[test]
    fn probe_does_not_change_state() {
        let mut d = Daemon::new();
        d.handle(Request { id: Some(1), cmd: "start".to_string() });
        assert_eq!(d.state(), State::Running);

        let out = d.handle(Request { id: Some(2), cmd: "probe".to_string() });
        assert!(out.reply.ok);
        assert_eq!(out.reply.state, "running");
        assert_eq!(d.state(), State::Running);
    }

    #[test]
    fn probe_command_is_case_and_space_insensitive() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: Some(3), cmd: "  PrObE  ".to_string() });
        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "probe");
        assert_eq!(out.events.len(), 7);
    }
}
