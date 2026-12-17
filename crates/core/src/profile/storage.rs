use uuid::Uuid;

use crate::error::RazerError;
use crate::storage::profiles_dir;

use super::profile::Profile;

fn profile_file(id: Uuid) -> Result<std::path::PathBuf, RazerError> {
    Ok(profiles_dir()?.join(format!("{}.json", id)))
}

pub fn save_profile(profile: &Profile) -> Result<(), RazerError> {
    let s = serde_json::to_string_pretty(profile)
        .map_err(|e| RazerError::ProfileError(e.to_string()))?;
    std::fs::write(profile_file(profile.id)?, s)
        .map_err(|e| RazerError::ProfileError(e.to_string()))?;
    Ok(())
}

pub fn load_profile(id: Uuid) -> Result<Profile, RazerError> {
    let s = std::fs::read_to_string(profile_file(id)?)
        .map_err(|e| RazerError::ProfileError(e.to_string()))?;
    serde_json::from_str(&s).map_err(|e| RazerError::ProfileError(e.to_string()))
}

pub fn load_all_profiles() -> Result<Vec<Profile>, RazerError> {
    let dir = profiles_dir()?;
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(&dir).map_err(|e| RazerError::ProfileError(e.to_string()))? {
        let entry = entry.map_err(|e| RazerError::ProfileError(e.to_string()))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let s = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("skipping {}: read error: {e}", path.display());
                continue;
            }
        };
        match serde_json::from_str::<Profile>(&s) {
            Ok(p) => out.push(p),
            Err(e) => log::warn!("skipping {}: parse error: {e}", path.display()),
        }
    }
    Ok(out)
}

/// Removes a device from every profile that holds it, on disk too
pub fn remove_device(profiles: &mut [Profile], pid: u16) -> Result<(), RazerError> {
    for profile in profiles {
        if profile.devices.remove(&pid).is_some() {
            profile.touch();
            save_profile(profile)?;
        }
    }
    Ok(())
}

pub fn delete_profile(id: Uuid) -> Result<(), RazerError> {
    let path = profile_file(id)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| RazerError::ProfileError(e.to_string()))?;
    }
    Ok(())
}
