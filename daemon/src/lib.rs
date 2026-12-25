// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol and state machine for `viosd`.
//!
//! Milestone A1 was a stub on purpose: it existed to prove the app <-> daemon channel and
//! the lifecycle contract before anything privileged was involved. Milestone A3 adds a
//! read-only `probe` command on top of that stub; milestone A4 extends that probe with
//! `/proc/bus/input/devices` parsing, binder/ashmem/config presence and the backlight max
//! value. Milestone A5 trims the trailing NUL that procfs puts on the SELinux context and
//! adds a read-only bridge-readiness layer from the M3 survey: `input_caps` (multitouch
//! axis ranges queried with `EVIOCGABS`/`EVIOCGPROP` on an `O_RDONLY|O_NONBLOCK` fd —
//! no events are read, nothing is grabbed), current backlight, battery capacity/status,
//! thermal zone count and VINTF manifest count. None of it loads a kernel, writes a
//! file or spawns a process; `probe` only `stat`s fixed paths, reads small text files,
//! lists fixed directories and issues read-only capability ioctls. A7 (protocol 6) adds
//! `touch.on` / `touch.off` / `touch`: a reader thread opens the primary multitouch node
//! `O_RDONLY|O_NONBLOCK` (never grabbed, so Android keeps full input) and streams
//! multitouch frames as unsolicited `{"event":"touch",...}` lines. The tracker is pure
//! and unit-tested; the `poll` loop lives behind a unix cfg. A8 (protocol 7) adds
//! `ios.status` / `ios.start` / `ios.stop`: the app-driven OneiOS session commands,
//! which the stdio loop runs as the staged root script `oneios_root.sh` (mirroring the
//! host tool's switch/status/return contract; see [`ios`]). See
//! `docs/probe-protocol.md`.
//!
//! The channel is newline-delimited JSON over the daemon's own stdin/stdout. That keeps
//! the daemon a child of the app (a closed stdin is a parent that went away, so the
//! daemon cannot outlive it) and it survives the later switch to `su -c`, where a socket
//! would have to cross SELinux domains that are not proven to allow it.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub mod ios;

/// Protocol revision. Bumped whenever a request or reply changes meaning.
pub const PROTOCOL: u32 = 7;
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
    /// Optional argument (A7: an `eventX` node name for `touch.on`).
    #[serde(default)]
    pub arg: Option<String>,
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
    /// A side effect the stdio loop must perform: the A7 touch-stream reader thread, or
    /// the A8 OneiOS session script call. `handle` itself stays side-effect-free and
    /// host-testable.
    pub action: Action,
}

/// Work the stdio loop performs for us after `handle` parsed the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Nothing to do.
    None,
    /// Open `node` and read events in a background thread.
    TouchStart { node: String },
    /// Signal the running reader to stop and wait for it.
    TouchStop,
    /// A8: read the OneiOS session state via `oneios_root.sh status` (read-only).
    IosStatus,
    /// A8: start a hosted iOS session via `oneios_root.sh switch <code> 1` (detached).
    /// `code: None` asks the phone for the installed OneOS app's versionCode.
    IosStart { code: Option<u64> },
    /// A8: end the session via `oneios_root.sh return` (detached).
    IosStop,
}

/// Shared control block for one running touch stream. The reader thread keeps a clone
/// of the `Arc`, so stopping it (`touch.off`) can move the last control-block reference
/// out of `Daemon` without dangling the thread.
#[derive(Debug)]
pub struct StreamCtl {
    pub node: String,
    pub stop: Arc<AtomicBool>,
    pub events: Arc<AtomicU64>,
    pub frames: Arc<AtomicU64>,
}

/// The output sink every line (replies, log events, streamed frames) is written through,
/// so the reader thread and the stdio loop never touch one file descriptor at a time.
pub type LineSink = Arc<Mutex<Box<dyn Write + Send>>>;

/// Serialize one JSON object as one flushed line on the shared sink.
pub fn write_line(sink: &LineSink, value: &impl Serialize) {
    let mut lock = sink.lock().expect("line sink poisoned");
    if serde_json::to_writer(&mut *lock, value).is_ok() {
        let _ = lock.write_all(b"\n");
        let _ = lock.flush();
    }
}

/// Daemon state. Deliberately tiny; A1 has nothing to run.
#[derive(Debug)]
pub struct Daemon {
    state: Option<State>,
    /// A7: the currently running touch stream, if any.
    stream: Option<Arc<StreamCtl>>,
}

impl Default for Daemon {
    fn default() -> Self {
        Self::new()
    }
}

impl Daemon {
    pub fn new() -> Self {
        Self { state: Some(State::Idle), stream: None }
    }

    pub fn state(&self) -> State {
        self.state.unwrap_or(State::Idle)
    }

    /// A7: the running stream's control block, for the loop that owns the reader
    /// thread's lifetime. `touch.on` stores it; `touch.off` moves it out, so after
    /// handling a `Stop` action this returns `None`.
    pub fn stream(&self) -> Option<&Arc<StreamCtl>> {
        self.stream.as_ref()
    }

    /// A7: forget the running stream without touching its reader thread (used when a
    /// spawn failed and nothing is actually reading).
    pub fn forget_stream(&mut self) {
        self.stream = None;
    }

    /// Handle one request. No writes and no spawns anywhere in here; `probe` only stats and
    /// lists fixed paths, so the whole protocol stays unit-testable on the host. A7 adds
    /// `touch` / `touch.on` / `touch.off` — the stream itself is started/stopped by the
    /// stdio loop through [`Outcome::action`], keeping this method free of threads. A8
    /// adds `ios.status` / `ios.start` / `ios.stop` — the stdio loop runs the staged root
    /// script through the same [`Outcome::action`] (`ios::execute`) and fills the reply.
    pub fn handle(&mut self, req: Request) -> Outcome {
        let cmd = req.cmd.trim().to_ascii_lowercase();
        let id = req.id;
        let arg = req.arg.as_deref().map(str::trim).filter(|s| !s.is_empty());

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
                action: Action::None,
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
                action: Action::None,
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
                        message: "probe complete (read-only; no writes, no event reads)".to_string(),
                        data: Some(report.json()),
                    },
                    exit: false,
                    action: Action::None,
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
                        action: Action::None,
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
                    action: Action::None,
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
                    action: Action::None,
                }
            }
            // A7: live read-only multitouch stream. The node is opened O_RDONLY, never
            // grabbed, so Android input is untouched; the loop in the caller spawns the
            // reader thread via `action`.
            "touch" => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: "touch stream status (read-only; no grab, no writes)".to_string(),
                    data: Some(self.touch_status()),
                },
                exit: false,
                action: Action::None,
            },
            "touch.on" => {
                if self.stream.is_some() {
                    return Outcome {
                        events: Vec::new(),
                        reply: Reply {
                            id,
                            cmd,
                            ok: false,
                            state: self.state().as_str(),
                            message: "already streaming; send touch.off first".to_string(),
                            data: None,
                        },
                        exit: false,
                        action: Action::None,
                    };
                }
                let raw = arg.map(str::to_string).or_else(primary_touch_node);
                // `eventX` with digits only; anything else is refused so we never open a
                // surprise path.
                let node = raw.and_then(|n| {
                    let ok = n
                        .strip_prefix("event")
                        .map(|suffix| {
                            !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit())
                        })
                        .unwrap_or(false);
                    if ok {
                        Some(n)
                    } else {
                        None
                    }
                });
                let Some(node) = node else {
                    return Outcome {
                        events: vec![Event::warn(
                            "touch: no usable node; pass arg=eventX (e.g. event4)",
                        )],
                        reply: Reply {
                            id,
                            cmd,
                            ok: false,
                            state: self.state().as_str(),
                            message: "no touch node; pass arg=eventX".to_string(),
                            data: None,
                        },
                        exit: false,
                        action: Action::None,
                    };
                };
                let ctl = Arc::new(StreamCtl {
                    node: node.clone(),
                    stop: Arc::new(AtomicBool::new(false)),
                    events: Arc::new(AtomicU64::new(0)),
                    frames: Arc::new(AtomicU64::new(0)),
                });
                self.stream = Some(ctl);
                Outcome {
                    events: vec![Event::info(format!(
                        "touch: streaming {node} (read-only O_RDONLY, no grab, no writes)"
                    ))],
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: self.state().as_str(),
                        message: format!("touch stream started on {node}"),
                        data: Some(serde_json::json!({ "streaming": true, "node": node })),
                    },
                    exit: false,
                    action: Action::TouchStart { node },
                }
            }
            "touch.off" => match self.stream.take() {
                None => Outcome {
                    events: Vec::new(),
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: self.state().as_str(),
                        message: "not streaming".to_string(),
                        data: Some(serde_json::json!({ "streaming": false })),
                    },
                    exit: false,
                    action: Action::None,
                },
                Some(ctl) => {
                    ctl.stop.store(true, Ordering::Relaxed);
                    let frames = ctl.frames.load(Ordering::Relaxed);
                    let events = ctl.events.load(Ordering::Relaxed);
                    let node = ctl.node.clone();
                    Outcome {
                        events: vec![Event::info(format!(
                            "touch: stopping {node} ({frames} frames, {events} events)"
                        ))],
                        reply: Reply {
                            id,
                            cmd,
                            ok: true,
                            state: self.state().as_str(),
                            message: "touch stream stopped".to_string(),
                            data: Some(serde_json::json!({
                                "streaming": false,
                                "node": ctl.node,
                                "frames": frames,
                                "events": events,
                            })),
                        },
                        exit: false,
                        action: Action::TouchStop,
                    }
                }
            },
            // A8: app-driven OneiOS session (protocol 7). `handle` only parses the request;
            // the stdio loop executes the staged root script (`ios::execute`) and fills in
            // the final reply.
            "ios.status" => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: "ios status (read-only)".to_string(),
                    data: None,
                },
                exit: false,
                action: Action::IosStatus,
            },
            "ios.start" => match arg {
                Some(raw) => match raw.parse::<u64>() {
                    Ok(code) => Outcome {
                        events: Vec::new(),
                        reply: Reply {
                            id,
                            cmd,
                            ok: true,
                            state: self.state().as_str(),
                            message: format!("ios start requested (versionCode {code})"),
                            data: None,
                        },
                        exit: false,
                        action: Action::IosStart { code: Some(code) },
                    },
                    Err(_) => Outcome {
                        events: vec![Event::warn(
                            "ios.start: arg must be the OneOS app's decimal versionCode",
                        )],
                        reply: Reply {
                            id,
                            cmd,
                            ok: false,
                            state: self.state().as_str(),
                            message: format!("ios.start arg must be a decimal versionCode, got {raw:?}"),
                            data: None,
                        },
                        exit: false,
                        action: Action::None,
                    },
                },
                None => Outcome {
                    events: Vec::new(),
                    reply: Reply {
                        id,
                        cmd,
                        ok: true,
                        state: self.state().as_str(),
                        message: "ios start requested (installed app's versionCode)".to_string(),
                        data: None,
                    },
                    exit: false,
                    action: Action::IosStart { code: None },
                },
            },
            "ios.stop" => Outcome {
                events: Vec::new(),
                reply: Reply {
                    id,
                    cmd,
                    ok: true,
                    state: self.state().as_str(),
                    message: "ios stop requested".to_string(),
                    data: None,
                },
                exit: false,
                action: Action::IosStop,
            },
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
                action: Action::None,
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
                action: Action::None,
            },
        }
    }

    /// A7: what the `touch` command reports: whether a stream is up and, if so, its
    /// counters.
    fn touch_status(&self) -> serde_json::Value {
        match &self.stream {
            None => serde_json::json!({ "streaming": false }),
            Some(ctl) => serde_json::json!({
                "streaming": true,
                "node": ctl.node,
                "frames": ctl.frames.load(Ordering::Relaxed),
                "events": ctl.events.load(Ordering::Relaxed),
            }),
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

/// Trim whitespace and NUL bytes from small procfs/sysfs text. Android's
/// `/proc/self/attr/current` carries a trailing NUL that `str::trim()` does not remove.
fn clean_proc_text(raw: &str) -> Option<String> {
    let text = raw.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!text.is_empty()).then(|| text.to_string())
}

/// Current SELinux domain, read from procfs. `None` when unavailable or denied.
pub fn current_selinux_context() -> Option<String> {
    clean_proc_text(&std::fs::read_to_string("/proc/self/attr/current").ok()?)
}

/// Safe read of a small text file from proc/sys or a fixed sysfs attribute. Returns trimmed
/// content (no surrounding whitespace or NUL) or `None`.
fn read_trimmed_text(path: &str) -> Option<String> {
    clean_proc_text(&std::fs::read_to_string(path).ok()?)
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

/// Read-only capability facts for one multitouch input device, gathered with `EVIOCGABS`
/// / `EVIOCGPROP` queries on a node opened `O_RDONLY | O_NONBLOCK`. No events are read,
/// the node is never grabbed and nothing is written.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InputCaps {
    event: String,
    name: String,
    direct: bool,
    /// Number of multitouch slots (`ABS_MT_SLOT` maximum + 1), when reported.
    slots: Option<u32>,
    x_min: i32,
    x_max: i32,
    y_min: i32,
    y_max: i32,
    touch_major_max: Option<i32>,
    touch_minor_max: Option<i32>,
}

impl InputCaps {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "event": self.event,
            "name": self.name,
            "direct": self.direct,
            "slots": self.slots,
            "x_min": self.x_min,
            "x_max": self.x_max,
            "y_min": self.y_min,
            "y_max": self.y_max,
            "touch_major_max": self.touch_major_max,
            "touch_minor_max": self.touch_minor_max,
        })
    }
}

/// Human-readable `event:name x=.. y=.. slots=.. direct=..` joined with `;`.
fn input_caps_summary(caps: &[InputCaps]) -> String {
    let opt = |v: Option<i32>| v.map(|n| n.to_string()).unwrap_or_else(|| "?".to_string());
    caps.iter()
        .map(|c| {
            format!(
                "{}:{} x={}..{} y={}..{} slots={} direct={} major_max={} minor_max={}",
                c.event,
                c.name,
                c.x_min,
                c.x_max,
                c.y_min,
                c.y_max,
                c.slots.map(|n| n.to_string()).unwrap_or_else(|| "?".to_string()),
                if c.direct { "yes" } else { "no" },
                opt(c.touch_major_max),
                opt(c.touch_minor_max)
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

// Rust reports `target_os = "android"` (not `"linux"`) for the phone triple, so the real
// implementation must be enabled for both. The host tests still build on Windows where
// this falls back to an empty list.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn read_input_caps(devices: &[InputDevice]) -> Vec<InputCaps> {
    evdev::read_caps(devices)
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn read_input_caps(_devices: &[InputDevice]) -> Vec<InputCaps> {
    Vec::new()
}

/// A7: pick the primary multitouch node. Ranked exactly like the launcher's "primary
/// touch" line: most multitouch slots first (fingerprint/proximity sensors top out at 1),
/// then surface area, then the node name. `None` when no node exposes both MT X and Y.
fn primary_touch_node() -> Option<String> {
    let caps = read_input_caps(&read_input_devices());
    let mut best: Option<&InputCaps> = None;
    for c in &caps {
        let key = match best {
            None => true,
            Some(b) => {
                let a_slots = c.slots.unwrap_or(0);
                let b_slots = b.slots.unwrap_or(0);
                let a_area = c.x_max.max(0) as u64 * c.y_max.max(0) as u64;
                let b_area = b.x_max.max(0) as u64 * b.y_max.max(0) as u64;
                if a_slots != b_slots {
                    a_slots > b_slots
                } else if a_area != b_area {
                    a_area > b_area
                } else {
                    c.event < b.event
                }
            }
        };
        if key {
            best = Some(c);
        }
    }
    best.map(|c| c.event.clone())
}

/// Read-only evdev capability queries (Linux/Android only). The constants here are the
/// stable Linux `input.h`/`ioctl` numbers (identical on aarch64 and x86_64).
#[cfg(any(target_os = "linux", target_os = "android"))]
mod evdev {
    use super::{InputCaps, InputDevice};
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;
    use std::os::raw::c_ulong;
    use std::os::unix::fs::OpenOptionsExt;

    const O_CLOEXEC: i32 = 0o2000000;
    const O_NONBLOCK: i32 = 0o4000;
    const INPUT_PROP_DIRECT: u64 = 0x01;
    const ABS_MT_SLOT: u32 = 0x2f;
    const ABS_MT_TOUCH_MAJOR: u32 = 0x30;
    const ABS_MT_TOUCH_MINOR: u32 = 0x31;
    const ABS_MT_POSITION_X: u32 = 0x35;
    const ABS_MT_POSITION_Y: u32 = 0x36;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct AbsInfo {
        value: i32,
        minimum: i32,
        maximum: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }

    extern "C" {
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }

    /// `_IOR('E', nr, size)` from `<asm-generic/ioctl.h>`.
    fn ioc_read(nr: u32, size: usize) -> c_ulong {
        ((2u64 << 30) | ((size as u64) << 16) | ((b'E' as u64) << 8) | nr as u64) as c_ulong
    }

    fn ev_iocgabs(abs: u32) -> c_ulong {
        ioc_read(0x40 + abs, std::mem::size_of::<AbsInfo>())
    }

    fn ev_iocgprop() -> c_ulong {
        ioc_read(0x09, std::mem::size_of::<u64>())
    }

    fn iocgabs(fd: c_int, abs: u32) -> Option<AbsInfo> {
        let mut info = AbsInfo::default();
        let rc = unsafe { ioctl(fd, ev_iocgabs(abs), &mut info as *mut AbsInfo) };
        (rc == 0).then_some(info)
    }

    fn iocgprop(fd: c_int) -> Option<u64> {
        let mut bits: u64 = 0;
        let rc = unsafe { ioctl(fd, ev_iocgprop(), &mut bits as *mut u64) };
        (rc == 0).then_some(bits)
    }

    pub(super) fn read_caps(devices: &[InputDevice]) -> Vec<InputCaps> {
        let mut caps = Vec::new();
        for dev in devices {
            let Some(event) = dev.event.as_deref() else { continue };
            let path = format!("/dev/input/{event}");
            let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(O_CLOEXEC | O_NONBLOCK)
                .open(&path)
            else {
                // Unprivileged runs (or a vanished node) just have no capability facts.
                continue;
            };
            let fd = file.as_raw_fd();
            // Only devices exposing the multitouch X/Y axes are reported.
            let Some(x) = iocgabs(fd, ABS_MT_POSITION_X) else { continue };
            let Some(y) = iocgabs(fd, ABS_MT_POSITION_Y) else { continue };
            let slots = iocgabs(fd, ABS_MT_SLOT).map(|s| (s.maximum + 1).max(0) as u32);
            let touch_major_max = iocgabs(fd, ABS_MT_TOUCH_MAJOR).map(|a| a.maximum);
            let touch_minor_max = iocgabs(fd, ABS_MT_TOUCH_MINOR).map(|a| a.maximum);
            let direct = iocgprop(fd)
                .map(|bits| bits & (1u64 << INPUT_PROP_DIRECT) != 0)
                .unwrap_or(false);
            caps.push(InputCaps {
                event: event.to_string(),
                name: dev.name.clone(),
                direct,
                slots,
                x_min: x.minimum,
                x_max: x.maximum,
                y_min: y.minimum,
                y_max: y.maximum,
                touch_major_max,
                touch_minor_max,
            });
        }
        caps
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn evdev_ioctl_numbers_and_struct_layout_are_stable() {
            // Linux input.h / asm-generic/ioctl.h values, identical on x86_64 and aarch64.
            // struct input_event is __kernel_old_timeval + u16 + u16 + i32 = 24 bytes on
            // 64-bit; it is what `read()` returns from any evdev node.
            assert_eq!(crate::INPUT_EVENT_SIZE, 24);
            assert_eq!(ev_iocgabs(ABS_MT_POSITION_X), 0x8018_4575);
            assert_eq!(ev_iocgabs(ABS_MT_POSITION_Y), 0x8018_4576);
            assert_eq!(ev_iocgabs(ABS_MT_SLOT), 0x8018_456f);
            assert_eq!(ev_iocgabs(ABS_MT_TOUCH_MAJOR), 0x8018_4570);
            assert_eq!(ev_iocgabs(ABS_MT_TOUCH_MINOR), 0x8018_4571);
            assert_eq!(ev_iocgprop(), 0x8008_4509);
        }
    }
}

/// A7 (protocol 6): one `struct input_event` as the kernel returns it from `read()` on a
/// 64-bit target: `struct timeval` = `i64 tv_sec` + `i64 tv_usec` (16 bytes) +
/// `u16 type` + `u16 code` + `i32 value` = 24 bytes, little-endian on aarch64 and x86_64.
pub const INPUT_EVENT_SIZE: usize = 24;

/// A7: one raw evdev record (offsets in [`INPUT_EVENT_SIZE`] bytes, little-endian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEventRaw {
    pub ts_sec: i64,
    pub ts_usec: i64,
    /// EV_* event class.
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

impl InputEventRaw {
    /// Timestamp in microseconds (what the app renders).
    pub fn ts_us(&self) -> i64 {
        self.ts_sec * 1_000_000 + self.ts_usec
    }
}

/// Parse complete 24-byte records out of a chunk read from an evdev node. Returns the
/// events and how many bytes they consumed; a trailing partial record is left
/// unconsumed (evdev only ever yields whole records, so a partial tail means the read
/// was truncated and the caller should keep the remainder).
pub fn parse_input_events(bytes: &[u8]) -> (Vec<InputEventRaw>, usize) {
    let mut out = Vec::with_capacity(bytes.len() / INPUT_EVENT_SIZE);
    for chunk in bytes.chunks_exact(INPUT_EVENT_SIZE) {
        out.push(InputEventRaw {
            ts_sec: i64::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]),
            ts_usec: i64::from_le_bytes([
                chunk[8], chunk[9], chunk[10], chunk[11], chunk[12], chunk[13], chunk[14], chunk[15],
            ]),
            kind: u16::from_le_bytes([chunk[16], chunk[17]]),
            code: u16::from_le_bytes([chunk[18], chunk[19]]),
            value: i32::from_le_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]),
        });
    }
    let consumed = out.len() * INPUT_EVENT_SIZE;
    (out, consumed)
}

// Linux `input-event-codes.h` / `input.h` values (stable).
pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_ABS: u16 = 0x03;
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_MT_SLOT: u16 = 0x2f;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;
pub const BTN_TOUCH: u16 = 0x14a;

/// A7: how many multitouch slots we track. This panel has 10; 16 leaves headroom.
pub const MAX_TOUCH_SLOTS: usize = 16;

/// A7: one coalesced multitouch frame, taken at an `EV_SYN` boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchFrame {
    /// Monotonic counter, starts at 1.
    pub seq: u64,
    pub ts_us: i64,
    /// Down slots as `[x, y]` pairs in slot order.
    pub slots: Vec<(i32, i32)>,
}

impl TouchFrame {
    /// The JSON object the reader thread emits: `{"event":"touch","seq":N,...}`.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "event": "touch",
            "seq": self.seq,
            "ts_us": self.ts_us,
            "down": self.slots.len(),
            "slots": self.slots.iter().map(|(x, y)| [x, y]).collect::<Vec<_>>(),
        })
    }
}

/// A7: pure, stateful Multitouch-Protocol-B (plus legacy slot-0) accumulator. Feed it
/// [`InputEventRaw`]s in order; it returns `Some(frame)` at every `EV_SYN`. No I/O, no
/// cfg — unit-testable on any host.
#[derive(Debug, Default)]
pub struct TouchTracker {
    cur: usize,
    x: [Option<i32>; MAX_TOUCH_SLOTS],
    y: [Option<i32>; MAX_TOUCH_SLOTS],
    down: [bool; MAX_TOUCH_SLOTS],
    btn_touch_down: bool,
    seq: u64,
    ts_us: i64,
}

impl TouchTracker {
    /// Feed one record. `Some(frame)` only at a `SYN_REPORT` boundary, and only when
    /// something is down (idle frames are dropped so a still finger costs no lines).
    pub fn event(&mut self, ev: InputEventRaw) -> Option<TouchFrame> {
        self.ts_us = ev.ts_us();
        match ev.kind {
            EV_ABS => match ev.code {
                ABS_MT_SLOT => self.cur = (ev.value as usize).min(MAX_TOUCH_SLOTS - 1),
                // Legacy single-touch: slot 0.
                ABS_X => {
                    self.down[0] = true;
                    self.x[0] = Some(ev.value);
                }
                ABS_Y => {
                    self.down[0] = true;
                    self.y[0] = Some(ev.value);
                }
                ABS_MT_TRACKING_ID => {
                    if ev.value < 0 {
                        self.down[self.cur] = false;
                        self.x[self.cur] = None;
                        self.y[self.cur] = None;
                    } else {
                        self.down[self.cur] = true;
                    }
                }
                ABS_MT_POSITION_X => self.x[self.cur] = Some(ev.value),
                ABS_MT_POSITION_Y => self.y[self.cur] = Some(ev.value),
                _ => {}
            },
            EV_KEY => {
                if ev.code == BTN_TOUCH {
                    self.btn_touch_down = ev.value != 0;
                    if !self.btn_touch_down {
                        self.down[0] = false;
                        self.x[0] = None;
                        self.y[0] = None;
                    }
                }
            }
            EV_SYN => {
                // A legacy press keeps slot 0 down until the button lifts.
                if self.btn_touch_down {
                    self.down[0] = true;
                }
                return self.take_frame();
            }
            _ => {}
        }
        None
    }

    fn take_frame(&mut self) -> Option<TouchFrame> {
        self.seq += 1;
        let mut slots: Vec<(i32, i32)> = (0..MAX_TOUCH_SLOTS)
            .filter(|i| self.down[*i])
            .filter_map(|i| match (self.x[i], self.y[i]) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            })
            .collect();
        slots.sort_by_key(|(_, y)| *y);
        if slots.is_empty() {
            None
        } else {
            Some(TouchFrame { seq: self.seq, ts_us: self.ts_us, slots })
        }
    }
}

/// A7 (unix only): the reader loop behind `touch.on`. Everything else is pure; here we
/// open the node `O_RDONLY|O_NONBLOCK` (never grabbed — Android input is untouched) and
/// push frames through the shared [`LineSink`].
#[cfg(any(target_os = "linux", target_os = "android"))]
pub mod stream {
    use std::ffi::c_int;
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::raw::c_short;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::Arc;
    use std::thread::JoinHandle;

    use crate::{
        write_line, parse_input_events, LineSink, StreamCtl, TouchTracker,
    };

    const O_CLOEXEC: i32 = 0o2000000;
    const O_NONBLOCK: i32 = 0o4000;
    const POLLIN: c_short = 0x0001;
    const POLLERR: c_short = 0x0002;
    const POLLHUP: c_short = 0x0010;
    const POLLNVAL: c_short = 0x0040;

    #[repr(C)]
    #[derive(Default)]
    struct PollFd {
        fd: c_int,
        events: c_short,
        revents: c_short,
    }

    extern "C" {
        fn poll(fds: *mut PollFd, nfds: u64, timeout: c_int) -> c_int;
    }

    /// Open `node` and start reading events in a named background thread. The error
    /// string is a log line, not a panic: the stream just cannot start.
    pub fn spawn(ctl: &Arc<StreamCtl>, sink: LineSink) -> Result<JoinHandle<()>, String> {
        let path = format!("/dev/input/{}", ctl.node);
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_CLOEXEC | O_NONBLOCK)
            .open(&path)
            .map_err(|e| format!("touch: cannot open {path} read-only: {e}"))?;
        let ctl = ctl.clone();
        let handle = std::thread::Builder::new()
            .name(format!("viosd-touch-{}", ctl.node))
            .spawn(move || run(&ctl, file, sink, path));
        handle.map_err(|e| format!("touch: cannot spawn reader thread: {e}"))
    }

    fn run(ctl: &Arc<StreamCtl>, mut file: std::fs::File, sink: LineSink, path: String) {
        use std::sync::atomic::Ordering;
        let fd = file.as_raw_fd();
        let mut pfd = PollFd { fd, events: POLLIN, revents: 0 };
        let mut buf = [0u8; 4096];
        let mut tracker = TouchTracker::default();
        loop {
            if ctl.stop.load(Ordering::Relaxed) {
                break;
            }
            let rc = unsafe { poll(&mut pfd, 1, 200) };
            if rc < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                warn(&sink, format!("touch: poll error on {path}: {err}"));
                break;
            }
            let revents = pfd.revents;
            pfd.revents = 0;
            if revents & (POLLERR | POLLHUP | POLLNVAL) != 0 {
                warn(&sink, format!("touch: node {path} vanished or errored, stream ended"));
                break;
            }
            if revents & POLLIN == 0 {
                continue;
            }
            let n = match file.read(&mut buf) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    warn(&sink, format!("touch: read error on {path}: {e}"));
                    break;
                }
            };
            let (events, _) = parse_input_events(&buf[..n]);
            for ev in events {
                ctl.events.fetch_add(1, Ordering::Relaxed);
                if let Some(frame) = tracker.event(ev) {
                    ctl.frames.fetch_add(1, Ordering::Relaxed);
                    write_line(&sink, &frame.json());
                }
            }
        }
        write_line(
            &sink,
            &serde_json::json!({
                "event": "log",
                "level": "info",
                "line": format!(
                    "touch: stream on {path} ended ({} frames, {} events)",
                    ctl.frames.load(Ordering::Relaxed),
                    ctl.events.load(Ordering::Relaxed)
                ),
            }),
        );
    }

    fn warn(sink: &LineSink, line: String) {
        write_line(
            sink,
            &serde_json::json!({ "event": "log", "level": "warn", "line": line }),
        );
    }
}

/// VINTF manifest count read-only: the main `/vendor/etc/vintf/manifest.xml` plus the
/// `*.xml` fragments in `/vendor/etc/vintf/manifest` (matches `bridgectl treble`'s 36 on
/// the V2440). `None` if neither exists.
fn vintf_manifest_count() -> Option<usize> {
    let main = std::fs::metadata("/vendor/etc/vintf/manifest.xml")
        .map(|m| m.is_file())
        .unwrap_or(false) as usize;
    let fragments = dir_entries("/vendor/etc/vintf/manifest")
        .map(|entries| entries.iter().filter(|name| name.ends_with(".xml")).count())
        .unwrap_or(0);
    let total = main + fragments;
    (total > 0).then_some(total)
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
    input_caps: Vec<InputCaps>,
    backlight_max: Option<String>,
    backlight_brightness: Option<String>,
    battery_capacity: Option<String>,
    battery_status: Option<String>,
    thermal_zones: Option<usize>,
    vintf_manifests: Option<usize>,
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
        let backlight_brightness =
            read_trimmed_text("/sys/class/leds/lcd-backlight/brightness");
        let battery_capacity = read_trimmed_text("/sys/class/power_supply/battery/capacity");
        let battery_status = read_trimmed_text("/sys/class/power_supply/battery/status");
        let thermal_zones = dir_entries("/sys/class/thermal")
            .map(|entries| entries.iter().filter(|e| e.starts_with("thermal_zone")).count());
        let vintf_manifests = vintf_manifest_count();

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

        let input_caps = read_input_caps(&input_devices);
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
            input_caps,
            backlight_max,
            backlight_brightness,
            battery_capacity,
            battery_status,
            thermal_zones,
            vintf_manifests,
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

        let opt_usize = |v: Option<usize>| v.map(|n| n.to_string()).unwrap_or_else(|| "?".to_string());

        vec![
            Event::info(
                "probe: read-only inventory (no writes; evdev opened read-only for capability ioctls, no events read)",
            ),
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
            Event::info(format!(
                "probe: input_caps=[{}]",
                input_caps_summary(&self.input_caps)
            )),
            Event::info(format!(
                "probe: backlight={}/{} battery={}% {} thermal_zones={} vintf_manifests={}",
                self.backlight_brightness.as_deref().unwrap_or("?"),
                self.backlight_max.as_deref().unwrap_or("?"),
                self.battery_capacity.as_deref().unwrap_or("?"),
                self.battery_status.as_deref().unwrap_or("?"),
                opt_usize(self.thermal_zones),
                opt_usize(self.vintf_manifests),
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
            "input_caps": self.input_caps.iter().map(InputCaps::json).collect::<Vec<_>>(),
            "backlight_max": self.backlight_max,
            "backlight_brightness": self.backlight_brightness,
            "battery_capacity": self.battery_capacity,
            "battery_status": self.battery_status,
            "thermal_zones": self.thermal_zones,
            "vintf_manifests": self.vintf_manifests,
            "ios_data_dir": self.ios_data_dir,
            "ios_data_image": self.ios_data_image,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(cmd: &str) -> Request {
        Request { id: Some(7), cmd: cmd.to_string(), arg: None }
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
        let out = d.handle(Request { id: None, cmd: "  STATUS ".to_string(), arg: None });
        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "status");
    }

    #[test]
    fn id_is_optional() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: None, cmd: "status".to_string(), arg: None });
        assert_eq!(out.reply.id, None);
    }

    #[test]
    fn probe_reports_read_only_inventory() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: Some(9), cmd: "probe".to_string(), arg: None });

        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "probe");
        assert_eq!(out.reply.message, "probe complete (read-only; no writes, no event reads)");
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
            "input_caps",
            "backlight_max",
            "backlight_brightness",
            "battery_capacity",
            "battery_status",
            "thermal_zones",
            "vintf_manifests",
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
        let input_caps =
            data["input_caps"].as_array().expect("input_caps must be an array");
        for caps in input_caps {
            let obj = caps.as_object().expect("input caps must be an object");
            let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                vec![
                    "direct",
                    "event",
                    "name",
                    "slots",
                    "touch_major_max",
                    "touch_minor_max",
                    "x_max",
                    "x_min",
                    "y_max",
                    "y_min",
                ]
            );
            assert!(caps["event"].is_string());
            assert!(caps["name"].is_string());
            assert!(caps["direct"].is_boolean());
            assert!(caps["slots"].is_number() || caps["slots"].is_null());
            assert!(caps["x_min"].is_i64() && caps["x_max"].is_i64());
            assert!(caps["y_min"].is_i64() && caps["y_max"].is_i64());
            assert!(caps["touch_major_max"].is_number() || caps["touch_major_max"].is_null());
            assert!(caps["touch_minor_max"].is_number() || caps["touch_minor_max"].is_null());
        }
        assert!(data["backlight_max"].is_string() || data["backlight_max"].is_null());
        assert!(data["backlight_brightness"].is_string() || data["backlight_brightness"].is_null());
        assert!(data["battery_capacity"].is_string() || data["battery_capacity"].is_null());
        assert!(data["battery_status"].is_string() || data["battery_status"].is_null());
        assert!(data["thermal_zones"].is_number() || data["thermal_zones"].is_null());
        assert!(data["vintf_manifests"].is_number() || data["vintf_manifests"].is_null());
        assert!(data["ios_data_dir"].is_boolean());
        assert!(data["ios_data_image"].is_boolean());

        // Exactly nine info events, in the required order and format.
        assert_eq!(out.events.len(), 9);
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
        assert_eq!(
            line(0),
            "probe: read-only inventory (no writes; evdev opened read-only for capability ioctls, no events read)"
        );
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
        let caps_pairs = input_caps
            .iter()
            .map(|c| {
                let opt_int = |key: &str| {
                    c[key].as_i64().map(|v| v.to_string()).unwrap_or_else(|| "?".to_string())
                };
                let opt_uint = |key: &str| {
                    c[key].as_u64().map(|v| v.to_string()).unwrap_or_else(|| "?".to_string())
                };
                format!(
                    "{}:{} x={}..{} y={}..{} slots={} direct={} major_max={} minor_max={}",
                    c["event"].as_str().unwrap_or(""),
                    c["name"].as_str().unwrap_or(""),
                    opt_int("x_min"),
                    opt_int("x_max"),
                    opt_int("y_min"),
                    opt_int("y_max"),
                    opt_uint("slots"),
                    if c["direct"].as_bool().unwrap_or(false) { "yes" } else { "no" },
                    opt_int("touch_major_max"),
                    opt_int("touch_minor_max"),
                )
            })
            .collect::<Vec<_>>()
            .join(";");
        assert_eq!(line(7), format!("probe: input_caps=[{caps_pairs}]"));
        let opt_num = |key: &str| {
            data[key].as_u64().map(|v| v.to_string()).unwrap_or_else(|| "?".to_string())
        };
        assert_eq!(
            line(8),
            format!(
                "probe: backlight={}/{} battery={}% {} thermal_zones={} vintf_manifests={}",
                data["backlight_brightness"].as_str().unwrap_or("?"),
                data["backlight_max"].as_str().unwrap_or("?"),
                data["battery_capacity"].as_str().unwrap_or("?"),
                data["battery_status"].as_str().unwrap_or("?"),
                opt_num("thermal_zones"),
                opt_num("vintf_manifests"),
            )
        );
    }

    #[test]
    fn clean_proc_text_trims_whitespace_and_nul() {
        assert_eq!(clean_proc_text("  u:r:ksu:s0\0").as_deref(), Some("u:r:ksu:s0"));
        assert_eq!(clean_proc_text("\0\0\n").as_deref(), None);
        assert_eq!(clean_proc_text("63\n").as_deref(), Some("63"));
        let report = ProbeReport::collect();
        if let Some(context) = report.selinux_context.as_deref() {
            assert!(!context.contains('\0'), "selinux_context must not contain NUL");
        }
        let json = serde_json::to_string(&report.json()).unwrap_or_default();
        assert!(!json.contains("\\u0000"), "probe JSON must not serialize a NUL");
    }

    #[test]
    fn input_caps_summary_and_json_shape() {
        let caps = vec![
            InputCaps {
                event: "event4".to_string(),
                name: "vivo_ts".to_string(),
                direct: true,
                slots: Some(10),
                x_min: 0,
                x_max: 10799,
                y_min: 0,
                y_max: 23999,
                touch_major_max: Some(31),
                touch_minor_max: Some(31),
            },
            InputCaps {
                event: "event3".to_string(),
                name: "vivo_ts_fp".to_string(),
                direct: false,
                slots: None,
                x_min: 0,
                x_max: 10799,
                y_min: 0,
                y_max: 23999,
                touch_major_max: None,
                touch_minor_max: Some(31),
            },
        ];
        assert_eq!(
            input_caps_summary(&caps),
            "event4:vivo_ts x=0..10799 y=0..23999 slots=10 direct=yes major_max=31 minor_max=31;event3:vivo_ts_fp x=0..10799 y=0..23999 slots=? direct=no major_max=? minor_max=31"
        );
        let json = caps[0].json();
        assert_eq!(json["event"], "event4");
        assert_eq!(json["name"], "vivo_ts");
        assert_eq!(json["direct"], true);
        assert_eq!(json["slots"], 10);
        assert_eq!(json["x_min"], 0);
        assert_eq!(json["x_max"], 10799);
        assert_eq!(json["y_min"], 0);
        assert_eq!(json["y_max"], 23999);
        assert_eq!(json["touch_major_max"], 31);
        assert_eq!(json["touch_minor_max"], 31);
        assert_eq!(caps[1].json()["slots"], serde_json::Value::Null);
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
        d.handle(Request { id: Some(1), cmd: "start".to_string(), arg: None });
        assert_eq!(d.state(), State::Running);

        let out = d.handle(Request { id: Some(2), cmd: "probe".to_string(), arg: None });
        assert!(out.reply.ok);
        assert_eq!(out.reply.state, "running");
        assert_eq!(d.state(), State::Running);
    }

    #[test]
    fn probe_command_is_case_and_space_insensitive() {
        let mut d = Daemon::new();
        let out = d.handle(Request { id: Some(3), cmd: "  PrObE  ".to_string(), arg: None });
        assert!(out.reply.ok);
        assert_eq!(out.reply.cmd, "probe");
        assert_eq!(out.events.len(), 9);
    }

    #[test]
    fn ios_commands_parse_into_actions_without_running_anything() {
        let mut d = Daemon::new();
        let status = d.handle(req("ios.status"));
        assert!(status.reply.ok);
        assert_eq!(status.action, Action::IosStatus);
        assert!(status.reply.data.is_none());
        assert!(status.events.is_empty());
        assert!(!status.exit);

        // No arg: the phone supplies the installed OneOS app's versionCode.
        let start = d.handle(req("ios.start"));
        assert!(start.reply.ok);
        assert_eq!(start.action, Action::IosStart { code: None });

        // A decimal arg becomes the versionCode (trimmed).
        let with_code = d.handle(Request {
            id: Some(8),
            cmd: "ios.start".to_string(),
            arg: Some(" 115 ".to_string()),
        });
        assert!(with_code.reply.ok);
        assert_eq!(with_code.action, Action::IosStart { code: Some(115) });

        // Anything else is refused in `handle` itself; no script is run.
        let bad = d.handle(Request {
            id: Some(9),
            cmd: "ios.start".to_string(),
            arg: Some("abc".to_string()),
        });
        assert!(!bad.reply.ok);
        assert_eq!(bad.action, Action::None);
        assert!(bad.reply.message.contains("decimal versionCode"));

        let stop = d.handle(req("ios.stop"));
        assert!(stop.reply.ok);
        assert_eq!(stop.action, Action::IosStop);

        // The A1 stub state is not what these drive; it must stay untouched.
        assert_eq!(d.state(), State::Idle);
    }
}
