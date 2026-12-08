//! Copy the encrypted bundle with megacmd or the gws CLI. Credentials stay in secrets.json.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::store::data_dir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupTarget {
    Mega,
    Gws,
}

impl BackupTarget {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mega => "megacmd",
            Self::Gws => "gws",
        }
    }
}

pub fn bundle_path() -> PathBuf {
    data_dir().join("bundle.json")
}

pub fn write_bundle_file(text: &str) -> Result<PathBuf, String> {
    write_bundle_file_in(&data_dir(), text)
}

pub fn write_bundle_file_in(dir: &Path, text: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let path = dir.join("bundle.json");
    std::fs::write(&path, text).map_err(|err| err.to_string())?;
    Ok(path)
}

pub fn push_bundle(target: BackupTarget, text: &str) -> Result<String, String> {
    let path = write_bundle_file(text)?;
    match target {
        BackupTarget::Mega => mega_put(&path),
        BackupTarget::Gws => gws_put(&path),
    }
}

pub fn pull_bundle(target: BackupTarget) -> Result<String, String> {
    let path = bundle_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    match target {
        BackupTarget::Mega => mega_get(&path)?,
        BackupTarget::Gws => gws_get(&path)?,
    }
    std::fs::read_to_string(&path).map_err(|err| err.to_string())
}

fn which(name: &str) -> bool {
    Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg(name)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn mega_put(path: &Path) -> Result<String, String> {
    if !which("mega-put") {
        return Err("megacmd is not on PATH (need mega-put)".into());
    }
    let status = Command::new("mega-put")
        .args([path.to_string_lossy().as_ref(), "/RuneMate/bundle.json"])
        .status()
        .map_err(|err| err.to_string())?;
    if status.success() {
        Ok("Uploaded bundle with mega-put".into())
    } else {
        Err(format!("mega-put exited {status}"))
    }
}

fn mega_get(path: &Path) -> Result<(), String> {
    if !which("mega-get") {
        return Err("megacmd is not on PATH (need mega-get)".into());
    }
    let status = Command::new("mega-get")
        .args(["/RuneMate/bundle.json", path.to_string_lossy().as_ref()])
        .status()
        .map_err(|err| err.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("mega-get exited {status}"))
    }
}

fn gws_put(path: &Path) -> Result<String, String> {
    if !which("gws") {
        return Err("gws is not on PATH".into());
    }
    let status = Command::new("gws")
        .args([
            "drive",
            "files",
            "upload",
            path.to_string_lossy().as_ref(),
            "--parent",
            "RuneMate",
        ])
        .status()
        .map_err(|err| err.to_string())?;
    if status.success() {
        Ok("Uploaded bundle with gws".into())
    } else {
        Err(format!("gws upload exited {status}"))
    }
}

fn gws_get(path: &Path) -> Result<(), String> {
    if !which("gws") {
        return Err("gws is not on PATH".into());
    }
    let status = Command::new("gws")
        .args([
            "drive",
            "files",
            "download",
            "bundle.json",
            "--out",
            path.to_string_lossy().as_ref(),
        ])
        .status()
        .map_err(|err| err.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("gws download exited {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_bundle_round_trips_bytes() {
        let dir = std::env::temp_dir().join(format!("runemate-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = write_bundle_file_in(&dir, "{\"v\":1,\"items\":[]}").unwrap();
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "{\"v\":1,\"items\":[]}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
