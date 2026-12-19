use std::env;
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

use gtk4::glib;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Saved,
    Environment,
    Bashrc,
}

pub fn find() -> Option<(String, Source)> {
    saved()
        .map(|key| (key, Source::Saved))
        .or_else(|| {
            env::var("OPENAI_API_KEY")
                .ok()
                .filter(|key| !key.is_empty())
                .map(|key| (key, Source::Environment))
        })
        .or_else(|| bashrc().map(|key| (key, Source::Bashrc)))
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

fn path() -> PathBuf {
    glib::user_config_dir().join("dictator").join("openai-api-key")
}

fn bashrc() -> Option<String> {
    fs::read_to_string(glib::home_dir().join(".bashrc"))
        .ok()
        .and_then(|bashrc| bashrc.lines().rev().find_map(exported_key))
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
