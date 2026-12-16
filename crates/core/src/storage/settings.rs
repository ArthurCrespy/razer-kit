use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::RazerError;

use super::settings_path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Physical key arrangement shown by the UI. It decides which LEDs the custom
/// effect can reach.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLayout {
    #[default]
    Ansi,
    Iso,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub active_profile_id: Option<Uuid>,
    pub dont_ask_save_new_device: bool,
    pub theme: Theme,
    pub keyboard_layout: KeyboardLayout,
    pub show_in_menu_bar: bool,
    pub start_minimized: bool,
    pub apply_on_connect: bool,
    pub hid_log: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            active_profile_id: None,
            dont_ask_save_new_device: false,
            theme: Theme::System,
            keyboard_layout: KeyboardLayout::Ansi,
            show_in_menu_bar: true,
            start_minimized: false,
            apply_on_connect: true,
            hid_log: false,
        }
    }
}

/// Partial update of the preferences. `active_profile_id` is deliberately
/// absent: only applying or deleting a profile changes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub dont_ask_save_new_device: Option<bool>,
    pub theme: Option<Theme>,
    pub keyboard_layout: Option<KeyboardLayout>,
    pub show_in_menu_bar: Option<bool>,
    pub start_minimized: Option<bool>,
    pub apply_on_connect: Option<bool>,
    pub hid_log: Option<bool>,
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

    /// Apply the fields present in `patch`, leaving the others untouched.
    pub fn apply_patch(&mut self, patch: &SettingsPatch) {
        if let Some(v) = patch.dont_ask_save_new_device {
            self.dont_ask_save_new_device = v;
        }
        if let Some(v) = patch.theme {
            self.theme = v;
        }
        if let Some(v) = patch.keyboard_layout {
            self.keyboard_layout = v;
        }
        if let Some(v) = patch.show_in_menu_bar {
            self.show_in_menu_bar = v;
        }
        if let Some(v) = patch.start_minimized {
            self.start_minimized = v;
        }
        if let Some(v) = patch.apply_on_connect {
            self.apply_on_connect = v;
        }
        if let Some(v) = patch.hid_log {
            self.hid_log = v;
        }
    }

    /// Put every preference back to its default, keeping the active profile.
    pub fn reset_preferences(&mut self) {
        *self = Self {
            active_profile_id: self.active_profile_id,
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_file_with_only_active_profile_id_loads_with_defaults() {
        let id = Uuid::new_v4();
        let json = format!(r#"{{"active_profile_id":"{id}"}}"#);
        let s: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(s.active_profile_id, Some(id));
        assert_eq!(
            Settings {
                active_profile_id: Some(id),
                ..Settings::default()
            },
            s
        );
        assert!(s.show_in_menu_bar);
        assert!(s.apply_on_connect);
        assert!(!s.start_minimized);
        assert!(!s.hid_log);
        assert_eq!(s.theme, Theme::System);
    }

    #[test]
    fn empty_object_loads_with_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn patch_changes_only_given_fields() {
        let mut s = Settings::default();
        let patch: SettingsPatch = serde_json::from_str(
            r#"{"theme":"dark","start_minimized":true,"keyboard_layout":"iso"}"#,
        )
        .unwrap();
        s.apply_patch(&patch);
        assert_eq!(s.keyboard_layout, KeyboardLayout::Iso);
        assert_eq!(s.theme, Theme::Dark);
        assert!(s.start_minimized);
        assert!(s.show_in_menu_bar);
        assert!(s.apply_on_connect);
    }

    #[test]
    fn patch_cannot_set_active_profile_id() {
        let mut s = Settings::default();
        let patch: SettingsPatch =
            serde_json::from_str(r#"{"active_profile_id":"550e8400-e29b-41d4-a716-446655440000"}"#)
                .unwrap();
        s.apply_patch(&patch);
        assert_eq!(s.active_profile_id, None);
    }

    #[test]
    fn empty_patch_changes_nothing() {
        let mut s = Settings {
            theme: Theme::Light,
            hid_log: true,
            ..Settings::default()
        };
        let before = s.clone();
        s.apply_patch(&SettingsPatch::default());
        assert_eq!(s, before);
    }

    #[test]
    fn reset_restores_defaults_but_keeps_active_profile() {
        let id = Uuid::new_v4();
        let mut s = Settings {
            active_profile_id: Some(id),
            dont_ask_save_new_device: true,
            theme: Theme::Dark,
            keyboard_layout: KeyboardLayout::Iso,
            show_in_menu_bar: false,
            start_minimized: true,
            apply_on_connect: false,
            hid_log: true,
        };
        s.reset_preferences();
        assert_eq!(
            s,
            Settings {
                active_profile_id: Some(id),
                ..Settings::default()
            }
        );
    }
}
