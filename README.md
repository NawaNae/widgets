# 臺灣鄉鎮天氣小工具 (Taiwan Weather Widget)

跨平台（Windows / Linux / macOS，支援 x86_64 與 ARM64）超輕量桌面天氣小工具，採用 **Rust (Tauri v2)** + **Svelte 5** 打造，開箱即用、預設免申請 API Key。

## 核心特色

- **臺灣 368 鄉鎮預報 + 即時測站混用**：串接中央氣象署官方 AWS OpenData S3（`F-D0047` 全臺 22 縣市鄉鎮 3 天逐 3 小時預報、7 日預報與 `O-A0001`/`O-A0003` 即時觀測站），免費且免申請金鑰。
- **環境部最近 AQI 測站**：自動依鄉鎮經緯度以 Haversine 球面距離鎖定最近的環境部（原環保署）空品測站，顯示 AQI、等級、PM2.5、PM10、O₃ 與距離，點擊可開啟空品網。
- **氣象署警特報精準地理比對**：
  - 整合 NCDR 官方 CAP XML 電文與氣象署 `W-C0033` 警特報。
  - 支援 **鄉鎮代碼精準匹配**、**沿海鄉鎮／平地／山區／特定區（恆春半島、蘭嶼綠島、基隆北海岸、大臺北）範圍比對**、與 **縣市級涵蓋匹配**（例如：新竹市東區會涵蓋「新竹平地」與「新竹市」，但不會誤報僅針對「新竹市沿海鄉鎮」或「新竹山區」之特報）。
  - 命中時於小工具頂部顯示分級圖示，滑鼠懸停顯示即時摘要 Tooltip，點擊開啟預覽視窗並可跳轉氣象署官方頁面。
- **原生毛玻璃與多主題設計系統（Design Token Group）**：
  - 內建 5 組高可讀性主題：**Win 11 亞克力**、**macOS 半透明**、**Win 7 Aero 經典**、**極簡純白**、**極簡純黑**。
  - 所有色彩、字級、圓角與材質皆透過語意化 CSS Token Group 控制，支援即時調整不透明度、字體大小與介面縮放。
- **桌面常駐與跨平台系統整合**：
  - 系統匣（System Tray）常駐、左鍵切換顯示／隱藏、右鍵選單快速置頂與更新。
  - 支援 **視窗置頂 (Always on Top)** 與 **開機自動啟動 (Autostart)**。
  - 原生 OS 毛玻璃（Windows Acrylic/Blur、macOS `NSVisualEffectView` Vibrancy、Linux CSS 透明毛玻璃）。
  - 手機風格設定面板（清楚的 Switch 開關與滑桿條），選填自訂 MOENV / CWA API Key。

## 開發與建置

### 前置需求
- Node.js 20+ 與 `pnpm`
- Rust 1.77+ (`cargo`)
- Linux 需安裝 WebKitGTK (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`)

### 指令

```bash
# 安裝前端依賴
pnpm install

# 前端型別檢查與建置
pnpm check
pnpm build

# 啟動開發模式（桌面視窗）
pnpm tauri dev

# 建置最佳化 Release 執行檔與安裝包
pnpm tauri build

# 執行 Rust 單元測試（警特報精準比對 + 最近 AQI 測站）
cargo test --manifest-path src-tauri/Cargo.toml --lib

# 執行即時 API 連線整合測試
cargo test --manifest-path src-tauri/Cargo.toml --lib live_end_to_end_taiwan_apis -- --ignored --nocapture
```
