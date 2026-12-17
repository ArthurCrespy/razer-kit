use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use hidapi::HidApi;

use crate::database::{DeviceDatabase, DeviceType, RAZER_VENDOR_ID};
use crate::error::RazerError;

use super::device::RazerDevice;

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub product_id: u16,
    pub path: CString,
    pub name: String,
    pub device_type: DeviceType,
}

#[derive(Debug, Clone)]
pub enum DeviceEvent {
    Connected(DeviceInfo),
    Disconnected(u16),
}

pub struct DeviceManager {
    api: Arc<Mutex<HidApi>>,
    db: DeviceDatabase,
}

impl DeviceManager {
    pub fn new() -> Result<Self, RazerError> {
        let api = HidApi::new().map_err(|e| RazerError::HidError(e.to_string()))?;
        Ok(Self {
            api: Arc::new(Mutex::new(api)),
            db: DeviceDatabase::load(),
        })
    }

    pub fn with_database(db: DeviceDatabase) -> Result<Self, RazerError> {
        let api = HidApi::new().map_err(|e| RazerError::HidError(e.to_string()))?;
        Ok(Self {
            api: Arc::new(Mutex::new(api)),
            db,
        })
    }

    pub fn database(&self) -> &DeviceDatabase {
        &self.db
    }

    pub fn scan(&self) -> Result<Vec<DeviceInfo>, RazerError> {
        let mut api = self.api.lock().unwrap();
        api.refresh_devices()
            .map_err(|e| RazerError::HidError(e.to_string()))?;

        let mut seen: HashSet<(u16, CString)> = HashSet::new();
        let mut found: Vec<DeviceInfo> = Vec::new();

        // First pass: prefer entries matching the Usage-Page/Usage signature
        for info in api.device_list() {
            if info.vendor_id() != RAZER_VENDOR_ID {
                continue;
            }
            let pid = info.product_id();
            let Some(descriptor) = self.db.lookup(pid) else {
                continue;
            };
            if !is_control_interface(info, descriptor.device_type) {
                continue;
            }
            let path = info.path().to_owned();
            if !seen.insert((pid, path.clone())) {
                continue;
            }
            found.push(DeviceInfo {
                product_id: pid,
                path,
                name: descriptor.name.clone(),
                device_type: descriptor.device_type,
            });
        }

        // Second pass: interface-number fallback for devices we didn't pick up
        let already: HashSet<u16> = found.iter().map(|d| d.product_id).collect();
        for info in api.device_list() {
            if info.vendor_id() != RAZER_VENDOR_ID {
                continue;
            }
            let pid = info.product_id();
            if already.contains(&pid) {
                continue;
            }
            let Some(descriptor) = self.db.lookup(pid) else {
                continue;
            };
            if !is_fallback_interface(info, descriptor.device_type) {
                continue;
            }
            let path = info.path().to_owned();
            if !seen.insert((pid, path.clone())) {
                continue;
            }
            found.push(DeviceInfo {
                product_id: pid,
                path,
                name: descriptor.name.clone(),
                device_type: descriptor.device_type,
            });
        }

        Ok(found)
    }

    pub fn open(&self, path: &CStr) -> Result<RazerDevice, RazerError> {
        let api = self.api.lock().unwrap();
        let hid = api
            .open_path(path)
            .map_err(|e| RazerError::HidError(e.to_string()))?;
        let pid = api
            .device_list()
            .find(|d| d.path() == path)
            .map(|d| d.product_id())
            .ok_or(RazerError::DeviceNotFound)?;
        RazerDevice::initialize(hid, pid, &self.db)
    }

    pub fn open_by_pid(&self, pid: u16) -> Result<RazerDevice, RazerError> {
        let path = self
            .scan()?
            .into_iter()
            .find(|d| d.product_id == pid)
            .ok_or(RazerError::DeviceNotFound)?
            .path;
        self.open(&path)
    }

    pub fn start_polling<F>(&self, interval: Duration, mut callback: F) -> HotplugHandle
    where
        F: FnMut(DeviceEvent) + Send + 'static,
    {
        let stop = Arc::new(Mutex::new(false));
        let stop_clone = Arc::clone(&stop);
        let api = Arc::clone(&self.api);
        let db = self.db.clone();

        let handle = thread::spawn(move || {
            let mut known: HashSet<u16> = HashSet::new();
            loop {
                if *stop_clone.lock().unwrap() {
                    break;
                }

                if let Ok(mut api_guard) = api.lock() {
                    let _ = api_guard.refresh_devices();
                    let current: Vec<DeviceInfo> =
                        collect_supported(&api_guard, &db).unwrap_or_default();
                    drop(api_guard);

                    let current_pids: HashSet<u16> = current.iter().map(|d| d.product_id).collect();

                    for info in &current {
                        if !known.contains(&info.product_id) {
                            callback(DeviceEvent::Connected(info.clone()));
                        }
                    }
                    for pid in known.difference(&current_pids) {
                        callback(DeviceEvent::Disconnected(*pid));
                    }
                    known = current_pids;
                }

                thread::sleep(interval);
            }
        });

        HotplugHandle {
            stop,
            thread: Some(handle),
        }
    }
}

pub struct HotplugHandle {
    stop: Arc<Mutex<bool>>,
    thread: Option<JoinHandle<()>>,
}

impl HotplugHandle {
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        if let Ok(mut flag) = self.stop.lock() {
            *flag = true;
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for HotplugHandle {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn is_control_interface(info: &hidapi::DeviceInfo, kind: DeviceType) -> bool {
    if info.usage_page() == 0x0001 && info.usage() == 0x0002 {
        return true;
    }
    let _ = kind;
    false
}

fn is_fallback_interface(info: &hidapi::DeviceInfo, kind: DeviceType) -> bool {
    if info.usage_page() != 0 {
        return false;
    }
    match kind {
        DeviceType::Keyboard => info.interface_number() == 2,
        DeviceType::Mouse => info.interface_number() == 0,
    }
}

fn collect_supported(api: &HidApi, db: &DeviceDatabase) -> Result<Vec<DeviceInfo>, RazerError> {
    let mut seen: HashSet<(u16, CString)> = HashSet::new();
    let mut found: Vec<DeviceInfo> = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != RAZER_VENDOR_ID {
            continue;
        }
        let pid = info.product_id();
        let Some(descriptor) = db.lookup(pid) else {
            continue;
        };
        let ok = is_control_interface(info, descriptor.device_type)
            || is_fallback_interface(info, descriptor.device_type);
        if !ok {
            continue;
        }
        let path = info.path().to_owned();
        if !seen.insert((pid, path.clone())) {
            continue;
        }
        found.push(DeviceInfo {
            product_id: pid,
            path,
            name: descriptor.name.clone(),
            device_type: descriptor.device_type,
        });
    }
    Ok(found)
}
