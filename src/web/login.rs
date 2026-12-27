use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aws_lc_rs::{hmac, rand};
use serde::{Deserialize, Serialize};

use crate::paths;

pub const REMEMBER: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The name and password of the web interface. The secret signs the cookies that keep browsers logged in.
#[derive(Serialize, Deserialize)]
pub struct Login {
    pub name: String,
    pub password: String,
    secret: String,
}

impl Login {
    pub fn path() -> PathBuf {
        paths::config_dir().join("web-login.json")
    }

    /// Reads the login, or makes one with a random password on the first start.
    pub fn load() -> Result<Login, String> {
        match fs::read(Login::path()) {
            Ok(json) => serde_json::from_slice(&json).map_err(|e| format!("{}: {e}", Login::path().display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let name = env::var("USER").ok().filter(|name| !name.is_empty());
                Login::save(name.as_deref().unwrap_or("dictator"), &random_password())
            }
            Err(e) => Err(format!("{}: {e}", Login::path().display())),
        }
    }

    /// Stores a new login, which logs every browser out.
    pub fn save(name: &str, password: &str) -> Result<Login, String> {
        let login = Login::new(name, password);
        serde_json::to_vec_pretty(&login)
            .map_err(io::Error::from)
            .and_then(|json| paths::write_private(&Login::path(), &json))
            .map_err(|e| format!("{}: {e}", Login::path().display()))?;
        Ok(login)
    }

    fn new(name: &str, password: &str) -> Login {
        Login {
            name: name.to_owned(),
            password: password.to_owned(),
            secret: hex(&random::<32>()),
        }
    }

    pub fn matches(&self, name: &str, password: &str) -> bool {
        let expected = hmac::sign(&self.key(), format!("{}\0{}", self.name, self.password).as_bytes());
        hmac::verify(&self.key(), format!("{name}\0{password}").as_bytes(), expected.as_ref()).is_ok()
    }

    /// A cookie value that [`Login::accepts`] until it expires or the login changes.
    pub fn session(&self) -> String {
        self.session_until((SystemTime::now() + REMEMBER).duration_since(UNIX_EPOCH).unwrap_or_default())
    }

    pub fn accepts(&self, session: &str) -> bool {
        let expires = session.split('.').next().and_then(|seconds| seconds.parse().ok());
        let Some(expires) = expires.map(Duration::from_secs) else { return false };
        let expected = hmac::sign(&self.key(), self.session_until(expires).as_bytes());
        SystemTime::now().duration_since(UNIX_EPOCH).is_ok_and(|now| now < expires)
            && hmac::verify(&self.key(), session.as_bytes(), expected.as_ref()).is_ok()
    }

    fn session_until(&self, expires: Duration) -> String {
        let expires = expires.as_secs();
        let signed = format!("{expires}\0{}\0{}", self.name, self.password);
        format!("{expires}.{}", hex(hmac::sign(&self.key(), signed.as_bytes()).as_ref()))
    }

    fn key(&self) -> hmac::Key {
        hmac::Key::new(hmac::HMAC_SHA256, self.secret.as_bytes())
    }
}

/// 80 random bits as four groups of letters and digits that are hard to mix up.
fn random_password() -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let characters: Vec<char> = random::<16>()
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
        .collect();
    characters.chunks(4).map(String::from_iter).collect::<Vec<_>>().join("-")
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    rand::fill(&mut bytes).expect("the system has no random numbers");
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_name_and_password() {
        let login = Login::new("jan", "tajne-heslo");
        assert!(login.matches("jan", "tajne-heslo"));
        assert!(!login.matches("jan", "tajne-hesl"));
        assert!(!login.matches("jana", "tajne-heslo"));
        assert!(!login.matches("", ""));
    }

    #[test]
    fn accepts_only_its_own_unexpired_sessions() {
        let mut login = Login::new("jan", "tajne-heslo");
        let session = login.session();
        assert!(login.accepts(&session));
        assert!(!login.accepts(&session.replacen('1', "2", 1)));
        assert!(!login.accepts(&login.session_until(Duration::from_secs(1))));
        assert!(!login.accepts(""));
        assert!(!Login::new("jan", "tajne-heslo").accepts(&session));
        login.password = "jine-heslo".to_owned();
        assert!(!login.accepts(&session));
    }
}
