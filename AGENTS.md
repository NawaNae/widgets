# AGENTS.md — Taiwan Widget Suite 開發與交付規範

本專案為多視窗桌面小工具套件（臺灣鄉鎮天氣、臺灣行事曆、桌面時鐘），採用 **Tauri v2 (Rust)** + **Svelte 5 (TypeScript)**，架構細節請同步遵循 [ARCHITECTURE.md](./ARCHITECTURE.md)。

## 1. 架構與程式碼原則
- 嚴格遵守單向 MVC 分層：`View → Controller → Service → Model`。
- Rust 商業邏輯與 `#[tauri::command]` 禁止使用 `.unwrap()` / `.expect()`；所有 `unsafe` Win32 FFI 僅限於 `src-tauri/src/services/window_effects.rs` 並須附 `// SAFETY:` 註解。
- 所有跨 IPC 的 Struct 使用 `#[serde(rename_all = "camelCase")]`；設定 Struct 須附 `#[serde(default)]` 維持向下相容。
- 避免無用 import 與編譯 Warning。

## 2. 階段完成自動流程（Commit + 自動編譯 EXE）

每當完成一個明確的開發階段（功能實作、UI 調整、Bug 修復或重構）且驗證通過後，Agent 應**主動**執行以下流程：

### Step 1：驗證測試與型別檢查
1. 前端檢查與打包：
   ```powershell
   pnpm check
   pnpm build
   ```
2. Rust 單元測試（本機 Windows 環境若無 MSVC `link.exe`，優先使用 `stable-x86_64-pc-windows-gnu` 並加入 Scoop MinGW 至 `PATH`）：
   ```powershell
   $env:PATH = "C:\Users\nawanawa\scoop\apps\mingw\current\bin;$env:PATH"
   cargo +stable-x86_64-pc-windows-gnu test --manifest-path src-tauri\Cargo.toml
   ```

### Step 2：階段性 Git Commit
- 確認 `git status -s` 無誤（不提交暫存檔、敏感金鑰或 `target/` 編譯產物）。
- 使用清楚的 Conventional Commit 訊息提交該階段變更（例：`feat: add Taiwan calendar and desktop clock widgets`、`fix: refine weather widget border and layout spacing`）。
- 除非使用者明確要求，否則不自動 `git push`。

### Step 3：自動編譯最新 Release EXE
- 在 `pnpm build` 完成最新 `dist/` 後，先關閉正在執行並鎖定 `target/release/` 的舊版執行檔，再自動編譯 Release 執行檔：
  ```powershell
  Stop-Process -Name "taiwan-weather-widget" -Force -ErrorAction SilentlyContinue
  $env:PATH = "C:\Users\nawanawa\scoop\apps\mingw\current\bin;$env:PATH"
  cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path src-tauri\Cargo.toml
  ```
- 編譯完成後回報執行檔路徑與檔案大小 / 更新時間：
  - `src-tauri/target/release/taiwan-weather-widget.exe`

## 3. Git Flow、語意化版本與發佈規範

完整的分支模型、SemVer 與自動發佈細則請遵循 [GITFLOW.md](./GITFLOW.md)：

- **分支紀律**：
  - `main` 為受保護正式分支，僅接受 `release/vX.Y.Z` 或 `hotfix/vX.Y.Z` 合併；日常功能從 `develop` 切出 `feature/<scope>-<slug>`，完成驗證後合併回 `develop`。
- **版號三處同步（SemVer `MAJOR.MINOR.PATCH[-prerelease]`）**：
  - 升版時必須同步更新 `package.json`（`version`）、`src-tauri/Cargo.toml`（`version`）與 `src-tauri/tauri.conf.json`（`version`），三者須完全一致。
- **發佈 Tag 規則**：
  - 每次正式發佈於 `main` 建立 annotated tag `vX.Y.Z`（測試版使用 `vX.Y.Z-beta.1` / `vX.Y.Z-rc.1`）；推送 Tag 後將自動觸發 `.github/workflows/release.yml` 建置產物、產生 `SHA256SUMS.txt` 並發佈至 GitHub Releases。
  - 除非使用者明確指示，Agent 不主動建立發佈 Tag 或執行 `git push`。
