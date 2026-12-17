use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::controllers::settings_controller::{
    persist_config_snapshot, resolve_for_widget, sync_all_windows_effects, SETTINGS_UPDATED_EVENT,
};
use crate::controllers::window_controller::ensure_ticker_window;
use crate::controllers::AppState;
use crate::models::{
    ChartTimeframe, MarketOverviewBundle, MarketRegion, MarketWidgetConfig, PinnedTickerWindow,
    TickerChartBundle, TickerSearchItem, WatchlistItem, WindowEffectState,
};
use crate::services::market_client::{infer_region_from_symbol, lookup_builtin_name};
use crate::services::window_effects::apply_window_effects;

#[tauri::command]
pub async fn get_market_overview(
    force_refresh: Option<bool>,
    state: State<'_, AppState>,
) -> Result<MarketOverviewBundle, String> {
    let (indices, watchlist) = {
        let cfg = state.config.read().await;
        (cfg.market.indices.clone(), cfg.market.watchlist.clone())
    };
    Ok(state
        .market
        .get_overview(&indices, &watchlist, force_refresh.unwrap_or(false))
        .await)
}

#[tauri::command]
pub async fn get_ticker_chart(
    symbol: String,
    name: Option<String>,
    region: Option<MarketRegion>,
    is_index: Option<bool>,
    timeframe: ChartTimeframe,
    force_refresh: Option<bool>,
    state: State<'_, AppState>,
) -> Result<TickerChartBundle, String> {
    let cleaned = symbol.trim().to_string();
    if cleaned.is_empty() {
        return Err("請指定股票或指數代號".to_string());
    }

    let (inferred_region, inferred_index) = infer_region_from_symbol(&cleaned);
    let resolved_name = name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| lookup_builtin_name(&cleaned).map(str::to_string))
        .unwrap_or_else(|| cleaned.clone());

    let item = WatchlistItem {
        symbol: cleaned,
        name: resolved_name,
        region: region.unwrap_or(inferred_region),
        is_index: is_index.unwrap_or(inferred_index),
    };

    state
        .market
        .get_ticker_chart(&item, timeframe, force_refresh.unwrap_or(false))
        .await
}

#[tauri::command]
pub async fn search_tickers(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<TickerSearchItem>, String> {
    Ok(state.market.search_tickers(&query).await)
}

#[tauri::command]
pub async fn save_market_config(
    market: MarketWidgetConfig,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let updated = {
        let mut guard = state.config.write().await;
        guard.market = market;
        guard.clone()
    };

    persist_config_snapshot(
        &state,
        &updated,
        &[
            "market.watchlist",
            "market.indices",
            "market.colorScheme",
            "market.pinnedTickers",
        ],
    )
    .await?;

    let mut effects = sync_all_windows_effects(&app, &updated);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);

    let label = window.label().to_string();
    if let Some(effect) = effects.remove(&label) {
        return Ok(effect);
    }
    let resolved = resolve_for_widget(&updated, &label);
    Ok(apply_window_effects(&window, &resolved, true, false))
}

#[tauri::command]
pub async fn open_ticker_window(
    symbol: String,
    name: Option<String>,
    region: Option<MarketRegion>,
    is_index: Option<bool>,
    compact: Option<bool>,
    app: AppHandle,
) -> Result<(), String> {
    let cleaned = symbol.trim().to_string();
    if cleaned.is_empty() {
        return Err("請指定有效的股票或指數代號".to_string());
    }
    let (inferred_region, inferred_index) = infer_region_from_symbol(&cleaned);
    let display_name = name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| lookup_builtin_name(&cleaned).map(str::to_string))
        .unwrap_or_else(|| cleaned.clone());

    ensure_ticker_window(
        &app,
        &cleaned,
        &display_name,
        region.unwrap_or(inferred_region),
        is_index.unwrap_or(inferred_index),
        compact.unwrap_or(false),
    )
}

#[tauri::command]
pub async fn set_ticker_window_pinned(
    ticker: PinnedTickerWindow,
    pinned: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<PinnedTickerWindow>, String> {
    let updated = {
        let mut guard = state.config.write().await;
        let sym_upper = ticker.symbol.trim().to_ascii_uppercase();
        guard
            .market
            .pinned_tickers
            .retain(|p| !p.symbol.eq_ignore_ascii_case(&sym_upper));
        if pinned {
            guard.market.pinned_tickers.push(ticker);
        }
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &["market.pinnedTickers"]).await?;
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(updated.market.pinned_tickers)
}
