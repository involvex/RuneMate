//! Desktop shell session for the terminal pane. Wasm and Android stay desktop-only.

#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::process::{Child, Command, Stdio};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
struct Session {
    child: Child,
    output: String,
}

#[cfg(not(target_arch = "wasm32"))]
static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
fn slot() -> &'static Mutex<Option<Session>> {
    SESSION.get_or_init(|| Mutex::new(None))
}

/// One-shot helper kept for tests and callers that only need a short command.
#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(target_arch = "wasm32")]
pub fn run_command(line: &str) -> Result<String, String> {
    let _ = line;
    Err("the command runner is part of the desktop app".into())
}

#[cfg(not(target_arch = "wasm32"))]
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
    });
    drop(guard);
    std::thread::spawn(move || pump(stdout));
    std::thread::spawn(move || pump(stderr));
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn start_session() -> Result<(), String> {
    Err("the terminal session is part of the desktop app".into())
}

#[cfg(not(target_arch = "wasm32"))]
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
    session.output.push_str(&format!("$ {line}\n"));
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn write_line(line: &str) -> Result<(), String> {
    let _ = line;
    Err("the terminal session is part of the desktop app".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn poll_output() -> String {
    let Ok(guard) = slot().lock() else {
        return String::new();
    };
    guard
        .as_ref()
        .map(|session| session.output.clone())
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub fn poll_output() -> String {
    String::new()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn append_output(chunk: &str) {
    if let Ok(mut guard) = slot().lock() {
        if let Some(session) = guard.as_mut() {
            session.output.push_str(chunk);
            if session.output.len() > 200_000 {
                let keep = session.output.len() - 160_000;
                session.output = session.output[keep..].to_string();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn stop_session() -> Result<(), String> {
    let mut guard = slot().lock().map_err(|_| "terminal lock poisoned")?;
    if let Some(mut session) = guard.take() {
        let _ = session.child.kill();
        let _ = session.child.wait();
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn stop_session() -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn session_alive() -> bool {
    let Ok(mut guard) = slot().lock() else {
        return false;
    };
    match guard.as_mut() {
        Some(session) => matches!(session.child.try_wait(), Ok(None)),
        None => false,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn session_alive() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn shell_process() -> Command {
    if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/Q", "/K"]);
        cmd
    } else {
        let mut cmd = Command::new("sh");
        cmd.arg("-i");
        cmd
    }
}

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn session_runs_a_command_and_keeps_running() {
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
}
