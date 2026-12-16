pub mod manager;
#[allow(clippy::module_inception)]
pub mod profile;
pub mod storage;

pub use manager::ProfileManager;
pub use profile::{DeviceProfile, Profile};
pub use storage::{delete_profile, load_all_profiles, load_profile, save_profile};
