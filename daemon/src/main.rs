// SPDX-License-Identifier: GPL-3.0-or-later
//! `viosd` - the ViOS daemon.
//!
//! A1 scope: one newline-delimited JSON request per line on stdin, one JSON line per
//! reply or event on stdout, and an exit when stdin closes. Nothing else happens - no
//! kernel, no device node, no file write, no root request. See `docs/app-milestone-a1.md`.
//!
//! Exit codes: 0 clean (shutdown command or stdin closed), 1 self-test failed,
//! 2 usage error.

use std::io::{self, BufRead, Write};

use viosd::{Daemon, Event, Request, NAME, PROTOCOL, VERSION};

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
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let mut daemon = Daemon::new();
    let mut line = String::new();

    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => {
                eprintln!("{NAME}: stdin closed, exiting");
                return 0;
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("{NAME}: stdin error: {err}");
                return 1;
            }
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.len() > MAX_LINE {
            emit(&mut output, &Event::warn("request line too long, ignored"));
            continue;
        }

        let request: Request = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(err) => {
                emit(&mut output, &Event::warn(format!("bad request: {err}")));
                continue;
            }
        };

        let outcome = daemon.handle(request);
        for event in &outcome.events {
            emit(&mut output, event);
        }
        if write_json(&mut output, &outcome.reply).is_err() {
            return 1;
        }
        if outcome.exit {
            return 0;
        }
    }
}

fn emit(output: &mut impl Write, event: &Event) {
    let _ = write_json(output, event);
}

fn write_json(output: &mut impl Write, value: &impl serde::Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    output.write_all(b"\n")?;
    output.flush()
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
  -> {{\"id\":5,\"cmd\":\"shutdown\"}}  <- a reply, then exit 0

Milestone A1 is a stub: start/stop change a state word. No XNU is loaded, no device node
is opened, no file is written, no root is requested."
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

    let hello = daemon.handle(Request { id: Some(1), cmd: "hello".to_string() });
    check("hello replies ok", hello.reply.ok);
    check("hello echoes the id", hello.reply.id == Some(1));
    check("hello starts idle", hello.reply.state == "idle");
    let facts = hello.reply.data.clone().unwrap_or(serde_json::Value::Null);
    check("hello reports the protocol", facts["protocol"] == PROTOCOL);
    check("hello reports a stub", facts["stub"] == true);
    check("hello reports a pid", facts["pid"].as_u64().unwrap_or(0) > 0);

    let start = daemon.handle(Request { id: Some(2), cmd: "start".to_string() });
    check("start replies ok", start.reply.ok);
    check("start moves to running", start.reply.state == "running");
    check("start logs that it is a stub", start.events.iter().any(|e| e.line.contains("stub")));

    let stop = daemon.handle(Request { id: Some(3), cmd: "stop".to_string() });
    check("stop replies ok", stop.reply.ok);
    check("stop returns to idle", stop.reply.state == "idle");

    let unknown = daemon.handle(Request { id: Some(4), cmd: "boot-ios".to_string() });
    check("unknown command is refused", !unknown.reply.ok && !unknown.exit);

    let shutdown = daemon.handle(Request { id: Some(5), cmd: "shutdown".to_string() });
    check("shutdown replies before exiting", shutdown.reply.ok && shutdown.exit);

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
