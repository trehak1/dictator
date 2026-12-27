use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use ureq::Body;
use ureq::http::{Response, StatusCode};

use crate::api_key;

const API: &str = "https://api.openai.com/v1";
const MODEL: &str = "gpt-transcribe";
const BOUNDARY: &str = "dictator-3f9b6c1e8a2d4f70b5e1";

pub fn transcribe(audio: &Path) -> Result<String, String> {
    let key = api_key::find().ok_or_else(|| "chybí OpenAI API klíč".to_owned())?;
    let data = fs::read(audio).map_err(|e| format!("{}: {e}", audio.display()))?;
    let format = audio.extension().unwrap_or_default().display();
    let mut body = Vec::with_capacity(data.len() + 512);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{MODEL}\r\n\
             --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.{format}\"\r\n\
             Content-Type: audio/{format}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&data);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());

    let json = read(
        agent()
            .post(format!("{API}/audio/transcriptions"))
            .header("Authorization", &format!("Bearer {key}"))
            .content_type(format!("multipart/form-data; boundary={BOUNDARY}"))
            .send(&body[..]),
    )?;
    json["text"]
        .as_str()
        .map(|text| text.trim().to_owned())
        .ok_or_else(|| format!("neočekávaná odpověď: {json}"))
}

pub fn check_key(key: &str) -> Result<(), String> {
    read(
        agent()
            .get(format!("{API}/models/{MODEL}"))
            .header("Authorization", &format!("Bearer {key}"))
            .call(),
    )
    .map(drop)
}

fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(300)));
    #[cfg(target_os = "macos")]
    let config = config.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build(),
    );
    config.build().into()
}

fn read(response: Result<Response<Body>, ureq::Error>) -> Result<Value, String> {
    let mut response = response.map_err(|e| e.to_string())?;
    let status = response.status();
    let json: Value = response
        .body_mut()
        .read_json()
        .map_err(|e| format!("HTTP {status}: {e}"))?;
    if status.is_success() {
        Ok(json)
    } else {
        Err(error_message(status, &json))
    }
}

fn error_message(status: StatusCode, json: &Value) -> String {
    match json["error"]["message"].as_str() {
        Some(message) => format!("HTTP {status}: {message}"),
        None => format!("HTTP {status}"),
    }
}
