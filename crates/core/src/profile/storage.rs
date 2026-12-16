use std::fs;
use std::path::{Path, PathBuf};

use crate::error::RazerError;

use super::profile::Profile;

const APP_DIR: &str = "razer-kit";
const PROFILES_SUBDIR: &str = "profiles";
const ACTIVE_FILE: &str = "active_profile";

/// Returns `~/.config/razer-kit` on both Linux and macOS
/// `dirs::config_dir()` maps to `~/Library/Application Support` on macOS
/// so the home directory is resolved manually instead
pub fn config_dir() -> Result<PathBuf, RazerError> {
    let home = dirs::home_dir()
        .ok_or_else(|| RazerError::ProfileError("could not resolve home directory".into()))?;
    Ok(home.join(".config").join(APP_DIR))
}

pub fn profiles_dir() -> Result<PathBuf, RazerError> {
    Ok(config_dir()?.join(PROFILES_SUBDIR))
}

fn ensure_dir(path: &Path) -> Result<(), RazerError> {
    fs::create_dir_all(path).map_err(|e| RazerError::ProfileError(format!("mkdir: {e}")))
}

fn profile_path(id: &str) -> Result<PathBuf, RazerError> {
    if id.is_empty() || id.contains(['/', '\\', '\0']) {
        return Err(RazerError::ProfileError(format!(
            "invalid profile id: {id}"
        )));
    }
    Ok(profiles_dir()?.join(format!("{id}.json")))
}

pub fn save_profile(profile: &Profile) -> Result<(), RazerError> {
    let dir = profiles_dir()?;
    ensure_dir(&dir)?;
    let path = profile_path(&profile.id)?;
    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| RazerError::ProfileError(format!("serialize: {e}")))?;
    fs::write(&path, json).map_err(|e| RazerError::ProfileError(format!("write: {e}")))
}

pub fn load_profile(id: &str) -> Result<Profile, RazerError> {
    let path = profile_path(id)?;
    let bytes = fs::read(&path).map_err(|e| RazerError::ProfileError(format!("read {id}: {e}")))?;
    serde_json::from_slice(&bytes).map_err(|e| RazerError::ProfileError(format!("parse {id}: {e}")))
}

pub fn load_all_profiles() -> Result<Vec<Profile>, RazerError> {
    let dir = profiles_dir()?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let entries =
        fs::read_dir(&dir).map_err(|e| RazerError::ProfileError(format!("read_dir: {e}")))?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        match fs::read(&path).map(|b| serde_json::from_slice::<Profile>(&b)) {
            Ok(Ok(p)) => out.push(p),
            Ok(Err(e)) => log::warn!("skipping {}: parse error: {e}", path.display()),
            Err(e) => log::warn!("skipping {}: read error: {e}", path.display()),
        }
    }
    Ok(out)
}

pub fn delete_profile(id: &str) -> Result<(), RazerError> {
    let path = profile_path(id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(RazerError::ProfileError(format!("delete: {e}"))),
    }
}

fn active_file_path() -> Result<PathBuf, RazerError> {
    Ok(config_dir()?.join(ACTIVE_FILE))
}

pub fn save_active_profile_id(id: &str) -> Result<(), RazerError> {
    let dir = config_dir()?;
    ensure_dir(&dir)?;
    fs::write(active_file_path()?, id)
        .map_err(|e| RazerError::ProfileError(format!("write active: {e}")))
}

pub fn load_active_profile_id() -> Result<Option<String>, RazerError> {
    let path = active_file_path()?;
    match fs::read_to_string(&path) {
        Ok(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(RazerError::ProfileError(format!("read active: {e}"))),
    }
}

pub fn clear_active_profile_id() -> Result<(), RazerError> {
    match fs::remove_file(active_file_path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(RazerError::ProfileError(format!("clear active: {e}"))),
    }
}
