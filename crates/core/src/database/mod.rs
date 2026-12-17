#[allow(clippy::module_inception)]
pub mod database;
pub mod descriptor;

pub use database::{DeviceDatabase, RAZER_VENDOR_ID};
pub use descriptor::{Connection, DeviceDescriptor, DeviceType, ProtocolApi};
