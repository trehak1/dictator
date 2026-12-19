use std::env;
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

use crate::paths;

/// Shell startup files that may export OPENAI_API_KEY, for apps that start without the shell's environment.
#[cfg(target_os = "linux")]
const SHELL_FILES: &[&str] = &[".bashrc"];
#[cfg(target_os = "macos")]
const SHELL_FILES: &[&str] = &[".zshrc", ".zprofile", ".bash_profile"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Saved,
    Environment,
    Shell(&'static str),
}

pub fn find() -> Option<String> {
    lookup().map(|(key, _)| key)
}

fn lookup() -> Option<(String, Source)> {
    saved()
        .map(|key| (key, Source::Saved))
        .or_else(|| {
            env::var("OPENAI_API_KEY")
                .ok()
                .filter(|key| !key.is_empty())
                .map(|key| (key, Source::Environment))
        })
        .or_else(shell)
}

/// Which key Dictator uses, for the key dialog.
pub fn describe() -> String {
    match lookup().map(|(_, source)| source) {
        Some(Source::Saved) => "Teď se používá uložený klíč.".to_owned(),
        Some(Source::Environment) => "Teď se používá klíč z proměnné OPENAI_API_KEY.".to_owned(),
        Some(Source::Shell(file)) => format!("Teď se používá klíč z ~/{file}."),
        None => "Klíč zatím chybí.".to_owned(),
    }
}

pub fn save(key: &str) -> io::Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)?;
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(key.as_bytes())
}

pub fn remove() -> io::Result<()> {
    match fs::remove_file(path()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn is_saved() -> bool {
    saved().is_some()
}

fn saved() -> Option<String> {
    fs::read_to_string(path())
        .ok()
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
}

pub fn path() -> PathBuf {
    paths::config_dir().join("openai-api-key")
}

fn shell() -> Option<(String, Source)> {
    SHELL_FILES.iter().find_map(|file| {
        fs::read_to_string(paths::home().join(file))
            .ok()
            .and_then(|script| script.lines().rev().find_map(exported_key))
            .map(|key| (key, Source::Shell(file)))
    })
}

fn exported_key(line: &str) -> Option<String> {
    let value = line
        .trim()
        .strip_prefix("export")?
        .trim_start()
        .strip_prefix("OPENAI_API_KEY=")?
        .trim();
    let unquoted = ['"', '\'']
        .iter()
        .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote))
        .unwrap_or(value);
    (!unquoted.is_empty()).then(|| unquoted.to_owned())
}

#[cfg(test)]
mod tests {
    use super::exported_key;

    #[test]
    fn reads_exported_key() {
        assert_eq!(exported_key(r#"export OPENAI_API_KEY="sk-a""#).as_deref(), Some("sk-a"));
        assert_eq!(exported_key("  export OPENAI_API_KEY='sk-b'").as_deref(), Some("sk-b"));
        assert_eq!(exported_key("export OPENAI_API_KEY=sk-c").as_deref(), Some("sk-c"));
        assert_eq!(exported_key("# export OPENAI_API_KEY=sk-d"), None);
        assert_eq!(exported_key("export OPENAI_API_KEY="), None);
        assert_eq!(exported_key("export OTHER=x"), None);
    }
}
