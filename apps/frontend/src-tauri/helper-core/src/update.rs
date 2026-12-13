//! Self-update helpers: release parsing, version comparison and signature checks.
//!
//! Releases are published on GitHub with three assets: `LoLHelper.exe`,
//! `LoLHelper.exe.sig` (a minisign signature made by `tauri signer sign`) and
//! `LoLHelper.zip`. The app only replaces itself with an exe whose signature
//! verifies against [`PUBLIC_KEY`].

use base64::Engine;
use serde::Serialize;
use serde_json::Value;

/// Public half of the release signing key (base64 of the minisign public key file).
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDgzMTU4MTExQkIwNzFGODQKUldTRUh3ZTdFWUVWZzQwT0JCYUFhcE1BSklMRmlNN01Mbmg4VjRKUFB4ZG9pTDhFdk5IT2tXbU0K";

pub const EXE_ASSET: &str = "LoLHelper.exe";
pub const SIG_ASSET: &str = "LoLHelper.exe.sig";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub published_at: String,
    pub exe_url: String,
    pub sig_url: String,
}

/// "v1.2.3" / "1.2.3" / "1.2" → (1, 2, 3). Pre-release suffixes ("-beta") are ignored.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>());
    let major = it.next()?.ok()?;
    let minor = it.next().unwrap_or(Ok(0)).ok()?;
    let patch = it.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Reads a GitHub "latest release" API response.
pub fn parse_release(v: &Value) -> Result<Release, String> {
    let tag = v["tag_name"].as_str().ok_or("找不到版本號")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    parse_version(&version).ok_or_else(|| format!("版本號格式不正確：{tag}"))?;
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let url = |name: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_string)
    };
    Ok(Release {
        version,
        notes: v["body"].as_str().unwrap_or("").trim().to_string(),
        published_at: v["published_at"].as_str().unwrap_or("").to_string(),
        exe_url: url(EXE_ASSET).ok_or("新版本缺少 LoLHelper.exe")?,
        sig_url: url(SIG_ASSET).ok_or("新版本缺少簽章檔")?,
    })
}

fn decode_text(b64: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("base64: {e}"))?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Checks a tauri-signer signature (base64 of the minisign .sig text) over `data`.
pub fn verify(public_key_b64: &str, signature_b64: &str, data: &[u8]) -> Result<(), String> {
    let pk = minisign_verify::PublicKey::decode(&decode_text(public_key_b64)?)
        .map_err(|e| format!("公鑰無效：{e}"))?;
    let sig = minisign_verify::Signature::decode(&decode_text(signature_b64)?)
        .map_err(|e| format!("簽章無效：{e}"))?;
    pk.verify(data, &sig, false).map_err(|_| "簽章驗證失敗，已取消更新".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../testdata/update-sample.bin");
    const SAMPLE_SIG: &str = include_str!("../testdata/update-sample.bin.sig");

    #[test]
    fn versions() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_version("1.4.0-beta.1"), Some((1, 4, 0)));
        assert_eq!(parse_version("abc"), None);
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn signature_round_trip() {
        verify(PUBLIC_KEY, SAMPLE_SIG, SAMPLE).expect("valid signature");
        let mut tampered = SAMPLE.to_vec();
        tampered[0] ^= 1;
        assert!(verify(PUBLIC_KEY, SAMPLE_SIG, &tampered).is_err());
        assert!(verify(PUBLIC_KEY, "bm9wZQ==", SAMPLE).is_err());
    }

    #[test]
    fn release_json() {
        let v = serde_json::json!({
            "tag_name": "v1.3.0",
            "body": "  修正閃現計時\n",
            "published_at": "2026-12-01T00:00:00Z",
            "assets": [
                {"name": "LoLHelper.zip", "browser_download_url": "https://x/zip"},
                {"name": "LoLHelper.exe", "browser_download_url": "https://x/exe"},
                {"name": "LoLHelper.exe.sig", "browser_download_url": "https://x/sig"}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "1.3.0");
        assert_eq!(r.notes, "修正閃現計時");
        assert_eq!(r.exe_url, "https://x/exe");
        assert_eq!(r.sig_url, "https://x/sig");
        let missing = serde_json::json!({"tag_name": "v1.3.0", "assets": []});
        assert!(parse_release(&missing).is_err());
    }
}
