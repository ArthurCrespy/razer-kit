use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use uuid::Uuid;

use crate::error::RazerError;

use super::profile::Profile;
use super::storage::save_profile;

fn profile_error(e: impl std::fmt::Display) -> RazerError {
    RazerError::ProfileError(e.to_string())
}

/// Write `profile` as pretty JSON to `path`.
pub fn export_profile_to(profile: &Profile, path: &Path) -> Result<(), RazerError> {
    let json = serde_json::to_string_pretty(profile).map_err(profile_error)?;
    std::fs::write(path, json).map_err(profile_error)
}

/// Read a profile file, give it a new id when `existing_ids` already holds
/// its id, and save it in the profiles directory.
pub fn import_profile_from(path: &Path, existing_ids: &[Uuid]) -> Result<Profile, RazerError> {
    let text = std::fs::read_to_string(path).map_err(profile_error)?;
    let mut profile: Profile = serde_json::from_str(&text)
        .map_err(|e| RazerError::ProfileError(format!("not a valid profile file: {e}")))?;
    if existing_ids.contains(&profile.id) {
        profile.id = Uuid::new_v4();
    }
    save_profile(&profile)?;
    Ok(profile)
}

/// File name (without extension) for a profile in an archive.
fn archive_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "profile".to_string()
    } else {
        cleaned.to_string()
    }
}

/// Write every profile as `<name>.json` in a zip archive at `path`. File
/// names are made unique with a numeric suffix.
pub fn export_all_to_zip(profiles: &[Profile], path: &Path) -> Result<(), RazerError> {
    let file = std::fs::File::create(path).map_err(profile_error)?;
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    let mut used = HashSet::new();
    for profile in profiles {
        let stem = archive_stem(&profile.name);
        let mut name = format!("{stem}.json");
        let mut n = 2;
        while !used.insert(name.to_lowercase()) {
            name = format!("{stem} ({n}).json");
            n += 1;
        }
        let json = serde_json::to_string_pretty(profile).map_err(profile_error)?;
        zip.start_file(name, options).map_err(profile_error)?;
        zip.write_all(json.as_bytes()).map_err(profile_error)?;
    }
    zip.finish().map_err(profile_error)?;
    Ok(())
}
