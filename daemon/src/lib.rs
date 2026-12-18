// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol and state machine for `viosd`.
//!
//! Milestone A1 is a stub on purpose. It exists to prove the app <-> daemon channel and
//! the lifecycle contract before anything privileged is involved. It loads no kernel,
//! opens no device node, writes no file and asks for no root.
//!
//! The channel is newline-delimited JSON over the daemon's own stdin/stdout. That keeps
//! the daemon a child of the app (a closed stdin is a parent that went away, so the
//! daemon cannot outlive it) and it survives the later switch to `su -c`, where a socket
//! would have to cross SELinux domains that are not proven to allow it.

use serde::{Deserialize, Serialize};

/// Protocol revision. Bumped whenever a request or reply changes meaning.
pub const PROTOCOL: u32 = 2;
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

    /// Handle one request. Pure: no I/O, so the whole protocol is unit-testable on the host.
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
}
