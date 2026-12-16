use serde::{Deserialize, Serialize};

/// Downloadable release asset metadata from GitHub Releases.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseAssetInfo {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    /// `"msi"` | `"installer-exe"` | `"portable-exe"`
    pub asset_kind: String,
}

/// Result of checking GitHub Releases against the currently running SemVer version.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_name: String,
    pub release_notes: String,
    pub published_at: String,
    pub html_url: String,
    pub is_prerelease: bool,
    pub asset: Option<ReleaseAssetInfo>,
    pub sha256_verified_available: bool,
    /// `"msi-installer"` | `"atomic-replace"` | `"manual-browser"`
    pub install_strategy: String,
    pub checked_at: String,
}

/// Result returned after downloading, verifying SHA-256, and staging/applying an update.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateApplyResult {
    /// `"restarting"` | `"installer-launched"` | `"up-to-date"` | `"manual-required"`
    pub status: String,
    pub message: String,
    pub restart_required: bool,
    pub file_path: Option<String>,
    pub verified_sha256: Option<String>,
}
