//! One-shot command runner for the desktop terminal pane. Output is capped.

#[cfg(not(target_arch = "wasm32"))]
pub fn run_command(line: &str) -> Result<String, String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("enter a command".into());
    }
    if line.len() > 2_000 {
        return Err("command is too long".into());
    }
    let mut child = shell(line)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    let mut stdout = child.stdout.take().ok_or("stdout missing")?;
    let mut stderr = child.stderr.take().ok_or("stderr missing")?;
    let out_thread = std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let err_thread = std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|err| err.to_string())? {
            break status;
        }
        if started.elapsed() > std::time::Duration::from_secs(8) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("command timed out after 8 seconds".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let out = out_thread.join().unwrap_or_default();
    let err = err_thread.join().unwrap_or_default();
    let mut text = String::from_utf8_lossy(&out).into_owned();
    let err_text = String::from_utf8_lossy(&err);
    if !err_text.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err_text);
    }
    if text.len() > 20_000 {
        text.truncate(20_000);
        text.push_str("\n… truncated");
    }
    if text.trim().is_empty() {
        text = if status.success() {
            "(no output)".into()
        } else {
            format!("exited {status}")
        };
    }
    Ok(text)
}

#[cfg(not(target_arch = "wasm32"))]
fn shell(line: &str) -> std::process::Command {
    if cfg!(windows) {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", line]);
        cmd
    } else {
        let mut cmd = std::process::Command::new("sh");
        cmd.args(["-c", line]);
        cmd
    }
}

#[cfg(target_arch = "wasm32")]
pub fn run_command(line: &str) -> Result<String, String> {
    let _ = line;
    Err("the command runner is part of the desktop app".into())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn echoes_a_short_command() {
        let text = run_command("printf 'rune-mate'").unwrap();
        assert!(text.contains("rune-mate"));
    }
}
