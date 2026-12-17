//! Launch at login, with `SMAppService` on macOS and the Tauri plugin elsewhere

#[cfg(target_os = "macos")]
pub use macos::{is_enabled, migrate, set_enabled};
#[cfg(not(target_os = "macos"))]
pub use plugin::{is_enabled, set_enabled};

#[cfg(not(target_os = "macos"))]
mod plugin {
    use tauri::AppHandle;
    use tauri_plugin_autostart::ManagerExt;

    pub fn is_enabled(app: &AppHandle) -> Result<bool, String> {
        app.autolaunch().is_enabled().map_err(|e| e.to_string())
    }

    pub fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
        let launcher = app.autolaunch();
        if enabled {
            launcher.enable()
        } else {
            launcher.disable()
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::PathBuf;

    use smappservice_rs::{AppService, ServiceStatus, ServiceType};
    use tauri::AppHandle;

    const NEEDS_APPROVAL: &str =
        "macOS blocks the launch at login: allow razer-kit in System Settings > General > Login Items";

    pub fn is_enabled(_app: &AppHandle) -> Result<bool, String> {
        Ok(login_item()?.is_enabled())
    }

    pub fn set_enabled(_app: &AppHandle, enabled: bool) -> Result<(), String> {
        let item = login_item()?;
        if enabled {
            item.enable()
        } else {
            item.disable()
        }
    }

    /// Replaces the launch agent written by version 0.1.0
    pub fn migrate() {
        if let Err(e) = login_item().and_then(|item| item.migrate()) {
            log::warn!("launch at login: could not replace the launch agent: {e}");
        }
    }

    fn login_item() -> Result<LoginItem<AppService>, String> {
        let home = dirs::home_dir().ok_or("no home directory")?;
        Ok(LoginItem {
            service: AppService::new(ServiceType::MainApp),
            legacy_agent: home.join("Library/LaunchAgents/razer-kit.plist"),
        })
    }

    trait Service {
        fn status(&self) -> ServiceStatus;
        fn register(&self) -> Result<(), String>;
        fn unregister(&self) -> Result<(), String>;
    }

    impl Service for AppService {
        fn status(&self) -> ServiceStatus {
            AppService::status(self)
        }

        fn register(&self) -> Result<(), String> {
            AppService::register(self).map_err(|e| e.to_string())
        }

        fn unregister(&self) -> Result<(), String> {
            AppService::unregister(self).map_err(|e| e.to_string())
        }
    }

    struct LoginItem<S> {
        service: S,
        legacy_agent: PathBuf,
    }

    impl<S: Service> LoginItem<S> {
        /// The launch agent counts as long as it is there, since it still launches the app
        fn is_enabled(&self) -> bool {
            self.service.status() == ServiceStatus::Enabled || self.legacy_agent.exists()
        }

        /// The launch agent is only removed once the app is registered, so that a failure does not lose the setting
        fn enable(&self) -> Result<(), String> {
            if self.service.status() != ServiceStatus::Enabled {
                let registered = self.service.register();
                if self.service.status() == ServiceStatus::RequiresApproval {
                    return Err(NEEDS_APPROVAL.into());
                }
                registered?;
            }
            self.remove_legacy_agent()
        }

        fn disable(&self) -> Result<(), String> {
            self.remove_legacy_agent()?;
            if matches!(
                self.service.status(),
                ServiceStatus::Enabled | ServiceStatus::RequiresApproval
            ) {
                self.service.unregister()?;
            }
            Ok(())
        }

        fn migrate(&self) -> Result<(), String> {
            if self.legacy_agent.exists() {
                self.enable()?;
            }
            Ok(())
        }

        fn remove_legacy_agent(&self) -> Result<(), String> {
            match std::fs::remove_file(&self.legacy_agent) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use std::cell::Cell;

        use super::*;

        struct FakeService {
            status: Cell<ServiceStatus>,
            after_register: ServiceStatus,
        }

        impl Service for FakeService {
            fn status(&self) -> ServiceStatus {
                self.status.get()
            }

            fn register(&self) -> Result<(), String> {
                self.status.set(self.after_register);
                match self.after_register {
                    ServiceStatus::Enabled => Ok(()),
                    _ => Err("refused".into()),
                }
            }

            fn unregister(&self) -> Result<(), String> {
                match self.status.replace(ServiceStatus::NotRegistered) {
                    ServiceStatus::Enabled | ServiceStatus::RequiresApproval => Ok(()),
                    _ => Err("not registered".into()),
                }
            }
        }

        fn item(after_register: ServiceStatus, legacy: bool) -> LoginItem<FakeService> {
            let legacy_agent =
                std::env::temp_dir().join(format!("razer-kit-{}.plist", uuid::Uuid::new_v4()));
            if legacy {
                std::fs::write(&legacy_agent, "").unwrap();
            }
            LoginItem {
                service: FakeService {
                    status: Cell::new(ServiceStatus::NotRegistered),
                    after_register,
                },
                legacy_agent,
            }
        }

        #[test]
        fn migration_registers_the_app_and_removes_the_agent() {
            let item = item(ServiceStatus::Enabled, true);
            item.migrate().unwrap();
            assert_eq!(item.service.status(), ServiceStatus::Enabled);
            assert!(!item.legacy_agent.exists());
        }

        #[test]
        fn migration_leaves_a_disabled_launch_at_login_alone() {
            let item = item(ServiceStatus::Enabled, false);
            item.migrate().unwrap();
            assert!(!item.is_enabled());
        }

        #[test]
        fn failed_migration_keeps_the_agent() {
            let item = item(ServiceStatus::NotFound, true);
            assert_eq!(item.migrate(), Err("refused".into()));
            assert!(item.is_enabled());
            item.disable().unwrap();
            assert!(!item.is_enabled());
        }

        #[test]
        fn enable_and_disable_can_be_repeated() {
            let item = item(ServiceStatus::Enabled, false);
            item.disable().unwrap();
            item.enable().unwrap();
            item.enable().unwrap();
            assert!(item.is_enabled());
            item.disable().unwrap();
            item.disable().unwrap();
            assert!(!item.is_enabled());
        }

        #[test]
        fn item_turned_off_in_system_settings_asks_for_approval() {
            let item = item(ServiceStatus::RequiresApproval, false);
            assert_eq!(item.enable(), Err(NEEDS_APPROVAL.into()));
            assert!(!item.is_enabled());
        }

        #[test]
        fn disable_unregisters_an_item_waiting_for_approval() {
            let item = item(ServiceStatus::RequiresApproval, false);
            let _ = item.enable();
            item.disable().unwrap();
            assert_eq!(item.service.status(), ServiceStatus::NotRegistered);
        }
    }
}
