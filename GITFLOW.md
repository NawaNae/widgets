# GITFLOW.md — Git Flow 分支策略與發佈規範

本文件定義 **Taiwan Widget Suite**（`TaiwanWeatherWidget` / `taiwan-weather-widget`，Repository: https://github.com/NawaNae/widgets ）的分支模型、語意化版本控制、提交訊息規範與 GitHub Releases 標準發佈流程。

---

## 1. Git Flow 分支策略

本專案採用標準 **Git Flow** 分支模型，確保正式版穩定可追溯，同時支援多項功能並行開發：

| 分支名稱 | 來源分支 | 合併目標 | 生命週期 | 說明與規則 |
| :--- | :--- | :--- | :--- | :--- |
| `main` | — | — | 永久（受保護） | 正式發佈分支。僅接受 `release/*` 或 `hotfix/*` 合併，**禁止直接 push**；每次合併必須建立 annotated SemVer Tag（`vX.Y.Z`）。 |
| `develop` | `main` | — | 永久 | 開發整合主幹，保存下一個發佈週期的最新整合狀態；所有 `feature/*` 合併至此。 |
| `feature/<scope>-<slug>` | `develop` | `develop` | 臨時 | 新功能或階段性改進分支（例：`feature/clock-alarm-timer`、`feature/v0.2-suite-upgrade`）。完成驗證後合併回 `develop` 並刪除。 |
| `release/vX.Y.Z` | `develop` | `main`、`develop` | 臨時 | 發佈準備分支。**僅允許**版號同步、文件/CHANGELOG 更新與最終回歸 Bug 修復，不再併入新功能。完成後合併至 `main` 並打 tag `vX.Y.Z`，同時回併 `develop`。 |
| `hotfix/vX.Y.Z` | `main` | `main`、`develop` | 臨時 | 線上緊急修復分支（修正已發佈版本的重大缺陷或安全問題）。修復後同步合併至 `main`（打 patch tag `vX.Y.Z`）與 `develop`。 |

### 分支命名範例
- 新功能：`feature/weather-collapsible-forecast`、`feature/updater-github-releases`、`feature/theme-glass-palette`
- 發佈分支：`release/v0.2.0`、`release/v1.0.0`
- 緊急修復：`hotfix/v0.2.1`

---

## 2. Semantic Versioning（語意化版本規範）

採用 **SemVer 2.0.0** 格式：`MAJOR.MINOR.PATCH[-prerelease]`（Git Tag 固定加前綴 `v`，如 `v0.2.0`）。

- **`MAJOR`（主版號）**：不相容的架構調整、IPC 協定變更或設定檔結構破壞性變更。
- **`MINOR`（副版號）**：向下相容的新功能（例如新增時鐘鬧鐘/碼表/倒數、GitHub Releases 自動更新、毛玻璃自訂配色系統、選擇性穿透等）。
- **`PATCH`（修訂版號）**：向下相容的 Bug 修復、效能最佳化、防毒誤判修正與介面細節調整。
- **Pre-release 標籤**：正式發佈前的測試版使用連字號附加識別符與遞增編號，例如：
  - `v1.2.0-beta.1`（公開測試版）
  - `v1.2.0-rc.1`（發佈候選版）
  - GitHub Actions 偵測到 Tag 含 `-` 時，會自動將該 GitHub Release 標記為 **Pre-release**。

### 版號三處強制同步清單
每次升版（包含 `release/*` 與 `hotfix/*`），以下**三處版本號必須完全一致**（不含前綴 `v`），CI 於 Tag 建置時會自動校驗，不一致將直接中止發佈：

1. `package.json` → `"version"`
2. `src-tauri/Cargo.toml` → `[package]` 區段的 `version`
3. `src-tauri/tauri.conf.json` → `"version"`

---

## 3. Conventional Commits 提交規範

所有提交訊息應遵守 `<type>(<optional-scope>): <subject>` 格式（祈使句、精簡清楚）：

| Type | 用途 | 範例 |
| :--- | :--- | :--- |
| `feat:` | 新增功能 | `feat(clock): add 12/24h toggle, alarm, stopwatch, and countdown` |
| `fix:` | 修復 Bug | `fix(window): preserve click-through state after focus change` |
| `refactor:` | 重構（不改變外部行為） | `refactor(settings): unify glass tint and palette state` |
| `perf:` | 效能改善 | `perf(weather): throttle hover-fade polling overhead` |
| `docs:` | 文件更新 | `docs: add GITFLOW guide and update README features` |
| `chore:` | 雜項、版號更新、相依套件維護 | `chore(release): bump version to 0.2.0` |
| `ci:` | CI/CD 與 GitHub Actions 變更 | `ci: add Windows release workflow with SHA256SUMS` |
| `test:` | 補充或修正單元測試 | `test(updater): verify SHA-256 checksum parsing` |

---

## 4. Release 發佈標準流程

### Step 1：建立發佈分支與同步版號
```bash
git checkout develop
git pull origin develop
git checkout -b release/v0.2.0
```
1. 同步更新三處版本號（`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`）為 `0.2.0`。
2. 視需求更新 `README.md` 或變更紀錄，提交：`chore(release): bump version to 0.2.0`。

### Step 2：發佈前測試門檻（Release Gate）
合併至 `main` 前，本機與 CI 皆須全數通過：
```powershell
pnpm install --frozen-lockfile
pnpm check
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```
（本機 Windows 若使用 Scoop MinGW GNU toolchain，改執行 `cargo +stable-x86_64-pc-windows-gnu test --manifest-path src-tauri\Cargo.toml`。）

### Step 3：合併至 `main`、建立 Annotated Tag 並回併 `develop`
```bash
# 合併至 main 並建立 annotated SemVer Tag
git checkout main
git pull origin main
git merge --no-ff release/v0.2.0 -m "chore(release): merge release/v0.2.0 into main"
git tag -a v0.2.0 -m "Release v0.2.0"

# 回併 develop，保持主幹同步
git checkout develop
git merge --no-ff release/v0.2.0 -m "chore(release): merge release/v0.2.0 back into develop"

# 刪除已完成的 release 分支
git branch -d release/v0.2.0

# 推送分支與 Tag（觸發 GitHub Actions 自動發佈）
git push origin main develop
git push origin v0.2.0
```

> **Hotfix 流程**與上述相同，差別僅在於分支從 `main` 切出（`git checkout -b hotfix/v0.2.1 main`），修復並同步三處 patch 版號後，同樣 `--no-ff` 合併回 `main`（打 annotated tag `v0.2.1`）與 `develop`。

### Step 4：GitHub Actions 自動建置與發佈
當 `v*.*.*` Tag 推送至 https://github.com/NawaNae/widgets 後，[`.github/workflows/release.yml`](./.github/workflows/release.yml) 會自動執行三階段多平台發佈管線：

1. **`verify`（版號與前端驗證）**：確認 Tag 版號與 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 完全一致，並通過 `pnpm check` 與 `pnpm build`。
2. **`build`（5 組多平台平行建置矩陣，涵蓋 7 種目標架構）**：
   - **Windows**：`windows-x64-x86`（單台 `windows-latest` 合併建置 `x64` 與 `x86`）、`windows-arm64`（`windows-11-arm`）→ 產出各架構單檔可攜 `.exe` 與 `.msi` / `-setup.exe`。
   - **macOS**：`macos`（單台 `macos-15-intel` 合併建置 `x64` 與交叉編譯 `arm64`，避開 ARM64 機池塞車且非阻斷發佈）→ 產出 `.dmg` 與 `.app.tar.gz`。（註：Apple 自 macOS 10.15 起已移除 32-bit x86 支援。）
   - **Linux**：`linux-x64`（`ubuntu-22.04`）、`linux-arm64`（`ubuntu-22.04-arm`）→ 產出 `.AppImage`、`.deb`、`.rpm` 與獨立執行檔。
3. **`publish-release`（統一雜湊校驗與發佈）**：彙整所有平台產物，產生單一標準小寫格式之 `SHA256SUMS.txt`（`<sha256>  <filename>`），自動建立 GitHub Release、附上所有產物與 Release Notes，並在版號含 `-` 時自動標記為 Pre-release。

> **重要提醒**：首次新增或修改 Workflow 後，請依 Step 3 分開執行 `git push origin main develop` 再執行 `git push origin vX.Y.Z`，確保 Tag 推送事件確實觸發 Actions。

---

## 5. 防毒友善（AV-Friendly）的更新檔設計規範

桌面程式自我更新機制極易觸發 Windows Defender 與防毒軟體的啟發式誤報（Heuristic False Positive），本專案的自動更新與發佈設計嚴格遵守以下原則：

1. **禁止使用 `.bat` / `.cmd` / PowerShell Dropper 腳本**：
   - 絕對不在執行期動態寫出批次檔或呼叫隱藏視窗的 `powershell.exe -EncodedCommand` / `cmd.exe /c` 來刪除並覆寫主程式，避免被 EDR/AV 判定為 Dropper 行為。
2. **強制 SHA-256 完整性校驗**：
   - 每次發佈必附 `SHA256SUMS.txt`；用戶端自動更新器在下載完成後，必須先以 Rust 原生 `sha2` 比對檔案雜湊值，任何不符或缺少校驗值的情況一律中止套用並移除暫存檔。
3. **優先使用標準安裝檔或 NTFS 原子更名替換**：
   - **標準安裝版本**：優先下載並交由作業系統執行官方 `.msi` 或 `-setup.exe` 安裝程式，走 Windows 正常安裝升級流程。
   - **可攜單檔版本（Portable EXE）**：利用 Windows NTFS 允許對執行中映像檔執行 `MoveFileEx` / 更名的特性，先將目前執行中的 `.exe` 更名為 `.old`（或備份檔名），再將已通過 SHA-256 驗證的新執行檔原子移入原路徑後正常重啟，並於下次啟動時安全清理舊檔——全程零腳本、零背景注入、可安全回滾。
