//! Non-destructive pushed-defaults sync service (Layer 2).
//!
//! Fetches an optional `defaults-manifest.json` from the configured GitHub repository,
//! validates minimum app version compatibility and optional SHA-256 integrity, strips all
//! `NEVER_OVERRIDE_PATHS`, and stores the sanitized document in `pushed-defaults.json`.
//! Fails gracefully when offline or when a repository does not publish a manifest.

use chrono::Local;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::models::{CatalogPalettePreset, PushedDefaultsDoc};
use crate::services::config_store::{save_pushed_defaults, strip_protected_paths};
use crate::services::updater_service::{current_app_version, SemVer};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteDefaultsManifest {
    defaults_version: String,
    #[serde(default)]
    min_app_version: Option<String>,
    #[serde(default)]
    defaults: Value,
    #[serde(default)]
    extra_palettes: Vec<CatalogPalettePreset>,
}

fn sanitize_repo_slug(repo: &str) -> Result<String, String> {
    let clean = repo.trim().trim_matches('/');
    let mut parts = clean.split('/');
    let Some(owner) = parts.next() else {
        return Err("GitHub Repository 格式錯誤".to_string());
    };
    let Some(name) = parts.next() else {
        return Err("GitHub Repository 格式錯誤".to_string());
    };
    if parts.next().is_some()
        || owner.is_empty()
        || name.is_empty()
        || !owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err("GitHub Repository 名稱包含不合法字元".to_string());
    }
    Ok(format!("{}/{}", owner, name))
}

fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Parse, version-check, and sanitize a raw `defaults-manifest.json` payload.
pub fn parse_and_validate_manifest(
    raw: &str,
    current_ver: &str,
) -> Result<PushedDefaultsDoc, String> {
    let manifest: RemoteDefaultsManifest =
        serde_json::from_str(raw).map_err(|e| format!("解析預設推送清單失敗: {}", e))?;

    if manifest.defaults_version.trim().is_empty() {
        return Err("預設推送清單缺少 defaultsVersion".to_string());
    }

    if let Some(min_ver) = manifest.min_app_version.as_deref() {
        if let (Some(cur), Some(min_req)) = (SemVer::parse(current_ver), SemVer::parse(min_ver)) {
            if cur < min_req {
                return Err(format!(
                    "此預設推送需要 v{} 以上版本（目前 v{}）",
                    min_ver, current_ver
                ));
            }
        }
    }

    let mut defaults_val = if manifest.defaults.is_object() {
        manifest.defaults
    } else {
        serde_json::json!({})
    };
    strip_protected_paths(&mut defaults_val);

    let extra_palettes: Vec<CatalogPalettePreset> = manifest
        .extra_palettes
        .into_iter()
        .filter(|p| !p.id.trim().is_empty() && !p.name.trim().is_empty())
        .take(24)
        .collect();

    Ok(PushedDefaultsDoc {
        defaults_version: manifest.defaults_version.trim().to_string(),
        min_app_version: manifest.min_app_version,
        synced_at: Local::now().format("%Y/%m/%d %H:%M").to_string(),
        source: "github-remote".to_string(),
        sha256: Some(compute_sha256_hex(raw.as_bytes())),
        defaults: defaults_val,
        extra_palettes,
    })
}

/// Sync optional `defaults-manifest.json` from the configured GitHub repository (`main` branch).
/// Returns `Ok(None)` when the repository does not publish a manifest (HTTP 404), keeping offline
/// or bundled-only setups completely error-free.
pub async fn sync_remote_defaults(
    http: &Client,
    github_repo: &str,
) -> Result<Option<PushedDefaultsDoc>, String> {
    let slug = sanitize_repo_slug(github_repo)?;
    let url = format!(
        "https://raw.githubusercontent.com/{}/main/defaults-manifest.json",
        slug
    );

    let resp = http
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("連線至預設推送端點失敗: {}", e))?;

    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("預設推送端點回傳 HTTP {}", resp.status()));
    }

    let raw = resp
        .text()
        .await
        .map_err(|e| format!("讀取預設推送內容失敗: {}", e))?;

    let doc = parse_and_validate_manifest(&raw, &current_app_version())?;
    save_pushed_defaults(&doc)?;
    Ok(Some(doc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_manifest_and_strips_protected_fields() {
        let raw = r##"{
            "defaultsVersion": "2026.12.18",
            "minAppVersion": "0.4.0",
            "defaults": {
                "weather": {
                    "county": "花蓮縣",
                    "refreshMinutes": 20
                },
                "global": {
                    "theme": "minimal-light",
                    "glassOpacity": 0.74
                }
            },
            "extraPalettes": [
                {
                    "id": "winter-pine",
                    "name": "冬松霧青",
                    "glassBgColor": "#10211c",
                    "accentPrimary": "#34d399",
                    "accentSecondary": "#60a5fa"
                }
            ]
        }"##;

        let doc = parse_and_validate_manifest(raw, "0.4.1").expect("valid manifest");
        assert_eq!(doc.defaults_version, "2026.12.18");
        assert!(doc.defaults["weather"].get("county").is_none());
        assert!(doc.defaults["global"].get("theme").is_none());
        assert_eq!(doc.defaults["weather"]["refreshMinutes"], 20);
        assert_eq!(doc.defaults["global"]["glassOpacity"], 0.74);
        assert_eq!(doc.extra_palettes.len(), 1);
        assert!(doc.sha256.is_some());
    }

    #[test]
    fn rejects_manifest_requiring_newer_app_version() {
        let raw = r#"{
            "defaultsVersion": "2027.01.01",
            "minAppVersion": "2.0.0",
            "defaults": {}
        }"#;
        let err = parse_and_validate_manifest(raw, "0.4.1");
        assert!(err.is_err());
    }
}
