//! League Client (LCU) API access.
//!
//! Credentials come from the client's `lockfile` (found via the running
//! LeagueClientUx.exe / LeagueClient.exe path, then common install folders). The
//! PowerShell command-line method DraftGap used is kept only as a last resort.

use reqwest::Client;
use serde_json::Value;
use tokio::sync::Mutex;

#[derive(Debug, Clone)]
pub struct LcuCreds {
    pub port: u16,
    pub password: String,
}

pub struct Lcu {
    creds: Mutex<Option<LcuCreds>>,
    client: Client,
}

fn parse_lockfile(s: &str) -> Option<LcuCreds> {
    // LeagueClient:<pid>:<port>:<password>:https
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(LcuCreds {
        port: parts[2].parse().ok()?,
        password: parts[3].to_string(),
    })
}

fn creds_from_command_line(output: &str) -> Result<LcuCreds, String> {
    let port = regex::Regex::new("--app-port=([0-9]+)")
        .unwrap()
        .captures(output)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse().ok())
        .ok_or_else(|| "找不到英雄聯盟客戶端（LeagueClientUx）".to_string())?;
    let password = regex::Regex::new("--remoting-auth-token=([a-zA-Z0-9_-]+)")
        .unwrap()
        .captures(output)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .ok_or_else(|| "找不到客戶端驗證資訊".to_string())?;
    Ok(LcuCreds { port, password })
}

#[cfg(windows)]
fn client_install_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = crate::win::process::league_client_dirs();
    for drive in ["C", "D", "E", "F"] {
        dirs.push(format!("{drive}:\\Riot Games\\League of Legends").into());
        dirs.push(format!("{drive}:\\Program Files\\Riot Games\\League of Legends").into());
        dirs.push(format!("{drive}:\\Garena\\Games\\32775").into());
    }
    dirs
}

#[cfg(not(windows))]
fn client_install_dirs() -> Vec<std::path::PathBuf> {
    vec!["/Applications/League of Legends.app/Contents/LoL".into()]
}

fn discover() -> Result<LcuCreds, String> {
    for dir in client_install_dirs() {
        if let Ok(s) = std::fs::read_to_string(dir.join("lockfile")) {
            if let Some(c) = parse_lockfile(&s) {
                return Ok(c);
            }
        }
    }
    discover_via_command_line()
}

#[cfg(windows)]
fn discover_via_command_line() -> Result<LcuCreds, String> {
    use std::os::windows::process::CommandExt;
    if !crate::win::process::is_running(&["LeagueClientUx.exe", "LeagueClient.exe"]) {
        return Err("英雄聯盟客戶端未啟動".into());
    }
    let output = std::process::Command::new("powershell")
        .arg("/C")
        .arg("Get-CimInstance -Query \"SELECT * from Win32_Process WHERE name LIKE 'LeagueClientUx.exe'\" | Select-Object -ExpandProperty CommandLine")
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("無法執行 PowerShell: {e}"))?;
    creds_from_command_line(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(windows))]
fn discover_via_command_line() -> Result<LcuCreds, String> {
    let output = std::process::Command::new("sh")
        .arg("-lc")
        .arg("ps axww -o args | grep -F 'LeagueClientUx ' | grep -v grep | head -n 1")
        .output()
        .map_err(|_| "Could not run command")?;
    creds_from_command_line(&String::from_utf8_lossy(&output.stdout))
}

impl Lcu {
    pub fn new() -> Self {
        Self {
            creds: Mutex::new(None),
            client: Client::builder()
                .danger_accept_invalid_certs(true)
                .timeout(std::time::Duration::from_secs(4))
                .build()
                .expect("http client"),
        }
    }

    pub fn http(&self) -> &Client {
        &self.client
    }

    async fn request(&self, method: reqwest::Method, path: &str) -> Result<Value, String> {
        self.request_body(method, path, None).await
    }

    pub async fn request_body(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let creds = {
            let mut guard = self.creds.lock().await;
            if guard.is_none() {
                *guard = Some(tokio::task::spawn_blocking(discover).await.map_err(|e| e.to_string())??);
            }
            guard.clone().unwrap()
        };
        let path = path.trim_start_matches('/');
        let mut req = self
            .client
            .request(method, format!("https://127.0.0.1:{}/{}", creds.port, path))
            .basic_auth("riot", Some(&creds.password));
        if let Some(b) = body {
            req = req.json(b);
        }
        let res = req.send().await;
        let res = match res {
            Ok(r) => r,
            Err(e) => {
                *self.creds.lock().await = None;
                return Err(format!("無法連線到客戶端: {e}"));
            }
        };
        let status = res.status();
        let body = res.text().await.map_err(|e| e.to_string())?;
        // 404: endpoint not found; champ-select endpoints are 403 outside champ select.
        if status == reqwest::StatusCode::NOT_FOUND
            || (path.starts_with("lol-champ-select/") && status == reqwest::StatusCode::FORBIDDEN)
        {
            return Ok(Value::Null);
        }
        if status == reqwest::StatusCode::UNAUTHORIZED {
            *self.creds.lock().await = None;
            return Err("Unauthorized".into());
        }
        if !status.is_success() {
            return Err(format!("LCU returned {status}: {body}"));
        }
        if body.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&body).map_err(|e| format!("Could not parse json: {e}"))
    }

    pub async fn get(&self, path: &str) -> Result<Value, String> {
        self.request(reqwest::Method::GET, path).await
    }

    pub async fn post(&self, path: &str) -> Result<Value, String> {
        self.request(reqwest::Method::POST, path).await
    }

    pub async fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.request_body(reqwest::Method::POST, path, Some(body)).await
    }

    pub async fn put_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.request_body(reqwest::Method::PUT, path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value, String> {
        self.request(reqwest::Method::DELETE, path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfile() {
        let c = parse_lockfile("LeagueClient:1234:59635:abcDEF_-123:https").unwrap();
        assert_eq!(c.port, 59635);
        assert_eq!(c.password, "abcDEF_-123");
    }
}
