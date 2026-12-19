use std::fs;

use objc2_foundation::NSBundle;
use objc2_service_management::SMAppService;

use crate::paths;

/// Opens Dictator at login, once: when the user removes it from the login items it stays removed.
pub fn ensure() {
    let marker = paths::config_dir().join("login-item");
    if marker.exists() || NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    if let Err(e) = unsafe { SMAppService::mainAppService().registerAndReturnError() } {
        eprintln!("dictator: login item: {}", e.localizedDescription());
        return;
    }
    if let Err(e) = fs::create_dir_all(paths::config_dir()).and_then(|()| fs::write(&marker, "")) {
        eprintln!("dictator: {}: {e}", marker.display());
    }
}
