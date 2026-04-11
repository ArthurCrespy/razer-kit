use crate::error::RazerError;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyCode(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAction {
    Keystroke(KeyCode),
    Shortcut(Vec<KeyCode>),
    Disable,
    LaunchApp(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMapping {
    pub source: KeyCode,
    pub action: KeyAction,
}

/// Returns `true` when macOS Accessibility permission has been granted
/// Returns `true` on non-macOS platforms
