use tauri::{AppHandle, Emitter, Manager, State};

use crate::controllers::settings_controller::SETTINGS_UPDATED_EVENT;
use crate::controllers::AppState;
use crate::models::{UpdateApplyResult, UpdateCheckResult};
use crate::services::config_store::persist_suite_config;
use crate::services::updater_service::{
    check_github_release, current_app_version, download_and_apply_update,
};

pub const UPDATE_STATUS_EVENT: &str = "suite-update-status";

#[tauri::command]
pub fn get_app_version() -> String {
    current_app_version()
}

#[tauri::command]
pub async fn get_cached_update(
    state: State<'_, AppState>,
) -> Result<Option<UpdateCheckResult>, String> {
    Ok(state.latest_update.read().await.clone())
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateCheckResult, String> {
    let (repo, include_pre) = {
        let guard = state.config.read().await;
        (
            guard.global.update.github_repo.clone(),
            guard.global.update.include_prerelease,
        )
    };

    let result = check_github_release(&state.http, &repo, include_pre).await?;

    {
        let mut cache = state.latest_update.write().await;
        *cache = Some(result.clone());
    }

    let updated_cfg = {
        let mut guard = state.config.write().await;
        guard.global.update.last_checked_at = Some(result.checked_at.clone());
        let _ = persist_suite_config(&guard);
        guard.clone()
    };

    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated_cfg);
    let _ = app.emit(UPDATE_STATUS_EVENT, &result);
    Ok(result)
}

#[tauri::command]
pub async fn download_and_install_update(
    check: UpdateCheckResult,
    require_sha256: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateApplyResult, String> {
    let res =
        download_and_apply_update(&state.http, &check, require_sha256.unwrap_or(false)).await?;
    if res.restart_required {
        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
            app_handle.exit(0);
        });
    }
    Ok(res)
}

/// Periodic background update check invoked by the scheduler in `lib.rs`.
pub async fn run_background_update_check(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (auto_check, auto_update, repo, include_pre, skipped_version) = {
        let guard = state.config.read().await;
        (
            guard.global.update.auto_check,
            guard.global.update.auto_update,
            guard.global.update.github_repo.clone(),
            guard.global.update.include_prerelease,
            guard.global.update.skipped_version.clone(),
        )
    };

    if !auto_check {
        return;
    }

    let Ok(result) = check_github_release(&state.http, &repo, include_pre).await else {
        return;
    };

    {
        let mut cache = state.latest_update.write().await;
        *cache = Some(result.clone());
    }

    let updated_cfg = {
        let mut guard = state.config.write().await;
        guard.global.update.last_checked_at = Some(result.checked_at.clone());
        let _ = persist_suite_config(&guard);
        guard.clone()
    };
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated_cfg);
    let _ = app.emit(UPDATE_STATUS_EVENT, &result);

    if !result.has_update {
        return;
    }

    if skipped_version.as_deref() == Some(result.latest_version.as_str()) {
        return;
    }

    // Automatic silent update requires a verified SHA-256 checksum for security & AV hygiene.
    if auto_update && result.sha256_verified_available {
        if let Ok(apply_res) = download_and_apply_update(&state.http, &result, true).await {
            if apply_res.restart_required {
                tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                app.exit(0);
            }
        }
    }
}
