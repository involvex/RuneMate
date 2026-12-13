//! Local log and secret files. Secrets are a sibling of the log and are not events.

use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::log::Log;

static DATA_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Secrets {
    pub api_key: String,
    pub sync_passphrase: String,
    pub sync_bearer: String,
    pub telegram_token: String,
}

pub fn data_dir() -> PathBuf {
    if let Some(path) = DATA_DIR_OVERRIDE.get() {
        return path.clone();
    }
    if let Ok(path) = std::env::var("RUNEMATE_HOME") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".runemate")
}

/// Point [`data_dir`] at a process-local temp home for hermetic tests.
///
/// Safe under `forbid(unsafe_code)` / edition 2024 (no `env::set_var`). Idempotent.
/// Always compiled so dependent crates (`app`) can call it from their tests.
pub fn install_test_data_dir() {
    let dir = std::env::temp_dir().join(format!("runemate-test-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = DATA_DIR_OVERRIDE.set(dir);
}

pub(crate) fn data_dir_is_overridden() -> bool {
    DATA_DIR_OVERRIDE.get().is_some()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_log() -> Result<Log, String> {
    load_log_from(&data_dir())
}

#[cfg(target_arch = "wasm32")]
pub fn load_log() -> Result<Log, String> {
    Ok(Log::bootstrap("web"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_log(log: &Log) -> Result<(), String> {
    save_log_in(&data_dir(), log)
}

#[cfg(target_arch = "wasm32")]
pub fn save_log(log: &Log) -> Result<(), String> {
    let _ = log;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_secrets() -> Secrets {
    load_secrets_from(&data_dir())
}

#[cfg(target_arch = "wasm32")]
pub fn load_secrets() -> Secrets {
    Secrets::default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_secrets(secrets: &Secrets) -> Result<(), String> {
    save_secrets_in(&data_dir(), secrets)
}

#[cfg(target_arch = "wasm32")]
pub fn save_secrets(secrets: &Secrets) -> Result<(), String> {
    let _ = secrets;
    Ok(())
}

fn new_device_id() -> String {
    let mut bytes = [0u8; 4];
    let _ = getrandom::getrandom(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn load_log_from(dir: &std::path::Path) -> Result<Log, String> {
    let path = dir.join("log.json");
    if !path.exists() {
        return Ok(Log::bootstrap(new_device_id()));
    }
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&text).map_err(|err| err.to_string())
}

pub fn save_log_in(dir: &std::path::Path, log: &Log) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let text = serde_json::to_string_pretty(log).map_err(|err| err.to_string())?;
    std::fs::write(dir.join("log.json"), text).map_err(|err| err.to_string())
}

pub fn load_secrets_from(dir: &std::path::Path) -> Secrets {
    let Ok(text) = std::fs::read_to_string(dir.join("secrets.json")) else {
        return Secrets::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_secrets_in(dir: &std::path::Path, secrets: &Secrets) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let path = dir.join("secrets.json");
    let text = serde_json::to_string_pretty(secrets).map_err(|err| err.to_string())?;
    std::fs::write(&path, text).map_err(|err| err.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_stay_out_of_the_log_file() {
        let dir = std::env::temp_dir().join(format!("runemate-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = Log::bootstrap("device");
        save_log_in(&dir, &log).unwrap();
        save_secrets_in(
            &dir,
            &Secrets {
                api_key: "sk-test-secret".into(),
                sync_passphrase: "phrase".into(),
                sync_bearer: "bearer".into(),
                telegram_token: "123:abc".into(),
            },
        )
        .unwrap();
        let raw = std::fs::read_to_string(dir.join("log.json")).unwrap();
        assert!(!raw.contains("sk-test-secret"));
        assert!(!raw.contains("123:abc"));
        assert_eq!(load_secrets_from(&dir).api_key, "sk-test-secret");
        let loaded = load_log_from(&dir).unwrap();
        assert_eq!(loaded.device_id, "device");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_dir_override_isolates_tests_from_home() {
        install_test_data_dir();
        let dir = data_dir();
        assert!(dir.to_string_lossy().contains("runemate-test-home-"));
        assert_ne!(dir, PathBuf::from(".").join(".runemate"));
    }
}
