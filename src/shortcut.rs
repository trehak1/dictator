use std::env;
use std::fs;

use gtk4::prelude::*;
use gtk4::{gio, glib};

const KEYS: &str = "org.gnome.settings-daemon.plugins.media-keys";
const BINDING: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const PATH: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dictator/";

pub fn ensure() {
    if let Err(e) = try_ensure() {
        eprintln!("dictator: Ctrl+Alt+R: {e}");
    }
}

fn try_ensure() -> Result<(), String> {
    let schemas = gio::SettingsSchemaSource::default().ok_or("no GSettings schemas")?;
    if schemas.lookup(KEYS, true).is_none() || schemas.lookup(BINDING, true).is_none() {
        return Ok(());
    }
    let marker = glib::user_config_dir().join("dictator").join("shortcut");
    let keys = gio::Settings::new(KEYS);
    let binding = gio::Settings::with_path(BINDING, PATH);
    let mut paths: Vec<String> = keys.strv("custom-keybindings").iter().map(|path| path.to_string()).collect();
    if !paths.iter().any(|path| path == PATH) {
        if marker.exists() {
            return Ok(());
        }
        paths.push(PATH.to_owned());
        keys.set_strv("custom-keybindings", paths.iter().map(String::as_str).collect::<Vec<_>>())
            .map_err(|e| e.to_string())?;
        binding.set_string("name", "Dictator").map_err(|e| e.to_string())?;
        binding.set_string("binding", "<Control><Alt>r").map_err(|e| e.to_string())?;
    }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let command = format!("{} dictate", glib::shell_quote(&exe).to_string_lossy());
    if binding.string("command") != command {
        binding.set_string("command", &command).map_err(|e| e.to_string())?;
    }
    if let Some(dir) = marker.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&marker, "").map_err(|e| e.to_string())
}
