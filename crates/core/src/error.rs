use thiserror::Error;

#[derive(Debug, Error)]
pub enum RazerError {
    #[error("HID error: {0}")]
    HidError(String),
    #[error("device not found")]
    DeviceNotFound,
    #[error("device busy")]
    DeviceBusy,
    #[error("command failed")]
    CommandFailed,
    #[error("command timeout")]
    CommandTimeout,
    #[error("unsupported command")]
    UnsupportedCommand,
    #[error("CRC mismatch")]
    CrcMismatch,
    #[error("invalid response")]
    InvalidResponse,
    #[error("profile error: {0}")]
    ProfileError(String),
    #[error("key remap error: {0}")]
    RemapError(String),
}
