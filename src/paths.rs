use std::fs::{DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Writes a file that only the user can read.
pub fn write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(content)
}

#[cfg(target_os = "linux")]
pub fn home() -> PathBuf {
    gtk4::glib::home_dir()
}

#[cfg(target_os = "linux")]
pub fn data_dir() -> PathBuf {
    gtk4::glib::user_data_dir().join("dictator")
}

#[cfg(target_os = "linux")]
pub fn config_dir() -> PathBuf {
    gtk4::glib::user_config_dir().join("dictator")
}

#[cfg(target_os = "macos")]
pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

#[cfg(target_os = "macos")]
pub fn data_dir() -> PathBuf {
    home().join("Library/Application Support/Dictator")
}

#[cfg(target_os = "macos")]
pub fn config_dir() -> PathBuf {
    data_dir()
}
