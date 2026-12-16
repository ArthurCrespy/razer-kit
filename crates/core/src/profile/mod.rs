pub mod manager;
#[allow(clippy::module_inception)]
pub mod profile;
pub mod storage;
pub mod transfer;

pub use manager::{profile_to_apply_on_connect, ProfileManager};
pub use profile::{DeviceProfile, Profile};
pub use storage::{delete_profile, load_all_profiles, load_profile, save_profile};
