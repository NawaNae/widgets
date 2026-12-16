# 系統架構與 Rust (RS) / MVC 開發規範

本專案以 **多視窗桌面小工具套件 (Multi-Widget Desktop Suite)** 為設計基準，採用 **Tauri v2 (Rust)** 後端 + **Svelte 5 (TypeScript)** 前端，並嚴格遵守 **MVC 分層模型** 與 **Rust 安全工程規範**，方便後續擴展更多獨立工具視窗（例如時鐘、系統資源監控、便籤等）。

---

## 1. MVC 分層架構模型

專案在 Rust 後端 (`src-tauri/src/`) 與前端 (`src/lib/`) 採用對稱的 MVC 分層，依賴方向單向流動：**View → Controller → Service → Model**（禁止反向依賴或跨層耦合）。

```
src-tauri/src/
├── lib.rs                        # 應用程式啟動點、DI 狀態注入、System Tray、Command 註冊
├── models/                       # [Model] 純資料結構與領域邏輯（無 I/O、無 Tauri API）
│   ├── mod.rs
│   ├── settings.rs               # SuiteConfig, GlobalSettings, AppearanceOverrides, ResolvedAppearance
│   └── weather.rs                # CurrentWeather, HourlyPoint, DailyPoint, AqiInfo, DetectedLocation
├── services/                     # [Service] 外部 I/O、快取、持久化、OS 原生 API
│   ├── mod.rs
│   ├── config_store.rs           # settings.json 原子寫入與 v1 → v2 自動遷移
│   ├── window_effects.rs         # 唯一允許 unsafe Win32 FFI 的模組（SWCA 持久亞克力 + DWM 圓角/直角）
│   ├── cwa_client.rs             # 中央氣象署 S3 / NCDR CAP 抓取與快取（含陣風提取）
│   ├── aqi_client.rs             # 環境部 AQI 抓取與最近測站計算
│   ├── alert_matcher.rs          # 鄉鎮代碼 / 沿海 / 平地 / 山區精準警特報比對
│   ├── geolocation.rs            # IP 近似定位 → 最近臺灣鄉鎮
│   └── taiwan_geo.rs             # 22 縣市資料集、質心座標與特殊分區定義
├── controllers/                  # [Controller] 薄型 Tauri Command 協調層與跨視窗事件廣播
│   ├── mod.rs                    # AppState 定義
│   ├── settings_controller.rs    # 共用設定 / 小工具覆寫讀寫、跨視窗套用與廣播
│   ├── weather_controller.rs     # 氣象查詢與自動定位 Command
│   └── window_controller.rs      # 共用設定視窗開啟、系統匣隱藏、多視窗管理
└── widgets/                      # [Extension Registry] 小工具註冊表（預留多工具擴展）
    └── mod.rs                    # WidgetDescriptor 與 builtin_widgets()

src/
├── App.svelte                    # 依 URL Query (?view=settings-center / 預設 weather) 分派視窗角色
└── lib/
    ├── models/                   # [Model] 與 Rust camelCase 契約 1:1 對應的 TypeScript 介面與純函式
    ├── controllers/              # [Controller] Tauri IPC 呼叫封裝與事件訂閱 (ipc.ts)
    ├── styles/                   # 共用 Design Token 樣式系統 (themes.css)
    └── views/                    # [View] Svelte 5 介面元件
        ├── shared/               # 跨小工具共用元件 (WidgetHeader, AppearanceControls, WindArrow)
        ├── settings/             # 獨立「共用外觀與系統總設定」視窗 (GlobalSettingsCenter)
        └── weather/              # 天氣小工具專屬視窗與面板
```

### 各層職責邊界

| 層級 | 允許事項 | 禁止事項 |
| --- | --- | --- |
| **Model** (`models/`) | 定義 Struct / Enum、`Default`、`Serialize`/`Deserialize`、純確定性計算（如 `GlobalSettings::resolve()`） | 禁止檔案讀寫、HTTP 請求、呼叫 Tauri `WebviewWindow` |
| **Service** (`services/`) | 執行 HTTP 抓取、記憶體快取、檔案原子存取、地理運算、OS 原生視窗效果 | 禁止直接定義 `#[tauri::command]` 或處理 UI 流程邏輯 |
| **Controller** (`controllers/`) | 暴露 `#[tauri::command]`、組合多個 Service、更新 `AppState`、廣播跨視窗事件 | 禁止撰寫複雜資料解析演算法或直接呼叫底層 Win32 FFI |
| **View** (`src/lib/views/`) | 渲染 UI、處理互動、呼叫 `controllers/ipc.ts` | 禁止直接 `invoke()` 散落於元件內、禁止繞過 IPC 操作設定檔 |

---

## 2. Rust (`rs`) 開發與使用規範

1. **錯誤處理與零 Panic 原則**：
   - 商業邏輯與所有 `#[tauri::command]` **禁止**在執行期對外部資料使用 `.unwrap()` / `.expect()`（測試模組 `#[cfg(test)]` 與啟動期不可恢復的 `Client::build` 除外）。
   - 所有 Tauri Command 統一回傳 `Result<T, String>`（附帶清晰繁體中文錯誤訊息，供前端直接呈現）。
2. **`unsafe` 嚴格隔離規範**：
   - 全專案僅允許 `src-tauri/src/services/window_effects.rs` 使用 `unsafe`（呼叫 Win32 `DwmSetWindowAttribute` / `SetWindowCompositionAttribute`）。
   - 每個 `unsafe` 區塊上方**必須**附註 `// SAFETY: ...` 說明指標有效性、結構對齊與生命週期保證。
3. **非同步鎖 (`tokio::sync::RwLock`) 使用規範**：
   - 嚴禁持鎖跨越任何 `.await` 網路或檔案操作！必須在獨立區塊內完成讀寫後立即釋放 Guard（`let snapshot = state.config.read().await.clone();`）。
   - 避免在同步 Window Event 回呼中呼叫阻塞鎖，應使用 `try_read()` 並提供安全預設值。
4. **前後端序列化契約 (`serde`)**：
   - 所有跨 IPC 的 Struct 統一標註 `#[serde(rename_all = "camelCase")]`。
   - 設定 Struct 統一加上 `#[serde(default)]`，確保未來新增欄位時舊版 `settings.json` 仍可無痛載入。
   - Schema 結構大改版時，須遞增 `CURRENT_SCHEMA_VERSION` 並在 `services/config_store.rs` 提供向後相容遷移與單元測試。
5. **Windows 桌面小工具視窗效果規範**：
   - 禁止使用 Win11 預設的 `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW`（失焦時會被系統強制改為不透明）或已棄用的 `ACCENT_ENABLE_BLURBEHIND`（Win11 會造成閃爍與變黑/不透明）。
   - 統一以 `DWMSBT_DISABLE` 關閉系統自動切換，並使用 `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)` 維持失焦半透明；同步搭配 `DWMWA_WINDOW_CORNER_PREFERENCE` (`DWMWCP_ROUND` / `DWMWCP_DONOTROUND`) 並回傳 `WindowEffectState.nativeCornerRadiusPx`，讓 CSS `--radius-shell` 與系統視窗外框 1:1 貼合，杜絕毛玻璃凸角。
   - 小工具視窗預設啟用 `skipTaskbar: true`，常駐桌面與系統匣而不佔用下方工作列。
6. **程式碼品質與測試門檻**：
   - 任何涉及地理比對、設定合併/遷移、資料解析的純函式皆須附單元測試（`cargo test`）。
   - 禁止提交編譯 Warning 或未使用的 Import。

---

## 3. 共用設定與獨立覆寫模型（Multi-Widget Architecture）

設定檔 (`settings.json`, Schema v2) 分為兩層：

1. **`global: GlobalSettings`**（共用外觀與系統總設定）：
   - 包含 `theme`、`backdropMode`、`cornerStyle`、`glassOpacity`、`widgetScale`、`fontScale`、`alwaysOnTop`、`autostart`、`closeToTray`、`hideFromTaskbar`。
   - 由獨立視窗「**共用外觀與系統總設定**」（`?view=settings-center`，可從系統匣或任一小工具設定開啟）統一管理。
   - 儲存後會透過 Tauri 事件 `"suite-config-updated"` 即時廣播至所有已開啟的小工具視窗。
2. **`overrides: AppearanceOverrides`**（各小工具獨立覆寫層）：
   - 每個小工具（天氣為 `weather.overrides`，未來擴展工具為 `widgetOverrides[widgetId]`）各自保存獨立覆寫旗標 `enabled` 與可選欄位。
   - `enabled == false`：完全繼承 `global`。
   - `enabled == true`：僅覆寫有指定的欄位，其餘仍繼承 `global`，透過 `GlobalSettings::resolve(&overrides)` 決定最終 `ResolvedAppearance`。

---

## 4. 新增第二個小工具的擴展步驟

以未來新增「桌面時鐘 (`clock`)」小工具為例：

1. **註冊描述**：於 `src-tauri/src/widgets/mod.rs` 的 `builtin_widgets()` 新增 `WidgetDescriptor`（指定 `id: "clock"`、`window_label: "widget-clock"` 與預設尺寸）。
2. **開啟視窗**：在 `controllers/window_controller.rs` 新增開啟 `index.html?view=clock` 的視窗函式，設定 `skip_taskbar(cfg.global.hide_from_taskbar)` 並套用 `resolve_for_widget(&cfg, "clock")` 效果。
3. **新增 View**：於 `src/lib/views/clock/ClockWidget.svelte` 建立視窗介面，引入 `AppearanceControls.svelte` 支援獨立覆寫，並監聽 `suite-config-updated` 事件。
4. **掛載路由**：於 `src/App.svelte` 加入 `viewRole === 'clock'` 分支，並於 `src-tauri/src/lib.rs` 系統匣選單新增切換項目。
