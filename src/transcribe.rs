use std::env;
use std::fs;
use std::path::Path;
use std::time::Duration;

use gtk4::glib;

const URL: &str = "https://api.openai.com/v1/audio/transcriptions";
const MODEL: &str = "gpt-transcribe";
const BOUNDARY: &str = "dictator-3f9b6c1e8a2d4f70b5e1";

pub fn transcribe(audio: &Path) -> Result<String, String> {
    let key = api_key()?;
    let data = fs::read(audio).map_err(|e| format!("{}: {e}", audio.display()))?;
    let mut body = Vec::with_capacity(data.len() + 512);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{MODEL}\r\n\
             --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.flac\"\r\n\
             Content-Type: audio/flac\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&data);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let mut response = agent
        .post(URL)
        .header("Authorization", &format!("Bearer {key}"))
        .content_type(format!("multipart/form-data; boundary={BOUNDARY}"))
        .send(&body[..])
        .map_err(|e| e.to_string())?;
    let status = response.status();
    let json: serde_json::Value = response
        .body_mut()
        .read_json()
        .map_err(|e| format!("HTTP {status}: {e}"))?;
    if status.is_success() {
        json["text"]
            .as_str()
            .map(|text| text.trim().to_owned())
            .ok_or_else(|| format!("neočekávaná odpověď: {json}"))
    } else {
        Err(match json["error"]["message"].as_str() {
            Some(message) => format!("HTTP {status}: {message}"),
            None => format!("HTTP {status}"),
        })
    }
}

fn api_key() -> Result<String, String> {
    if let Ok(key) = env::var("OPENAI_API_KEY")
        && !key.is_empty()
    {
        return Ok(key);
    }
    fs::read_to_string(glib::home_dir().join(".bashrc"))
        .ok()
        .and_then(|bashrc| bashrc.lines().rev().find_map(exported_key))
        .ok_or_else(|| "OPENAI_API_KEY není v prostředí ani v ~/.bashrc".to_owned())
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
