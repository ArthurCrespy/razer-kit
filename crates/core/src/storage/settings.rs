use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::RazerError;

use super::settings_path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile_id: Option<Uuid>,
    #[serde(default)]
    pub dont_ask_save_new_device: bool,
}

impl Settings {
    pub fn load() -> Result<Self, RazerError> {
        let path = settings_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let s =
            std::fs::read_to_string(&path).map_err(|e| RazerError::ProfileError(e.to_string()))?;
        serde_json::from_str(&s).map_err(|e| RazerError::ProfileError(e.to_string()))
    }

    pub fn save(&self) -> Result<(), RazerError> {
        let path = settings_path()?;
        let s = serde_json::to_string_pretty(self)
            .map_err(|e| RazerError::ProfileError(e.to_string()))?;
        std::fs::write(&path, s).map_err(|e| RazerError::ProfileError(e.to_string()))
    }
}
