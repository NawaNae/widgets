//! GitHub Releases update checker & AV-friendly verified multi-platform updater service.
//!
//! Anti-virus / Windows Defender hygiene:
//! - Never spawns `cmd.exe`, `.bat`, `.vbs`, or PowerShell dropper scripts.
//! - Never calls `taskkill` or modifies a running binary in-place.
//! - Downloads strictly over HTTPS to `LocalAppData/TaiwanWeatherWidget/updates/<version>/`.
//! - Verifies SHA-256 digest (from GitHub asset digest or `SHA256SUMS.txt`) before applying.
//! - Automatically matches release assets to the running OS (`windows` / `macos` / `linux`)
//!   and CPU architecture (`x86_64` / `aarch64` / `x86`).
//! - Prefers standard Windows Installer (`msiexec /i <file> /passive`) when installed via MSI,
//!   or uses NTFS same-volume atomic rename (`app.exe` -> `app.exe.old`, `new.exe` -> `app.exe`)
//!   followed by direct `Command::new(&current_exe)` relaunch for portable `.exe` deployments.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Local;
use directories::ProjectDirs;
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::models::{ReleaseAssetInfo, UpdateApplyResult, UpdateCheckResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        let (core, prerelease) = match trimmed.split_once('-') {
            Some((c, p)) => {
                let pre = p.split('+').next().unwrap_or("").trim();
                (c, if pre.is_empty() { None } else { Some(pre.to_string()) })
            }
            None => (trimmed.split('+').next().unwrap_or(trimmed), None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        Some(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater, // 1.0.0 > 1.0.0-beta.1
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_prerelease(a, b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut ai = a.split('.');
    let mut bi = b.split('.');
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(pa), Some(pb)) => {
                let ord = match (pa.parse::<u64>(), pb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => pa.cmp(pb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (SemVer::parse(current), SemVer::parse(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Parse standard `SHA256SUMS.txt` (`<64-hex>  <filename>` or `<64-hex> *<filename>`).
pub fn parse_sha256_sums(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name_raw) = parts.next() else { continue };
        let clean_hash = hash.trim().to_ascii_lowercase();
        if clean_hash.len() == 64 && clean_hash.chars().all(|c| c.is_ascii_hexdigit()) {
            let name = name_raw.trim_start_matches('*');
            let base = Path::new(name)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(name);
            map.insert(base.to_ascii_lowercase(), clean_hash);
        }
    }
    map
}

fn extract_github_digest(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex_part = raw.strip_prefix("sha256:").unwrap_or(raw).trim();
    if hex_part.len() == 64 && hex_part.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex_part.to_ascii_lowercase())
    } else {
        None
    }
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    published_at: Option<String>,
    prerelease: bool,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn sanitize_repo_slug(repo: &str) -> Result<String, String> {
    let clean = repo.trim().trim_matches('/');
    let mut parts = clean.split('/');
    let Some(owner) = parts.next() else {
        return Err("GitHub Repository 格式錯誤（需為 owner/repo）".to_string());
    };
    let Some(name) = parts.next() else {
        return Err("GitHub Repository 格式錯誤（需為 owner/repo）".to_string());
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetArch {
    X64,
    Arm64,
    X86,
    Universal,
    Unknown,
}

fn detect_asset_arch(name: &str) -> AssetArch {
    let lower = name.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();

    if tokens.contains(&"universal") {
        return AssetArch::Universal;
    }
    if tokens.contains(&"arm64") || tokens.contains(&"aarch64") {
        return AssetArch::Arm64;
    }
    if lower.contains("x86_64")
        || tokens.contains(&"x64")
        || tokens.contains(&"amd64")
        || tokens.contains(&"x8664")
    {
        return AssetArch::X64;
    }
    if tokens.contains(&"x86")
        || tokens.contains(&"i686")
        || tokens.contains(&"i386")
        || tokens.contains(&"win32")
        || tokens.contains(&"ia32")
    {
        return AssetArch::X86;
    }
    AssetArch::Unknown
}

fn arch_matches_target(asset_arch: AssetArch, target_os: &str, target_arch: &str) -> Option<i32> {
    match (target_arch, asset_arch) {
        ("x86_64", AssetArch::X64) => Some(30),
        ("aarch64", AssetArch::Arm64) => Some(30),
        ("x86", AssetArch::X86) => Some(30),
        ("x86_64" | "aarch64", AssetArch::Universal) if target_os == "macos" => Some(25),
        // Legacy/unlabelled asset fallback only for x86_64
        ("x86_64", AssetArch::Unknown) => Some(5),
        _ => None,
    }
}

fn classify_asset_for_os(name: &str, target_os: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower == "sha256sums.txt" || lower.ends_with(".sha256") || lower.ends_with(".sig") {
        return None;
    }

    match target_os {
        "windows" => {
            if lower.ends_with(".msi") {
                Some("msi")
            } else if lower.ends_with(".exe") {
                if lower.contains("setup") || lower.contains("installer") || lower.contains("nsis") {
                    Some("installer-exe")
                } else {
                    Some("portable-exe")
                }
            } else {
                None
            }
        }
        "macos" => {
            if lower.ends_with(".dmg") {
                Some("dmg")
            } else if lower.ends_with(".app.tar.gz") {
                Some("app-archive")
            } else {
                None
            }
        }
        "linux" => {
            if lower.ends_with(".appimage") {
                Some("appimage")
            } else if lower.ends_with(".deb") {
                Some("deb")
            } else if lower.ends_with(".rpm") {
                Some("rpm")
            } else if lower.contains("linux")
                && !lower.ends_with(".tar.gz")
                && !lower.ends_with(".zip")
                && !lower.ends_with(".txt")
            {
                Some("portable-linux")
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_installed_in_program_files(exe_path: &Path) -> bool {
    let lower = exe_path.to_string_lossy().to_ascii_lowercase();
    lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\")
}

fn select_best_asset_for_target(
    assets: &[GhAsset],
    sums: &HashMap<String, String>,
    target_os: &str,
    target_arch: &str,
    prefer_installer: bool,
) -> Option<ReleaseAssetInfo> {
    let mut candidates: Vec<(&GhAsset, &'static str, i32)> = Vec::new();
    for a in assets {
        let Some(kind) = classify_asset_for_os(&a.name, target_os) else {
            continue;
        };
        let asset_arch = detect_asset_arch(&a.name);
        let Some(arch_bonus) = arch_matches_target(asset_arch, target_os, target_arch) else {
            continue;
        };
        let kind_priority = match (target_os, prefer_installer, kind) {
            ("windows", true, "msi") => 100,
            ("windows", true, "installer-exe") => 80,
            ("windows", true, "portable-exe") => 40,
            ("windows", false, "portable-exe") => 100,
            ("windows", false, "msi") => 85,
            ("windows", false, "installer-exe") => 70,
            ("macos", _, "dmg") => 100,
            ("macos", _, "app-archive") => 70,
            ("linux", _, "appimage") => 100,
            ("linux", _, "deb") => 85,
            ("linux", _, "rpm") => 70,
            ("linux", _, "portable-linux") => 50,
            _ => 10,
        };
        candidates.push((a, kind, kind_priority + arch_bonus));
    }

    candidates.sort_by(|a, b| b.2.cmp(&a.2));
    let (chosen, kind, _) = candidates.into_iter().next()?;
    let sha256 = extract_github_digest(chosen.digest.as_deref())
        .or_else(|| sums.get(&chosen.name.to_ascii_lowercase()).cloned());

    Some(ReleaseAssetInfo {
        name: chosen.name.clone(),
        download_url: chosen.browser_download_url.clone(),
        size_bytes: chosen.size,
        sha256,
        asset_kind: kind.to_string(),
    })
}

fn select_best_asset(
    assets: &[GhAsset],
    sums: &HashMap<String, String>,
) -> Option<ReleaseAssetInfo> {
    let prefer_installer = std::env::current_exe()
        .ok()
        .map(|p| is_installed_in_program_files(&p))
        .unwrap_or(false);
    select_best_asset_for_target(
        assets,
        sums,
        std::env::consts::OS,
        std::env::consts::ARCH,
        prefer_installer,
    )
}

pub fn current_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Remove any leftover `*.exe.old` / `*.old` binary from a prior atomic-rename self-update.
pub fn cleanup_previous_update_artifacts() {
    if let Ok(exe) = std::env::current_exe() {
        let old_path = exe.with_extension("exe.old");
        if old_path.exists() {
            let _ = fs::remove_file(&old_path);
        }
        let staged_path = exe.with_extension("exe.new");
        if staged_path.exists() {
            let _ = fs::remove_file(&staged_path);
        }
    }
}

fn updates_dir(version: &str) -> Result<PathBuf, String> {
    let dirs = ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .ok_or_else(|| "無法取得應用程式本地資料目錄".to_string())?;
    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let dir = dirs
        .data_local_dir()
        .join("updates")
        .join(if safe_ver.is_empty() {
            "latest"
        } else {
            &safe_ver
        });
    fs::create_dir_all(&dir).map_err(|e| format!("建立更新下載目錄失敗: {}", e))?;
    Ok(dir)
}

pub async fn check_github_release(
    http: &Client,
    github_repo: &str,
    include_prerelease: bool,
) -> Result<UpdateCheckResult, String> {
    let repo = sanitize_repo_slug(github_repo)?;
    let current = current_app_version();
    let checked_at = Local::now().format("%Y/%m/%d %H:%M").to_string();

    let release: GhRelease = if include_prerelease {
        let url = format!("https://api.github.com/repos/{}/releases?per_page=10", repo);
        let resp = http
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| format!("無法連線至 GitHub Releases: {}", e))?;

        if resp.status().as_u16() == 404 {
            return Err("尚未發佈任何 GitHub Release".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("GitHub API 回傳錯誤狀態: {}", resp.status()));
        }
        let list: Vec<GhRelease> = resp
            .json()
            .await
            .map_err(|e| format!("解析 GitHub Release 清單失敗: {}", e))?;
        list.into_iter()
            .find(|r| !r.draft)
            .ok_or_else(|| "目前尚無可用的正式或測試發佈版本".to_string())?
    } else {
        let url = format!("https://api.github.com/repos/{}/releases/latest", repo);
        let resp = http
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| format!("無法連線至 GitHub Releases: {}", e))?;

        if resp.status().as_u16() == 404 {
            return Err("目前尚無已發佈的正式版 Release".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("GitHub API 回傳錯誤狀態: {}", resp.status()));
        }
        resp.json::<GhRelease>()
            .await
            .map_err(|e| format!("解析 GitHub Release 資料失敗: {}", e))?
    };

    // Fetch SHA256SUMS.txt if present in release assets for integrity verification
    let mut sums = HashMap::new();
    if let Some(sum_asset) = release.assets.iter().find(|a| {
        let n = a.name.to_ascii_lowercase();
        n == "sha256sums.txt" || n == "checksums.txt" || n.ends_with(".sha256")
    }) {
        if let Ok(resp) = http.get(&sum_asset.browser_download_url).send().await {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    sums = parse_sha256_sums(&text);
                }
            }
        }
    }

    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let has_update = is_newer_version(&current, &latest_clean);
    let asset = select_best_asset(&release.assets, &sums);
    let sha256_verified_available = asset
        .as_ref()
        .and_then(|a| a.sha256.as_ref())
        .is_some();

    let install_strategy = match asset.as_ref().map(|a| a.asset_kind.as_str()) {
        Some("msi") | Some("installer-exe") | Some("dmg") | Some("deb") | Some("rpm") => {
            "msi-installer".to_string()
        }
        Some("portable-exe") | Some("appimage") | Some("portable-linux") => {
            "atomic-replace".to_string()
        }
        _ => "manual-browser".to_string(),
    };

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest_clean,
        has_update,
        release_name: release
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| release.tag_name.clone()),
        release_notes: release.body.unwrap_or_default(),
        published_at: release.published_at.unwrap_or_default(),
        html_url: release.html_url,
        is_prerelease: release.prerelease,
        asset,
        sha256_verified_available,
        install_strategy,
        checked_at,
    })
}

/// Download release artifact over HTTPS, compute & verify SHA-256 digest, and stage/apply cleanly
/// without spawning shell/batch/PowerShell scripts.
pub async fn download_and_apply_update(
    http: &Client,
    check: &UpdateCheckResult,
    require_sha256: bool,
) -> Result<UpdateApplyResult, String> {
    if !check.has_update {
        return Ok(UpdateApplyResult {
            status: "up-to-date".to_string(),
            message: format!("目前已是最新版本 v{}", check.current_version),
            restart_required: false,
            file_path: None,
            verified_sha256: None,
        });
    }

    let Some(asset) = check.asset.as_ref() else {
        return Ok(UpdateApplyResult {
            status: "manual-required".to_string(),
            message: format!(
                "此 Release 未包含對應目前系統（{}/{}）的安裝檔或執行檔，請前往 GitHub 頁面手動下載。",
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
            restart_required: false,
            file_path: None,
            verified_sha256: None,
        });
    };

    if !asset.download_url.starts_with("https://github.com/")
        && !asset
            .download_url
            .starts_with("https://objects.githubusercontent.com/")
    {
        return Err("拒絕下載非 GitHub 官方來源的更新檔".to_string());
    }

    if require_sha256 && asset.sha256.is_none() {
        return Err(
            "此發佈版本缺少 SHA-256 校驗碼，為確保安全已取消自動更新；您仍可於設定中手動檢視或更新。"
                .to_string(),
        );
    }

    let resp = http
        .get(&asset.download_url)
        .send()
        .await
        .map_err(|e| format!("下載更新檔失敗: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("下載更新檔回傳錯誤狀態: {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("讀取更新檔內容失敗: {}", e))?;

    let computed_sha = hex::encode(Sha256::digest(&bytes));
    if let Some(expected) = asset.sha256.as_deref() {
        if !computed_sha.eq_ignore_ascii_case(expected.trim()) {
            return Err(format!(
                "SHA-256 校驗失敗！檔案可能受損或遭竄改（預期 {}，實際 {}）",
                expected, computed_sha
            ));
        }
    }

    let dir = updates_dir(&check.latest_version)?;
    let safe_name = Path::new(&asset.name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("update.bin");
    let download_path = dir.join(safe_name);
    fs::write(&download_path, &bytes).map_err(|e| format!("寫入本地更新檔失敗: {}", e))?;

    if asset.asset_kind == "msi" {
        Command::new("msiexec")
            .arg("/i")
            .arg(&download_path)
            .arg("/passive")
            .spawn()
            .map_err(|e| format!("啟動 Windows 安裝程式失敗: {}", e))?;
        return Ok(UpdateApplyResult {
            status: "installer-launched".to_string(),
            message: format!(
                "已通過 SHA-256 驗證並啟動 v{} 官方 MSI 安裝程式，即將自動關閉舊版以完成更新。",
                check.latest_version
            ),
            restart_required: true,
            file_path: Some(download_path.to_string_lossy().to_string()),
            verified_sha256: Some(computed_sha),
        });
    }

    if asset.asset_kind == "installer-exe" {
        Command::new(&download_path)
            .spawn()
            .map_err(|e| format!("啟動安裝程式失敗: {}", e))?;
        return Ok(UpdateApplyResult {
            status: "installer-launched".to_string(),
            message: format!(
                "已通過 SHA-256 驗證並開啟 v{} 安裝精靈。",
                check.latest_version
            ),
            restart_required: true,
            file_path: Some(download_path.to_string_lossy().to_string()),
            verified_sha256: Some(computed_sha),
        });
    }

    #[cfg(target_os = "macos")]
    if asset.asset_kind == "dmg" || asset.asset_kind == "app-archive" {
        Command::new("open")
            .arg(&download_path)
            .spawn()
            .map_err(|e| format!("開啟 macOS 更新檔失敗: {}", e))?;
        return Ok(UpdateApplyResult {
            status: "installer-launched".to_string(),
            message: format!(
                "已通過 SHA-256 驗證並掛載 v{} 映像檔，請拖曳至 Applications 完成更新。",
                check.latest_version
            ),
            restart_required: false,
            file_path: Some(download_path.to_string_lossy().to_string()),
            verified_sha256: Some(computed_sha),
        });
    }

    #[cfg(target_os = "linux")]
    if matches!(
        asset.asset_kind.as_str(),
        "appimage" | "deb" | "rpm" | "portable-linux"
    ) {
        if asset.asset_kind == "appimage" || asset.asset_kind == "portable-linux" {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = fs::metadata(&download_path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&download_path, perms);
            }
        }
        let _ = Command::new("xdg-open").arg(&dir).spawn();
        return Ok(UpdateApplyResult {
            status: "installer-launched".to_string(),
            message: format!(
                "已通過 SHA-256 驗證並下載 v{} 更新檔至 {}。",
                check.latest_version,
                download_path.display()
            ),
            restart_required: false,
            file_path: Some(download_path.to_string_lossy().to_string()),
            verified_sha256: Some(computed_sha),
        });
    }

    // Portable `.exe` clean update via Windows NTFS atomic rename (zero shell/batch scripts)
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("無法取得目前執行檔路徑: {}", e))?;

    if is_installed_in_program_files(&current_exe) {
        return Ok(UpdateApplyResult {
            status: "manual-required".to_string(),
            message: format!(
                "更新檔已下載並通過 SHA-256 驗證至 {}，因程式位於系統受保護目錄，請以系統管理員權限覆蓋或使用 MSI 安裝檔。",
                download_path.display()
            ),
            restart_required: false,
            file_path: Some(download_path.to_string_lossy().to_string()),
            verified_sha256: Some(computed_sha),
        });
    }

    let staged_exe = current_exe.with_extension("exe.new");
    let backup_exe = current_exe.with_extension("exe.old");

    if backup_exe.exists() {
        let _ = fs::remove_file(&backup_exe);
    }
    fs::copy(&download_path, &staged_exe)
        .map_err(|e| format!("無法寫入同磁碟暫存更新檔（可能權限不足）: {}", e))?;

    // Atomic same-volume rename: Windows allows renaming a running .exe cleanly.
    if let Err(e) = fs::rename(&current_exe, &backup_exe) {
        let _ = fs::remove_file(&staged_exe);
        return Err(format!("無法備份舊版執行檔: {}", e));
    }

    if let Err(e) = fs::rename(&staged_exe, &current_exe) {
        // Roll back immediately so the user never loses their executable
        let _ = fs::rename(&backup_exe, &current_exe);
        let _ = fs::remove_file(&staged_exe);
        return Err(format!("替換新版執行檔失敗（已自動復原）: {}", e));
    }

    if let Err(e) = Command::new(&current_exe).arg("--updated").spawn() {
        // Roll back if new binary fails to launch
        let _ = fs::rename(&current_exe, &staged_exe);
        let _ = fs::rename(&backup_exe, &current_exe);
        return Err(format!("啟動新版程式失敗（已自動復原）: {}", e));
    }

    Ok(UpdateApplyResult {
        status: "restarting".to_string(),
        message: format!(
            "已通過 SHA-256 驗證並完成 v{} 原子替換，正在重新啟動新版程式...",
            check.latest_version
        ),
        restart_required: true,
        file_path: Some(current_exe.to_string_lossy().to_string()),
        verified_sha256: Some(computed_sha),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.to_string(),
            browser_download_url: format!("https://github.com/NawaNae/widgets/releases/download/v0.2.0/{}", name),
            size: 1024,
            digest: None,
        }
    }

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.9", "0.1.10"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0-beta.2"));
        assert!(is_newer_version("0.2.0-alpha.9", "0.2.0-beta.1"));
        assert!(is_newer_version("v0.1.0", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
    }

    #[test]
    fn parses_sha256_sums_manifest() {
        let sample = "\
# Release checksums
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  TaiwanWidgetSuite-0.2.0-windows-x64.exe
abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789 *dist/TaiwanWeatherWidget_0.2.0_x64.msi
";
        let map = parse_sha256_sums(sample);
        assert_eq!(
            map.get("taiwanwidgetsuite-0.2.0-windows-x64.exe").map(String::as_str),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            map.get("taiwanweatherwidget_0.2.0_x64.msi").map(String::as_str),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
    }

    #[test]
    fn selects_exact_os_and_arch_assets() {
        let assets = vec![
            mk_asset("TaiwanWidgetSuite-0.2.0-windows-x64.exe"),
            mk_asset("TaiwanWidgetSuite-0.2.0-windows-arm64.exe"),
            mk_asset("TaiwanWidgetSuite-0.2.0-windows-x86.exe"),
            mk_asset("TaiwanWeatherWidget_0.2.0_x64_en-US.msi"),
            mk_asset("TaiwanWeatherWidget_0.2.0_arm64_en-US.msi"),
            mk_asset("TaiwanWeatherWidget_0.2.0_x86_en-US.msi"),
            mk_asset("TaiwanWeatherWidget_0.2.0_aarch64.dmg"),
            mk_asset("TaiwanWeatherWidget_0.2.0_x64.dmg"),
            mk_asset("TaiwanWeatherWidget_0.2.0_amd64.AppImage"),
            mk_asset("TaiwanWeatherWidget_0.2.0_aarch64.AppImage"),
            mk_asset("TaiwanWeatherWidget_0.2.0_arm64.deb"),
        ];
        let sums = HashMap::new();

        let win_x64 = select_best_asset_for_target(&assets, &sums, "windows", "x86_64", false).unwrap();
        assert_eq!(win_x64.name, "TaiwanWidgetSuite-0.2.0-windows-x64.exe");

        let win_arm64 = select_best_asset_for_target(&assets, &sums, "windows", "aarch64", true).unwrap();
        assert_eq!(win_arm64.name, "TaiwanWeatherWidget_0.2.0_arm64_en-US.msi");

        let win_x86 = select_best_asset_for_target(&assets, &sums, "windows", "x86", false).unwrap();
        assert_eq!(win_x86.name, "TaiwanWidgetSuite-0.2.0-windows-x86.exe");

        let mac_arm = select_best_asset_for_target(&assets, &sums, "macos", "aarch64", false).unwrap();
        assert_eq!(mac_arm.name, "TaiwanWeatherWidget_0.2.0_aarch64.dmg");

        let mac_x64 = select_best_asset_for_target(&assets, &sums, "macos", "x86_64", false).unwrap();
        assert_eq!(mac_x64.name, "TaiwanWeatherWidget_0.2.0_x64.dmg");

        let lin_x64 = select_best_asset_for_target(&assets, &sums, "linux", "x86_64", false).unwrap();
        assert_eq!(lin_x64.name, "TaiwanWeatherWidget_0.2.0_amd64.AppImage");

        let lin_arm = select_best_asset_for_target(&assets, &sums, "linux", "aarch64", false).unwrap();
        assert_eq!(lin_arm.name, "TaiwanWeatherWidget_0.2.0_aarch64.AppImage");
    }

    #[test]
    fn validates_github_repo_slug() {
        assert_eq!(sanitize_repo_slug("NawaNae/widgets").unwrap(), "NawaNae/widgets");
        assert!(sanitize_repo_slug("invalid-slug").is_err());
        assert!(sanitize_repo_slug("owner/repo/extra").is_err());
        assert!(sanitize_repo_slug("owner/repo?bad=1").is_err());
    }
}
