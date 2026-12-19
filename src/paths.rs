use std::path::PathBuf;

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
