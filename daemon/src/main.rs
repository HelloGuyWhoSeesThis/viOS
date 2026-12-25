// SPDX-License-Identifier: GPL-3.0-or-later
//! `viosd` - the ViOS daemon.
//!
//! A1 scope: one newline-delimited JSON request per line on stdin, one JSON line per
//! reply or event on stdout, and an exit when stdin closes. A5 adds read-only probe
//! queries (small text files, directory listings, and evdev capability ioctls on an
//! O_RDONLY fd; no events read, nothing grabbed). A7 adds a read-only multitouch stream:
//! `touch.on` / `touch.off` / `touch` run a background reader thread that polls the
//! node and emits `{"event":"touch",...}` frames on the same stdout; the node is never
//! grabbed, so Android input is untouched. A8 (protocol 7) adds `ios.status` /
//! `ios.start` / `ios.stop`: the app-driven OneiOS session, run as the staged root
//! script `oneios_root.sh` (mirroring the host tool's switch/status/return contract).
//! The touch stream stays read-only. See `docs/probe-protocol.md`.
//!
//! Exit codes: 0 clean (shutdown command or stdin closed), 1 self-test failed,
//! 2 usage error.

use std::io::{self, BufRead};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use viosd::{
    write_line, Action, Daemon, Event, LineSink, Request, ABS_MT_POSITION_X,
    ABS_MT_POSITION_Y, ABS_MT_SLOT, ABS_MT_TRACKING_ID, EV_ABS, EV_SYN, INPUT_EVENT_SIZE,
    InputEventRaw, TouchTracker, NAME, PROTOCOL, VERSION,
};

/// Refuse absurd request lines instead of buffering them.
const MAX_LINE: usize = 64 * 1024;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for arg in &args {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("{NAME} {VERSION} (protocol {PROTOCOL})");
                return;
            }
            "--self-test" => {
                std::process::exit(self_test());
            }
            // Accepted so the app can be explicit about the channel; it is the only one.
            "--stdio" => {}
            other => {
                eprintln!("{NAME}: unknown argument {other:?} (try --help)");
                std::process::exit(2);
            }
        }
    }

    let code = run_stdio();
    std::process::exit(code);
}

fn run_stdio() -> i32 {
    // stderr is merged into stdout by the app; a non-JSON line is shown as-is, so this
    // banner doubles as a startup marker in the log view.
    eprintln!(
        "{NAME} {VERSION} starting (protocol {PROTOCOL}, pid {}, uid {}, stub)",
        std::process::id(),
        match viosd::current_uid() {
            Some(uid) => uid.to_string(),
            None => "?".to_string(),
        }
    );

    let stdin = io::stdin();
    let mut input = stdin.lock();
    // Every output line (replies, log events, streamed touch frames) goes through this
    // one mutex-guarded `LineWriter`, so the main loop and the reader thread never write
    // to the same descriptor at the same time. A `LineWriter` flushes each JSON line as
    // soon as it is written, so the app sees frames in near real time.
    let sink: LineSink =
        Arc::new(Mutex::new(Box::new(io::LineWriter::new(io::stdout()))));
    let mut daemon = Daemon::new();
    let mut line = String::new();
    // A7: the running reader thread. Always declared; on a host no thread is ever
    // spawned (there is no /dev/input), so it stays `None`.
    let mut reader: Option<std::thread::JoinHandle<()>> = None;

    loop {
        match read_line_bounded(&mut input, &mut line) {
            Ok(LineRead::Eof) => {
                eprintln!("{NAME}: stdin closed, exiting");
                stop_touch_stream(&mut daemon, &mut reader, &sink);
                return 0;
            }
            Ok(LineRead::TooLong) => {
                write_line(
                    &sink,
                    &Event::warn("request line too long, ignored"),
                );
                continue;
            }
            Ok(LineRead::Line) => {}
            Err(err) => {
                eprintln!("{NAME}: stdin error: {err}");
                return 1;
            }
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let request: Request = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(err) => {
                write_line(&sink, &Event::warn(format!("bad request: {err}")));
                continue;
            }
        };

        let mut outcome = daemon.handle(request);
        let action = outcome.action.clone();

        // Act on the side effect before emitting the reply, so a failed spawn or a
        // script answer is handled before the app is told what happened.
        match action {
            // A7: open the reader thread for the touch node.
            Action::TouchStart { .. } => {
                #[cfg(any(target_os = "linux", target_os = "android"))]
                if let Some(ctl) = daemon.stream() {
                    match viosd::stream::spawn(ctl, sink.clone()) {
                        Ok(handle) => {
                            reader = Some(handle);
                        }
                        Err(msg) => {
                            write_line(&sink, &Event::warn(msg));
                            daemon.forget_stream();
                        }
                    }
                }
            }
            Action::TouchStop => {
                // `handle` already took the control block and set the stop flag; just
                // wait for the reader to finish so its final line lands before the reply.
                #[cfg(any(target_os = "linux", target_os = "android"))]
                if let Some(handle) = reader.take() {
                    let _ = handle.join();
                }
            }
            // A8: run the OneiOS root script on the phone and fold its answer into the
            // reply. `handle` itself stays pure (host-testable); this is the only place
            // the session commands execute anything.
            Action::IosStatus | Action::IosStart { .. } | Action::IosStop => {
                #[cfg(any(target_os = "linux", target_os = "android"))]
                {
                    let (events, reply) = viosd::ios::execute(action, outcome.reply);
                    outcome.events.extend(events);
                    outcome.reply = reply;
                }
                #[cfg(not(any(target_os = "linux", target_os = "android")))]
                {
                    let _ = action;
                    outcome.reply.ok = false;
                    outcome.reply.message =
                        "ios commands need the phone (this is not a phone build)".to_string();
                }
            }
            Action::None => {}
        }

        for event in &outcome.events {
            write_line(&sink, event);
        }
        write_line(&sink, &outcome.reply);
        if outcome.exit {
            stop_touch_stream(&mut daemon, &mut reader, &sink);
            return 0;
        }
    }
}

/// A7: stop a running touch stream before the process goes away. `touch.off` already
/// handles the requested stop; this covers `shutdown` and stdin EOF while streaming.
/// On a host no thread was ever spawned, so it is a no-op apart from clearing state.
fn stop_touch_stream(
    daemon: &mut Daemon,
    reader: &mut Option<std::thread::JoinHandle<()>>,
    sink: &LineSink,
) {
    if let Some(ctl) = daemon.stream() {
        // No explicit `touch.off` was issued, so flip the flag ourselves and log it the
        // same way the loop would.
        write_line(
            sink,
            &Event::info(format!(
                "touch: stopping {} (process exit; {} frames, {} events)",
                ctl.node,
                ctl.frames.load(Ordering::Relaxed),
                ctl.events.load(Ordering::Relaxed)
            )),
        );
        ctl.stop.store(true, Ordering::Relaxed);
    }
    if let Some(handle) = reader.take() {
        let _ = handle.join();
    }
    daemon.forget_stream();
}

/// What one line read produced.
enum LineRead {
    /// A line that fit; `out` holds its bytes (including the newline).
    Line,
    /// No more input.
    Eof,
    /// The line was longer than [`MAX_LINE`]; it was consumed and dropped, never buffered.
    TooLong,
}

/// Read one line into `out` without ever holding more than `MAX_LINE` bytes of it.
///
/// `BufRead::read_line` would grow the buffer to the whole line before any length check,
/// so a single unterminated line could exhaust memory. Here an oversized line is drained
/// straight from the reader and reported as [`LineRead::TooLong`].
fn read_line_bounded(reader: &mut impl BufRead, out: &mut String) -> io::Result<LineRead> {
    out.clear();
    let mut too_long = false;
    let mut saw_any = false;
    loop {
        let available = match reader.fill_buf() {
            Ok(buf) => buf,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        if available.is_empty() {
            // EOF mid-line: hand back what there was, unless it was already too long.
            return Ok(match (saw_any, too_long) {
                (false, _) => LineRead::Eof,
                (true, true) => LineRead::TooLong,
                (true, false) => LineRead::Line,
            });
        }

        let (used, newline) = match available.iter().position(|&b| b == b'\n') {
            Some(index) => (index + 1, true),
            None => (available.len(), false),
        };
        saw_any = true;

        if !too_long {
            if out.len() + used > MAX_LINE {
                too_long = true;
                out.clear();
                out.shrink_to(0);
            } else {
                let chunk = &available[..used];
                match std::str::from_utf8(chunk) {
                    Ok(text) => out.push_str(text),
                    Err(_) => out.push_str(&String::from_utf8_lossy(chunk)),
                }
            }
        }

        reader.consume(used);
        if newline {
            return Ok(if too_long { LineRead::TooLong } else { LineRead::Line });
        }
    }
}

fn print_help() {
    println!(
        "{NAME} {VERSION} - ViOS daemon (protocol {PROTOCOL})

Usage: {NAME} [--stdio] [--self-test] [--version] [--help]

  (no arguments)  speak the JSON protocol on stdin/stdout until stdin closes
  --stdio         same; explicit about the only channel the daemon has
  --self-test     run the protocol checks in-process and exit (CI uses this)
  --version       print the version
  --help          print this text

Protocol: one JSON object per line in, one JSON object per line out.

  -> {{\"id\":1,\"cmd\":\"hello\"}}     <- {{\"id\":1,\"cmd\":\"hello\",\"ok\":true,...}}
  -> {{\"id\":2,\"cmd\":\"start\"}}     <- log events, then a reply with \"state\":\"running\"
  -> {{\"id\":3,\"cmd\":\"stop\"}}      <- a reply with \"state\":\"idle\"
  -> {{\"id\":4,\"cmd\":\"status\"}}    <- a reply carrying the facts
  -> {{\"id\":5,\"cmd\":\"probe\"}}     <- read-only inventory, state unchanged
  -> {{\"id\":6,\"cmd\":\"touch.on\",\"arg\":\"event4\"}} <- stream started; {0} frames follow
  -> {{\"id\":7,\"cmd\":\"touch\"}}     <- stream status (node, frame/event counters)
  -> {{\"id\":8,\"cmd\":\"touch.off\"}}  <- stream stopped, counters in the reply
  -> {{\"id\":10,\"cmd\":\"ios.status\"}} <- read-only session state (oneios_root.sh status)
  -> {{\"id\":11,\"cmd\":\"ios.start\",\"arg\":\"115\"}} <- switch <versionCode> 1; session starts detached
  -> {{\"id\":12,\"cmd\":\"ios.stop\"}}  <- oneios_root.sh return; Origin restores detached
  -> {{\"id\":9,\"cmd\":\"shutdown\"}}  <- a reply, then exit 0

A7 streaming is read-only: the node is opened O_RDONLY and never grabbed, so Android
keeps full input while the daemon observes multitouch frames. A8's ios.* commands run
the staged root script /data/local/tmp/oneios/bin/oneios_root.sh (the same contract as
the host tool's phone switch/status/return); the session itself is started by that
script, and the daemon writes nothing to /data itself.",
        "{\"event\":\"touch\",...}"
    );
}

/// In-process protocol check, so CI can verify the binary without a phone.
fn self_test() -> i32 {
    let mut daemon = Daemon::new();
    let mut failures = 0usize;
    let mut check = |name: &str, ok: bool| {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            failures += 1;
        }
    };

    let hello = daemon.handle(Request { id: Some(1), cmd: "hello".to_string(), arg: None });
    check("hello replies ok", hello.reply.ok);
    check("hello echoes the id", hello.reply.id == Some(1));
    check("hello starts idle", hello.reply.state == "idle");
    let facts = hello.reply.data.clone().unwrap_or(serde_json::Value::Null);
    check("hello reports the protocol", facts["protocol"] == PROTOCOL);
    check("hello reports a stub", facts["stub"] == true);
    check("hello reports a pid", facts["pid"].as_u64().unwrap_or(0) > 0);
    check(
        "selinux context carries no NUL",
        facts["selinux_context"].as_str().map(|s| !s.contains('\0')).unwrap_or(true),
    );

    let start = daemon.handle(Request { id: Some(2), cmd: "start".to_string(), arg: None });
    check("start replies ok", start.reply.ok);
    check("start moves to running", start.reply.state == "running");
    check("start logs that it is a stub", start.events.iter().any(|e| e.line.contains("stub")));

    let stop = daemon.handle(Request { id: Some(3), cmd: "stop".to_string(), arg: None });
    check("stop replies ok", stop.reply.ok);
    check("stop returns to idle", stop.reply.state == "idle");

    let unknown = daemon.handle(Request { id: Some(4), cmd: "boot-ios".to_string(), arg: None });
    check("unknown command is refused", !unknown.reply.ok && !unknown.exit);

    let probe = daemon.handle(Request { id: Some(5), cmd: "probe".to_string(), arg: None });
    check(
        "probe is read-only and leaves state idle",
        probe.reply.ok
            && probe.reply.state == "idle"
            && probe.reply.data.as_ref().and_then(|d| d["read_only"].as_bool()) == Some(true),
    );

    // A7: the touch stream commands. `touch` is a status query; `touch.on` with an
    // explicit node returns a Start action (the loop, not handle, spawns the thread, so
    // the self-test runs identically on a host with no /dev/input).
    let status = daemon.handle(Request { id: Some(7), cmd: "touch".to_string(), arg: None });
    check(
        "touch status shows not streaming",
        status.reply.ok
            && status
                .reply
                .data
                .as_ref()
                .and_then(|d| d["streaming"].as_bool())
                == Some(false),
    );

    let on =
        daemon.handle(Request { id: Some(8), cmd: "touch.on".to_string(), arg: Some("event4".to_string()) });
    check(
        "touch.on returns a Start action for the node",
        on.reply.ok && on.action == Action::TouchStart { node: "event4".to_string() },
    );

    let on_again =
        daemon.handle(Request { id: Some(9), cmd: "touch.on".to_string(), arg: None });
    check("second touch.on is refused", !on_again.reply.ok);

    let off = daemon.handle(Request { id: Some(10), cmd: "touch.off".to_string(), arg: None });
    check(
        "touch.off returns a Stop action and reports zero frames",
        off.reply.ok
            && matches!(off.action, Action::TouchStop)
            && off.reply.data.as_ref().and_then(|d| d["streaming"].as_bool()) == Some(false),
    );

    // A8: the iOS session commands parse into their actions without running anything
    // (the loop executes the script on the phone; handle stays pure).
    let ios_status =
        daemon.handle(Request { id: Some(11), cmd: "ios.status".to_string(), arg: None });
    check(
        "ios.status returns the status action",
        ios_status.reply.ok && ios_status.action == Action::IosStatus,
    );
    let ios_start = daemon.handle(Request {
        id: Some(12),
        cmd: "ios.start".to_string(),
        arg: Some("115".to_string()),
    });
    check(
        "ios.start carries the versionCode",
        ios_start.reply.ok && ios_start.action == Action::IosStart { code: Some(115) },
    );
    let ios_bad = daemon.handle(Request {
        id: Some(13),
        cmd: "ios.start".to_string(),
        arg: Some("x".to_string()),
    });
    check("ios.start refuses a non-decimal versionCode", !ios_bad.reply.ok);
    let ios_stop = daemon.handle(Request { id: Some(14), cmd: "ios.stop".to_string(), arg: None });
    check(
        "ios.stop returns the stop action",
        ios_stop.reply.ok && ios_stop.action == Action::IosStop,
    );

    let shutdown = daemon.handle(Request { id: Some(6), cmd: "shutdown".to_string(), arg: None });
    check("shutdown replies before exiting", shutdown.reply.ok && shutdown.exit);

    // A7: the pure tracker. Protocol B: slot 0 pressed, moved, then lifted. Idle frames
    // (nothing down) are dropped, so 9 of the 10 reports carry a frame.
    let mut tracker = TouchTracker::default();
    let ev = |sec: i64, us: i64, kind: u16, code: u16, value: i32| InputEventRaw {
        ts_sec: sec,
        ts_usec: us,
        kind,
        code,
        value,
    };
    let mut frames = 0usize;
    let mut first: Option<(i32, i32)> = None;
    for i in 0u64..10 {
        let t = i as i64;
        tracker.event(ev(t, 0, EV_ABS, ABS_MT_SLOT, 0));
        if i == 0 {
            tracker.event(ev(t, 1, EV_ABS, ABS_MT_TRACKING_ID, 42));
            tracker.event(ev(t, 2, EV_ABS, ABS_MT_POSITION_X, 500));
            tracker.event(ev(t, 3, EV_ABS, ABS_MT_POSITION_Y, 300));
        }
        if i == 9 {
            tracker.event(ev(t, 9, EV_ABS, ABS_MT_TRACKING_ID, -1));
        }
        if let Some(frame) = tracker.event(ev(t, 99, EV_SYN, 0, 0)) {
            frames += 1;
            if first.is_none() {
                first = frame.slots.first().copied();
            }
        }
    }
    check("tracker emits a frame while the finger is down", frames == 9);
    check(
        "tracker frames carry the slot position",
        first.is_some_and(|(x, y)| x == 500 && y == 300),
    );
    // A7: the byte parser. Two 24-byte records plus a 3-byte partial tail.
    let mut bytes = Vec::new();
    let mut push = |sec: i64, usec: i64, kind: u16, code: u16, value: i32| {
        bytes.extend_from_slice(&sec.to_le_bytes());
        bytes.extend_from_slice(&usec.to_le_bytes());
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&code.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
    };
    push(1, 2, EV_ABS, ABS_MT_SLOT, 0);
    push(1, 3, EV_SYN, 0, 0);
    bytes.extend_from_slice(&[0u8; 3]); // partial third record
    let (events, consumed) = viosd::parse_input_events(&bytes);
    check("parser decodes whole records only", events.len() == 2 && consumed == 2 * INPUT_EVENT_SIZE);
    check(
        "parsed records keep their fields",
        events.first().is_some_and(|e| {
            e.kind == EV_ABS && e.code == ABS_MT_SLOT && e.value == 0 && e.ts_us() == 1_000_002
        }),
    );

    let json = serde_json::to_string(&shutdown.reply).unwrap_or_default();
    check("replies serialize as one line", !json.contains('\n') && json.starts_with('{'));

    println!(
        "{} self-test: {} check(s) failed",
        if failures == 0 { "PASS" } else { "FAIL" },
        failures
    );
    if failures == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn reads_short_lines_then_eof() {
        let mut reader = Cursor::new(b"hello\nworld\n".to_vec());
        let mut out = String::new();
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Line)));
        assert_eq!(out, "hello\n");
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Line)));
        assert_eq!(out, "world\n");
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Eof)));
    }

    #[test]
    fn oversized_line_is_drained_not_buffered() {
        let mut data = vec![b'x'; MAX_LINE + 100];
        data.push(b'\n');
        data.extend_from_slice(b"{\"cmd\":\"hello\"}\n");
        let mut reader = Cursor::new(data);
        let mut out = String::new();
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::TooLong)));
        assert!(out.is_empty());
        // The reader is left at the start of the next line.
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Line)));
        assert_eq!(out.trim(), "{\"cmd\":\"hello\"}");
    }

    #[test]
    fn final_line_without_newline() {
        let mut reader = Cursor::new(b"{\"cmd\":\"status\"}".to_vec());
        let mut out = String::new();
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Line)));
        assert_eq!(out, "{\"cmd\":\"status\"}");
        assert!(matches!(read_line_bounded(&mut reader, &mut out), Ok(LineRead::Eof)));
    }
}
