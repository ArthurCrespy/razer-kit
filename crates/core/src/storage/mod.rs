pub mod devices;
pub mod settings;

use std::path::PathBuf;

use crate::error::RazerError;

pub fn config_dir() -> Result<PathBuf, RazerError> {
    let home = dirs::home_dir().ok_or_else(|| RazerError::ProfileError("no home dir".into()))?;
    let dir = home.join(".config").join("razer-kit");
    std::fs::create_dir_all(&dir).map_err(|e| RazerError::ProfileError(e.to_string()))?;
    Ok(dir)
}

pub fn profiles_dir() -> Result<PathBuf, RazerError> {
    let dir = config_dir()?.join("profiles");
    std::fs::create_dir_all(&dir).map_err(|e| RazerError::ProfileError(e.to_string()))?;
    Ok(dir)
}

pub fn settings_path() -> Result<PathBuf, RazerError> {
    Ok(config_dir()?.join("settings.json"))
}

pub fn devices_path() -> Result<PathBuf, RazerError> {
    Ok(config_dir()?.join("devices.json"))
}
