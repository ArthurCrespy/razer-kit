//! Intercepts the keys of every keyboard and sends others in their place

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;

#[cfg(target_os = "linux")]
pub(crate) use linux::{listen, post, run};
#[cfg(target_os = "macos")]
pub(crate) use macos::{listen, post, run};
