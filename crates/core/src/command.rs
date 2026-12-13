//! Desktop shell session for the terminal pane. Wasm and Android stay desktop-only.
//!
//! On Linux, macOS, and Windows the session runs inside a real PTY (Unix PTY /
//! ConPTY) so interactive programs see a TTY. Output is sanitized for the
//! traces pane: ANSI CSI/OSC sequences are stripped and carriage returns
//! collapse in-line progress updates.

#[cfg(all(
    not(target_arch = "wasm32"),
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
mod desktop {
    use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
    use std::io::{Read, Write};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    struct Session {
        child: Box<dyn Child + Send + Sync>,
        writer: Box<dyn Write + Send>,
        /// Kept alive so the reader/writer keep the PTY open.
        _master: Box<dyn MasterPty + Send>,
        output: String,
        /// Byte index into `output` where the current command's view starts.
        output_cursor: usize,
    }

    static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();

    fn slot() -> &'static Mutex<Option<Session>> {
        SESSION.get_or_init(|| Mutex::new(None))
    }

    pub fn run_command(line: &str) -> Result<String, String> {
        start_session()?;
        write_line(line)?;
        std::thread::sleep(Duration::from_millis(200));
        let mut out = poll_output();
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        while out.trim().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            out = poll_output();
        }
        if out.trim().is_empty() {
            Err("command produced no output".into())
        } else {
            Ok(out)
        }
    }

    pub fn start_session() -> Result<(), String> {
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        if let Some(session) = guard.as_mut() {
            if session.child.try_wait().map_err(|err| err.to_string())?.is_none() {
                return Ok(());
            }
        }
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 32,
                cols: 100,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| err.to_string())?;
        let child = pair
            .slave
            .spawn_command(shell_command())
            .map_err(|err| err.to_string())?;
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| err.to_string())?;
        let writer = pair.master.take_writer().map_err(|err| err.to_string())?;
        *guard = Some(Session {
            child,
            writer,
            _master: pair.master,
            output: String::new(),
            output_cursor: 0,
        });
        drop(guard);
        std::thread::spawn(move || pump(reader));
        Ok(())
    }

    pub fn write_line(line: &str) -> Result<(), String> {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.len() > 8_000 {
            return Err("input is too long".into());
        }
        start_session()?;
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        let session = guard.as_mut().ok_or("no terminal session")?;
        write!(session.writer, "{line}\n").map_err(|err| err.to_string())?;
        session.writer.flush().map_err(|err| err.to_string())?;
        // New command: pane shows from this marker, not prior scrollback.
        session.output_cursor = session.output.len();
        // Local marker so the pane shows what we sent even before PTY echo.
        super::merge_terminal_output(&mut session.output, &format!("$ {line}\n"));
        Ok(())
    }

    pub fn poll_output() -> String {
        let Ok(guard) = slot().lock() else {
            return String::new();
        };
        guard
            .as_ref()
            .map(|session| super::output_from_cursor(&session.output, session.output_cursor))
            .unwrap_or_default()
    }

    pub fn append_output(chunk: &str) {
        let cleaned = super::sanitize_terminal_chunk(chunk);
        if cleaned.is_empty() {
            return;
        }
        if let Ok(mut guard) = slot().lock() {
            if let Some(session) = guard.as_mut() {
                super::merge_terminal_output(&mut session.output, &cleaned);
                super::truncate_terminal_output(
                    &mut session.output,
                    &mut session.output_cursor,
                );
            }
        }
    }

    pub fn stop_session() -> Result<(), String> {
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        if let Some(mut session) = guard.take() {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
        Ok(())
    }

    pub fn session_alive() -> bool {
        let Ok(mut guard) = slot().lock() else {
            return false;
        };
        match guard.as_mut() {
            Some(session) => matches!(session.child.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn shell_command() -> CommandBuilder {
        if cfg!(windows) {
            let mut cmd = CommandBuilder::new("cmd.exe");
            cmd.arg("/Q");
            cmd.arg("/K");
            cmd.env("TERM", "xterm-256color");
            cmd
        } else {
            let mut cmd = CommandBuilder::new("sh");
            cmd.arg("-i");
            cmd.env("TERM", "xterm-256color");
            cmd
        }
    }

    fn pump(mut reader: Box<dyn Read + Send>) {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => append_output(&String::from_utf8_lossy(&buf[..n])),
                Err(_) => break,
            }
        }
    }
}

/// Pipe-backed session for targets that do not use portable-pty (e.g. Android).
#[cfg(all(
    not(target_arch = "wasm32"),
    not(any(target_os = "linux", target_os = "macos", target_os = "windows"))
))]
mod desktop {
    use std::io::{Read, Write};
    use std::process::{Child, Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    struct Session {
        child: Child,
        output: String,
        /// Byte index into `output` where the current command's view starts.
        output_cursor: usize,
    }

    static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();

    fn slot() -> &'static Mutex<Option<Session>> {
        SESSION.get_or_init(|| Mutex::new(None))
    }

    pub fn run_command(line: &str) -> Result<String, String> {
        start_session()?;
        write_line(line)?;
        std::thread::sleep(Duration::from_millis(200));
        let mut out = poll_output();
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        while out.trim().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            out = poll_output();
        }
        if out.trim().is_empty() {
            Err("command produced no output".into())
        } else {
            Ok(out)
        }
    }

    pub fn start_session() -> Result<(), String> {
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        if let Some(session) = guard.as_mut() {
            if session.child.try_wait().map_err(|err| err.to_string())?.is_none() {
                return Ok(());
            }
        }
        let mut child = shell_process()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| err.to_string())?;
        let stdout = child.stdout.take().ok_or("stdout missing")?;
        let stderr = child.stderr.take().ok_or("stderr missing")?;
        *guard = Some(Session {
            child,
            output: String::new(),
            output_cursor: 0,
        });
        drop(guard);
        std::thread::spawn(move || pump(stdout));
        std::thread::spawn(move || pump(stderr));
        Ok(())
    }

    pub fn write_line(line: &str) -> Result<(), String> {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.len() > 8_000 {
            return Err("input is too long".into());
        }
        start_session()?;
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        let session = guard.as_mut().ok_or("no terminal session")?;
        let stdin = session
            .child
            .stdin
            .as_mut()
            .ok_or("terminal stdin missing")?;
        writeln!(stdin, "{line}").map_err(|err| err.to_string())?;
        stdin.flush().map_err(|err| err.to_string())?;
        session.output_cursor = session.output.len();
        super::merge_terminal_output(&mut session.output, &format!("$ {line}\n"));
        Ok(())
    }

    pub fn poll_output() -> String {
        let Ok(guard) = slot().lock() else {
            return String::new();
        };
        guard
            .as_ref()
            .map(|session| super::output_from_cursor(&session.output, session.output_cursor))
            .unwrap_or_default()
    }

    pub fn append_output(chunk: &str) {
        let cleaned = super::sanitize_terminal_chunk(chunk);
        if cleaned.is_empty() {
            return;
        }
        if let Ok(mut guard) = slot().lock() {
            if let Some(session) = guard.as_mut() {
                super::merge_terminal_output(&mut session.output, &cleaned);
                super::truncate_terminal_output(
                    &mut session.output,
                    &mut session.output_cursor,
                );
            }
        }
    }

    pub fn stop_session() -> Result<(), String> {
        let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
        if let Some(mut session) = guard.take() {
            let _ = session.child.kill();
            let _ = session.child.wait();
        }
        Ok(())
    }

    pub fn session_alive() -> bool {
        let Ok(mut guard) = slot().lock() else {
            return false;
        };
        match guard.as_mut() {
            Some(session) => matches!(session.child.try_wait(), Ok(None)),
            None => false,
        }
    }

    fn shell_process() -> Command {
        let mut cmd = Command::new("sh");
        cmd.arg("-i");
        cmd
    }

    fn pump(mut reader: impl Read + Send + 'static) {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => append_output(&String::from_utf8_lossy(&buf[..n])),
                Err(_) => break,
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use desktop::{poll_output, run_command, session_alive, start_session, stop_session, write_line};

#[cfg(target_arch = "wasm32")]
pub fn run_command(line: &str) -> Result<String, String> {
    let _ = line;
    Err("the command runner is part of the desktop app".into())
}

#[cfg(target_arch = "wasm32")]
pub fn start_session() -> Result<(), String> {
    Err("the terminal session is part of the desktop app".into())
}

#[cfg(target_arch = "wasm32")]
pub fn write_line(line: &str) -> Result<(), String> {
    let _ = line;
    Err("the terminal session is part of the desktop app".into())
}

#[cfg(target_arch = "wasm32")]
pub fn poll_output() -> String {
    String::new()
}

#[cfg(target_arch = "wasm32")]
pub fn stop_session() -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn session_alive() -> bool {
    false
}

/// Collapse `\r` progress updates, then strip ANSI for the traces pane.
///
/// Carriage returns are applied first so in-line redraws win even when a
/// CSI sequence sits between the overwritten text and the `\r`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn sanitize_terminal_chunk(chunk: &str) -> String {
    let collapsed = collapse_carriage_returns(chunk);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        let bytes = strip_ansi_escapes::strip(collapsed.as_bytes());
        String::from_utf8_lossy(&bytes).into_owned()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        collapsed
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
fn sanitize_terminal_chunk(chunk: &str) -> String {
    collapse_carriage_returns(chunk)
}

fn collapse_carriage_returns(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for piece in text.split_inclusive('\n') {
        let has_nl = piece.ends_with('\n');
        let body = piece.strip_suffix('\n').unwrap_or(piece);
        let rendered = body.rsplit('\r').next().unwrap_or(body);
        out.push_str(rendered);
        if has_nl {
            out.push('\n');
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn merge_terminal_output(buf: &mut String, chunk: &str) {
    buf.push_str(chunk);
    if let Some(pos) = buf.rfind('\n') {
        let (head, tail) = buf.split_at(pos + 1);
        let collapsed = collapse_carriage_returns(tail);
        *buf = format!("{head}{collapsed}");
    } else {
        *buf = collapse_carriage_returns(buf);
    }
}

/// Soft cap before truncation; after a cut we keep about [`OUTPUT_KEEP`] bytes.
#[cfg(not(target_arch = "wasm32"))]
const OUTPUT_SOFT_LIMIT: usize = 200_000;
#[cfg(not(target_arch = "wasm32"))]
const OUTPUT_KEEP: usize = 160_000;

/// Drop old scrollback without slicing mid-character or leaving a stale mid-line.
///
/// Prefer cutting just after a newline past the keep target so the retained
/// prefix is a full line. Adjust `cursor` so it still indexes into `buf`.
#[cfg(not(target_arch = "wasm32"))]
fn truncate_terminal_output(buf: &mut String, cursor: &mut usize) {
    if buf.len() <= OUTPUT_SOFT_LIMIT {
        return;
    }
    let mut cut = buf.len().saturating_sub(OUTPUT_KEEP);
    while cut < buf.len() && !buf.is_char_boundary(cut) {
        cut += 1;
    }
    if let Some(rel) = buf[cut..].find('\n') {
        cut += rel + 1;
    }
    if cut >= buf.len() {
        cut = buf.len().saturating_sub(OUTPUT_KEEP);
        while cut < buf.len() && !buf.is_char_boundary(cut) {
            cut += 1;
        }
    }
    if cut == 0 || cut >= buf.len() {
        return;
    }
    if *cursor >= cut {
        *cursor -= cut;
    } else {
        *cursor = 0;
    }
    buf.drain(..cut);
}

#[cfg(not(target_arch = "wasm32"))]
fn output_from_cursor(buf: &str, cursor: usize) -> String {
    let mut cur = cursor.min(buf.len());
    while cur < buf.len() && !buf.is_char_boundary(cur) {
        cur += 1;
    }
    buf[cur..].to_string()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    /// The desktop session is process-global; serialize tests that touch it.
    static SESSION_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn session_runs_a_command_and_keeps_running() {
        let _lock = SESSION_TEST_LOCK.lock().unwrap();
        stop_session().ok();
        start_session().unwrap();
        assert!(session_alive());
        write_line("echo runemate-terminal").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        let mut out = String::new();
        while std::time::Instant::now() < deadline {
            out = poll_output();
            if out.contains("runemate-terminal") {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            out.contains("runemate-terminal"),
            "missing echo in {out:?}"
        );
        stop_session().unwrap();
    }

    #[test]
    fn sanitize_strips_ansi_and_collapses_carriage_returns() {
        let cleaned = sanitize_terminal_chunk("\u{1b}[32mok\u{1b}[0m\rdone\n");
        assert_eq!(cleaned, "done\n");
        let progress = sanitize_terminal_chunk("step1\rstep2\rstep3\n");
        assert_eq!(progress, "step3\n");
        assert_eq!(
            sanitize_terminal_chunk("\u{1b}[31mred\u{1b}[0m plain\n"),
            "red plain\n"
        );
    }

    #[test]
    fn pty_session_reports_a_tty() {
        let _lock = SESSION_TEST_LOCK.lock().unwrap();
        stop_session().ok();
        start_session().unwrap();
        write_line("test -t 1 && echo pty-yes || echo pty-no").unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        let mut out = String::new();
        while std::time::Instant::now() < deadline {
            out = poll_output();
            if out.contains("pty-yes") || out.contains("pty-no") {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        assert!(
            out.contains("pty-yes"),
            "expected a TTY-backed session, got {out:?}"
        );
        stop_session().unwrap();
    }

    #[test]
    fn truncate_is_utf8_safe_and_skips_stale_midline() {
        // Build a buffer where the raw keep index lands inside a multibyte char.
        let mut buf = String::new();
        let cut_target = OUTPUT_SOFT_LIMIT + 1 - OUTPUT_KEEP;
        buf.push_str(&"a".repeat(cut_target.saturating_sub(1)));
        buf.push('€'); // 3 bytes; old `buf[keep..]` would panic at cut_target
        buf.push_str("stale-mid");
        buf.push('\n');
        buf.push_str(&"b".repeat(OUTPUT_KEEP));
        buf.push_str("current-command\n");
        assert!(buf.len() > OUTPUT_SOFT_LIMIT);

        let mut cursor = buf.len() - "current-command\n".len();
        truncate_terminal_output(&mut buf, &mut cursor);
        assert!(buf.len() <= OUTPUT_SOFT_LIMIT);
        assert!(std::str::from_utf8(buf.as_bytes()).is_ok());
        // Cut after a newline: no leftover "stale-mid" without its leading context.
        assert!(!buf.starts_with("stale-mid"));
        assert!(buf.contains("current-command\n"));
        assert_eq!(output_from_cursor(&buf, cursor), "current-command\n");
    }

    #[test]
    fn cursor_isolates_current_command_output() {
        let mut buf = String::from("old output\n");
        let mut cursor = buf.len();
        merge_terminal_output(&mut buf, "$ echo hi\n");
        merge_terminal_output(&mut buf, "hi\n");
        assert_eq!(output_from_cursor(&buf, cursor), "$ echo hi\nhi\n");

        // Truncation that discards the cursor start clamps to the retained head.
        buf = "x".repeat(OUTPUT_SOFT_LIMIT + 10);
        buf.push_str("\nkeep-me\n");
        cursor = 3;
        truncate_terminal_output(&mut buf, &mut cursor);
        assert_eq!(cursor, 0);
        assert!(output_from_cursor(&buf, cursor).contains("keep-me\n"));
    }
}
