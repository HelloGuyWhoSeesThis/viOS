// SPDX-License-Identifier: GPL-3.0-or-later
//! A8 (protocol 7): app-driven OneiOS session control for `viosd`.
//!
//! Mirrors the host tool's contract (`oneios-tool` `phone.rs` / `adb.rs`) against the
//! staged root script `/data/local/tmp/oneios/bin/oneios_root.sh` (root-owned, staged by
//! the OneOS fork):
//!
//! * `ios.status` -> `sh {ROOT_SH} status` (read-only `@@RESULT` lines) plus the live
//!   session check the host uses (`session/xnuhost.pid` names a live xnuhost process).
//! * `ios.start`  -> `{BUSYBOX} setsid sh {ROOT_SH} switch <versionCode> 1`. The script
//!   runs its preflight synchronously and answers `@@OK switch` or `@@REFUSED ...`; the
//!   session itself detaches (`setsid`, init's mount namespace) and Origin stops about
//!   40 s later. `setsid` can make the wrapper return before the answer is printed, so
//!   like the host tool we also accept a new `epoch` line at the end of `switch.log`.
//! * `ios.stop`   -> `sh {ROOT_SH} return` (`@@OK return nothing` / `@@OK return
//!   started`). The in-place return detaches and writes `One UI restored` (tooling
//!   wording) to return.log; the fail-safe restart is its backstop.
//!
//! `Daemon::handle` never executes anything: it only parses the request into an
//! [`Action`](crate::Action). The pure parsers below are host-testable; `execute` and
//! the `phone` module (unix only) run the script on the phone.

/// The staged root script (same path as the host tool's `phone.rs::ROOT_SH`).
pub const ROOT_SH: &str = "/data/local/tmp/oneios/bin/oneios_root.sh";
/// KazeSU's busybox (same constant as the host tool's `adb.rs::BUSYBOX`).
pub const BUSYBOX: &str = "/data/adb/ksu/bin/busybox";
/// The staged set (runtime, image, data image) under `/data/local/tmp`.
pub const STAGE: &str = "/data/local/tmp/oneios";
/// The OneOS app whose installed versionCode owns the session (host `phone.rs::APP_ID`).
pub const APP_ID: &str = "com.fahadali.oneos";

/// Lines the root script prefixes with `@@` (`@@RESULT ...`, `@@OK ...`, `@@REFUSED ...`).
pub fn protocol_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| l.starts_with("@@"))
        .map(str::to_string)
        .collect()
}

/// First refusal/failure line of a script answer, as the host tool looks for it:
/// `@@REFUSED`, `@@ERROR` or `@@USAGE`.
pub fn refusal_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|l| l.starts_with("@@REFUSED") || l.starts_with("@@ERROR") || l.starts_with("@@USAGE"))
        .map(str::to_string)
}

/// The switch preflight accepted the request (`@@OK switch` on a line of its own).
pub fn switch_ok(text: &str) -> bool {
    text.lines().any(|l| l.trim() == "@@OK switch")
}

/// How a `return` verb answer reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReturnVerdict {
    /// `@@OK return nothing`: no session was open, nothing was asked.
    Nothing,
    /// `@@OK return started`: the in-place return is running detached.
    Started,
    /// `@@REFUSED ...` / `@@ERROR ...` / `@@USAGE ...`.
    Refused(String),
    /// No `@@OK return` line (the script gave no usable answer); carries the last lines.
    Unanswered(String),
}

/// Classify the output of `sh {ROOT_SH} return`.
pub fn return_verdict(text: &str) -> ReturnVerdict {
    if let Some(why) = refusal_line(text) {
        return ReturnVerdict::Refused(why);
    }
    let mut started = false;
    for l in text.lines().map(str::trim) {
        if l == "@@OK return nothing" {
            return ReturnVerdict::Nothing;
        }
        if l == "@@OK return started" {
            started = true;
        }
    }
    if started {
        ReturnVerdict::Started
    } else {
        ReturnVerdict::Unanswered(last_lines(text, 3))
    }
}

/// How a `switch` answer reads (host `phone.rs::switch` logic, pure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchVerdict {
    /// `@@OK switch` on the script's own output.
    Started,
    /// No `@@OK switch` yet, but `switch.log` has a new `epoch` line (setsid let the
    /// wrapper go before the script answered).
    StartedByLog(u64),
    /// `@@REFUSED ...` / `@@ERROR ...` / `@@USAGE ...`.
    Refused(String),
}

/// Decide a switch from the script's output, `switch.log`'s latest epoch line and the
/// phone's epoch read before starting. `None` means "keep polling".
pub fn switch_verdict(said: &str, before_epoch: u64, last_log_epoch: Option<u64>) -> Option<SwitchVerdict> {
    if let Some(why) = refusal_line(said) {
        return Some(SwitchVerdict::Refused(why));
    }
    if switch_ok(said) {
        return Some(SwitchVerdict::Started);
    }
    match last_log_epoch {
        Some(e) if e >= before_epoch => Some(SwitchVerdict::StartedByLog(e)),
        _ => None,
    }
}

/// The phone's epoch from the last `switch.log` line that mentions an epoch
/// (host: `grep epoch switch.log | tail -n 1` then the word after `epoch`).
pub fn switch_log_epoch(grep_output: &str) -> Option<u64> {
    let line = grep_output.lines().last()?;
    let mut words = line.split_whitespace();
    words.find(|w| *w == "epoch")?;
    words.next()?.parse().ok()
}

/// `versionCode=N` from `dumpsys package <id>` (host `phone.rs::installed_app`).
pub fn parse_version_code(dumpsys: &str) -> Option<u64> {
    dumpsys
        .lines()
        .flat_map(str::split_whitespace)
        .find_map(|w| w.strip_prefix("versionCode=").and_then(|v| v.parse().ok()))
}

/// The session check the host tool runs (`adb.rs::session_check_script`): the pid in
/// `session/xnuhost.pid` names a live process whose cmdline mentions xnuhost.
pub fn session_check_script() -> String {
    format!(
        "p=$(cat {STAGE}/session/xnuhost.pid 2>/dev/null); [ -n \"$p\" ] && cat /proc/$p/cmdline 2>/dev/null | tr '\\0' ' ' | grep -q xnuhost && echo open || echo closed"
    )
}

fn split_first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    match text.find(char::is_whitespace) {
        Some(i) => (&text[..i], text[i..].trim_start()),
        None => (text, ""),
    }
}

/// What `ios.status` reports: the script's `@@RESULT` lines plus the live session check.
pub fn status_json(script_out: &str, session_open: bool) -> serde_json::Value {
    let lines = protocol_lines(script_out);
    let mut ready: Option<bool> = None;
    let mut ready_detail = String::new();
    let mut session = String::new();
    let mut outcome = String::new();
    let mut stage = String::new();
    for l in &lines {
        if let Some(rest) = l.strip_prefix("@@RESULT ready ") {
            let (word, detail) = split_first_word(rest);
            ready = Some(word == "1");
            ready_detail = detail.to_string();
        } else if let Some(rest) = l.strip_prefix("@@RESULT session ") {
            session = rest.to_string();
        } else if let Some(rest) = l.strip_prefix("@@RESULT outcome ") {
            outcome = rest.to_string();
        } else if let Some(rest) = l.strip_prefix("@@RESULT stage ") {
            stage = rest.to_string();
        }
    }
    serde_json::json!({
        "session_open": session_open,
        "stage": stage,
        "ready": ready,
        "ready_detail": ready_detail,
        "session": session,
        "outcome": outcome,
        "script_ok": lines.iter().any(|l| l == "@@OK status"),
        "lines": lines,
    })
}

/// One human-readable line from [`status_json`], used for the reply message and log.
pub fn summarize_status(data: &serde_json::Value) -> String {
    let open = data["session_open"].as_bool().unwrap_or(false);
    let session = data["session"].as_str().unwrap_or("");
    let outcome = data["outcome"].as_str().unwrap_or("");
    let ready = match data["ready"].as_bool() {
        Some(true) => "ready 1",
        Some(false) => "ready 0",
        None => "ready ?",
    };
    let detail = data["ready_detail"].as_str().unwrap_or("");
    let mut out = format!(
        "session {} ({}); {}",
        if open { "open" } else { "closed" },
        if session.is_empty() { "?" } else { session },
        ready
    );
    if !detail.is_empty() {
        out.push_str(": ");
        out.push_str(detail);
    }
    if !outcome.is_empty() && outcome != "none" {
        out.push_str(&format!("; outcome {outcome}"));
    }
    out
}

/// Take the last `n` non-empty lines, joined with " | " (host `adb.rs::last_lines`).
pub fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join(" | ")
}

/// A8: run one `Action` on the phone and fold the result into the reply the stdio loop
/// emits. Only compiled for the phone targets (the host build keeps `handle` pure).
#[cfg(any(target_os = "linux", target_os = "android"))]
pub use phone::execute;

#[cfg(any(target_os = "linux", target_os = "android"))]
mod phone {
    use super::{
        last_lines, parse_version_code, return_verdict, session_check_script, status_json,
        summarize_status, switch_log_epoch, switch_verdict, ReturnVerdict, SwitchVerdict,
        APP_ID, BUSYBOX, ROOT_SH, STAGE,
    };
    use crate::{Action, Event, Reply};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// Where the wrapper's stdout+stderr go. A file (not a pipe) because the detached
    /// session's `setsid` child inherits fd 1 and would keep a pipe open forever.
    /// viosd handles requests one at a time, so one name per process is enough.
    fn capture_path() -> String {
        format!("/data/local/tmp/viosd-ios-{}.out", std::process::id())
    }

    /// Run `sh -c <cmdline>` with stdout+stderr redirected to `path`, wait for the direct
    /// child (killed at `timeout`), and return what the file held at that moment.
    fn run_capture(cmdline: &str, path: &str, timeout: Duration) -> Result<(String, bool), String> {
        let file = std::fs::File::create(path).map_err(|e| format!("cannot create {path}: {e}"))?;
        let copy = file.try_clone().map_err(|e| format!("cannot clone {path}: {e}"))?;
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(cmdline)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file))
            .stderr(Stdio::from(copy))
            .spawn()
            .map_err(|e| format!("cannot spawn sh -c: {e}"))?;
        let deadline = Instant::now() + timeout;
        let mut timed_out = false;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        timed_out = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(format!("waiting for sh -c: {e}")),
            }
        }
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Ok((text, timed_out))
    }

    /// One short command; the capture file is removed again. A timeout is an error.
    fn run_line(cmdline: &str, timeout: Duration) -> Result<String, String> {
        let path = capture_path();
        let result = run_capture(cmdline, &path, timeout);
        let _ = std::fs::remove_file(&path);
        let (text, timed_out) = result?;
        if timed_out {
            Err(format!("timed out after {} s", timeout.as_secs()))
        } else {
            Ok(text)
        }
    }

    /// `Some(true|false)` from the host's session check; `None` if it gave no answer.
    fn session_open() -> Option<bool> {
        match run_line(&session_check_script(), Duration::from_secs(15)) {
            Ok(text) => match text.trim() {
                "open" => Some(true),
                "closed" => Some(false),
                _ => None,
            },
            Err(_) => None,
        }
    }

    /// Installed versionCode of the OneOS app (`dumpsys package <id>`), if installed.
    fn installed_version_code() -> Result<Option<u64>, String> {
        let out = run_line(&format!("dumpsys package {APP_ID}"), Duration::from_secs(30))?;
        Ok(parse_version_code(&out))
    }

    /// Run the root script for `action` and produce the events + final reply.
    pub fn execute(action: Action, reply: Reply) -> (Vec<Event>, Reply) {
        match action {
            Action::IosStatus => status(reply),
            Action::IosStart { code } => start(code, reply),
            Action::IosStop => stop(reply),
            _ => (Vec::new(), reply),
        }
    }

    fn fail(mut reply: Reply, message: String) -> (Vec<Event>, Reply) {
        reply.ok = false;
        reply.message = message.clone();
        (vec![Event::warn(format!("ios: {message}"))], reply)
    }

    fn status(mut reply: Reply) -> (Vec<Event>, Reply) {
        let out = match run_line(&format!("sh {ROOT_SH} status"), Duration::from_secs(90)) {
            Ok(out) => out,
            Err(msg) => return fail(reply, format!("ios.status failed: {msg}")),
        };
        let open = session_open().unwrap_or_else(|| {
            out.lines().any(|l| l.trim_start().starts_with("@@RESULT session open"))
        });
        let data = status_json(&out, open);
        let message = summarize_status(&data);
        reply.ok = true;
        reply.message = message.clone();
        reply.data = Some(data);
        (vec![Event::info(format!("ios: {message}"))], reply)
    }

    fn start(code: Option<u64>, mut reply: Reply) -> (Vec<Event>, Reply) {
        // 1. Which versionCode the switch records for the session (host: installed app).
        let code = match code {
            Some(c) => c,
            None => match installed_version_code() {
                Ok(Some(c)) => c,
                Ok(None) => {
                    return fail(
                        reply,
                        format!("{APP_ID} is not installed, so there is no versionCode for the switch (pass arg=<versionCode>)"),
                    )
                }
                Err(msg) => return fail(reply, format!("cannot read {APP_ID}'s versionCode: {msg}")),
            },
        };
        // 2. A session must not already be open (the script refuses too; this is the host's
        //    refuse_in_session step and gives the app a clear answer).
        if session_open() == Some(true) {
            return fail(reply, "an iOS session is already open: stop it first (ios.stop)".to_string());
        }
        // 3. The phone's clock before the switch, for the switch.log epoch fallback.
        let before: u64 = match run_line("date +%s", Duration::from_secs(10))
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            Some(e) => e,
            None => return fail(reply, "cannot read the phone clock (date +%s)".to_string()),
        };
        // 4. Preflight + detached session start. The wrapper can return before the script
        //    answers (setsid forks first), so the answer is polled from the capture file.
        let path = capture_path();
        let cmd = format!("{BUSYBOX} setsid sh {ROOT_SH} switch {code} 1");
        if let Err(msg) = run_capture(&cmd, &path, Duration::from_secs(120)) {
            let _ = std::fs::remove_file(&path);
            return fail(reply, format!("ios.start failed: {msg}"));
        }
        let deadline = Instant::now() + Duration::from_secs(90);
        let verdict = loop {
            let said = std::fs::read_to_string(&path).unwrap_or_default();
            let log_epoch = run_line(
                &format!("grep epoch {STAGE}/switch.log 2>/dev/null | tail -n 1"),
                Duration::from_secs(10),
            )
            .ok()
            .and_then(|log| switch_log_epoch(&log));
            if let Some(v) = switch_verdict(&said, before, log_epoch) {
                break Some(v);
            }
            if Instant::now() >= deadline {
                break None;
            }
            std::thread::sleep(Duration::from_millis(500));
        };
        let tail = last_lines(&std::fs::read_to_string(&path).unwrap_or_default(), 3);
        let _ = std::fs::remove_file(&path);

        match verdict {
            Some(SwitchVerdict::Started) => {
                reply.ok = true;
                reply.message = format!(
                    "switch started (versionCode {code}); Origin stops in about 40 s; watch ios.status"
                );
                reply.data = Some(serde_json::json!({
                    "versionCode": code, "started": true, "via": "stdout",
                }));
                (vec![Event::info(format!("ios: {}", reply.message))], reply)
            }
            Some(SwitchVerdict::StartedByLog(epoch)) => {
                reply.ok = true;
                reply.message = format!(
                    "switch started (versionCode {code}; no answer on stdout, switch.log epoch {epoch} >= {before}); Origin stops in about 40 s; watch ios.status"
                );
                reply.data = Some(serde_json::json!({
                    "versionCode": code, "started": true, "via": "switch.log", "epoch": epoch,
                }));
                (vec![Event::info(format!("ios: {}", reply.message))], reply)
            }
            Some(SwitchVerdict::Refused(why)) => fail(reply, format!("the switch did not start: {why}")),
            None => fail(
                reply,
                format!(
                    "the switch gave no answer and switch.log has no new start line{}",
                    if tail.is_empty() { String::new() } else { format!(": {tail}") }
                ),
            ),
        }
    }

    fn stop(mut reply: Reply) -> (Vec<Event>, Reply) {
        let out = match run_line(&format!("sh {ROOT_SH} return"), Duration::from_secs(60)) {
            Ok(out) => out,
            Err(msg) => return fail(reply, format!("ios.stop failed: {msg}")),
        };
        match return_verdict(&out) {
            ReturnVerdict::Nothing => {
                reply.ok = true;
                reply.message = "no iOS session open; nothing to return".to_string();
                reply.data = Some(serde_json::json!({ "returned": false, "reason": "nothing" }));
                (vec![Event::info(format!("ios: {}", reply.message))], reply)
            }
            ReturnVerdict::Started => {
                reply.ok = true;
                reply.message = "return requested: Origin restores in about 45 s (fail-safe restart covers a stall); watch ios.status".to_string();
                reply.data = Some(serde_json::json!({ "returned": true, "reason": "started" }));
                (vec![Event::info(format!("ios: {}", reply.message))], reply)
            }
            ReturnVerdict::Refused(why) => fail(reply, format!("the return was refused: {why}")),
            ReturnVerdict::Unanswered(tail) => {
                fail(reply, format!("the return gave no answer: {tail}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_lines_keeps_only_at_lines() {
        let text = "noise\n@@RESULT stage present\n  @@OK status  \nPREFLIGHT OK\n";
        assert_eq!(
            protocol_lines(text),
            vec!["@@RESULT stage present".to_string(), "@@OK status".to_string()]
        );
    }

    #[test]
    fn refusal_line_finds_the_host_markers() {
        assert_eq!(refusal_line("@@OK switch\n").as_deref(), None);
        assert_eq!(
            refusal_line("PREFLIGHT OK\n@@REFUSED an iOS session is already running\n").as_deref(),
            Some("@@REFUSED an iOS session is already running")
        );
        assert_eq!(refusal_line("@@ERROR broken\n").as_deref(), Some("@@ERROR broken"));
        assert_eq!(refusal_line("@@USAGE switch <versionCode>\n").as_deref(), Some("@@USAGE switch <versionCode>"));
    }

    #[test]
    fn switch_ok_requires_the_exact_line() {
        assert!(switch_ok("PREFLIGHT OK\n@@OK switch\n"));
        assert!(!switch_ok("@@OK switch extra\n"));
        assert!(!switch_ok(""));
    }

    #[test]
    fn return_verdict_reads_both_ok_lines() {
        assert_eq!(return_verdict("@@OK return nothing\n"), ReturnVerdict::Nothing);
        assert_eq!(return_verdict("@@OK return started\n"), ReturnVerdict::Started);
        assert_eq!(
            return_verdict("@@REFUSED an iOS session is already running\n"),
            ReturnVerdict::Refused("@@REFUSED an iOS session is already running".to_string())
        );
        assert!(matches!(return_verdict("nothing useful\nmore\n"), ReturnVerdict::Unanswered(t) if t == "nothing useful | more"));
    }

    #[test]
    fn switch_verdict_mirrors_the_host_fallback() {
        // The script answered on stdout.
        assert_eq!(switch_verdict("@@OK switch\n", 100, None), Some(SwitchVerdict::Started));
        // A refusal wins over everything, including a new log epoch.
        assert_eq!(
            switch_verdict("@@REFUSED no busybox\n", 100, Some(200)),
            Some(SwitchVerdict::Refused("@@REFUSED no busybox".to_string()))
        );
        // No stdout answer but switch.log has a new epoch line (setsid let adb go first).
        assert_eq!(switch_verdict("", 100, Some(100)), Some(SwitchVerdict::StartedByLog(100)));
        assert_eq!(switch_verdict("", 100, Some(101)), Some(SwitchVerdict::StartedByLog(101)));
        // An old epoch or no log line is not an answer: keep polling.
        assert_eq!(switch_verdict("", 100, Some(99)), None);
        assert_eq!(switch_verdict("", 100, None), None);
    }

    #[test]
    fn switch_log_epoch_parses_the_last_epoch_line() {
        let log = "=== OneOS app switch 2026-12-25 10:00:00 epoch 1796000000 versionCode 7 ===\n\
                   === OneOS app switch 2026-12-25 10:05:00 epoch 1796000300 versionCode 8 ===\n";
        assert_eq!(switch_log_epoch(log), Some(1796000300));
        assert_eq!(switch_log_epoch("no epoch here\n"), None);
        assert_eq!(switch_log_epoch(""), None);
        assert_eq!(switch_log_epoch("epoch notanumber\n"), None);
    }

    #[test]
    fn parse_version_code_reads_dumpsys() {
        let dumpsys = "Package [com.fahadali.oneos] (a1b2c3):\n  versionCode=115 minSdk=29 targetSdk=34\n  versionName=1.4.2\n";
        assert_eq!(parse_version_code(dumpsys), Some(115));
        assert_eq!(parse_version_code("Package [other]\n  versionName=1.0\n"), None);
    }

    #[test]
    fn session_check_script_matches_the_host_shape() {
        let script = session_check_script();
        assert!(script.contains("/data/local/tmp/oneios/session/xnuhost.pid"));
        assert!(script.contains("grep -q xnuhost && echo open || echo closed"));
    }

    #[test]
    fn status_json_reads_the_script_lines() {
        let out = "@@RESULT stage present\n\
                   @@RESULT session open running\n\
                   @@RESULT outcome none\n\
                   @@RESULT ready 0 One UI's framework is not running (another session, or a return in progress): restart the phone first\n\
                   @@OK status\n";
        let data = status_json(out, true);
        assert_eq!(data["session_open"], true);
        assert_eq!(data["stage"], "present");
        assert_eq!(data["ready"], false);
        assert_eq!(
            data["ready_detail"],
            "One UI's framework is not running (another session, or a return in progress): restart the phone first"
        );
        assert_eq!(data["session"], "open running");
        assert_eq!(data["outcome"], "none");
        assert_eq!(data["script_ok"], true);
        assert_eq!(data["lines"].as_array().map(|a| a.len()), Some(5));

        let idle = status_json("@@RESULT session none never\n@@RESULT ready 1\n@@OK status\n", false);
        assert_eq!(idle["ready"], true);
        assert_eq!(idle["ready_detail"], "");
        assert_eq!(idle["session"], "none never");
    }

    #[test]
    fn summarize_status_is_one_line() {
        let open = status_json("@@RESULT session open running\n@@RESULT outcome inplace restored\n@@RESULT ready 0 busy\n@@OK status\n", true);
        assert_eq!(summarize_status(&open), "session open (open running); ready 0: busy; outcome inplace restored");
        let closed = status_json("@@RESULT session none never\n@@RESULT outcome none\n@@RESULT ready 1\n@@OK status\n", false);
        assert_eq!(summarize_status(&closed), "session closed (none never); ready 1");
        let empty = status_json("", false);
        assert_eq!(summarize_status(&empty), "session closed (?); ready ?");
    }
}
