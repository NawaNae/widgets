<script lang="ts">
  import { onMount } from 'svelte';
  import {
    applyWindowAppearance,
    checkForUpdates,
    closeCurrentWindow,
    createCoalescedSaver,
    downloadAndInstallUpdate,
    exportUserSettings,
    getAppVersion,
    getCachedUpdate,
    getConfigStorageStatus,
    getSuiteConfig,
    getVisibleWidgets,
    handleDragRegionMouseDown,
    importUserSettings,
    isTauriRuntime,
    listWidgets,
    listenSuiteEvents,
    openConfigFolder,
    openExternalUrl,
    resetSettingsSection,
    restoreConfigBackup,
    saveGlobalSettings,
    setClockClickThrough,
    setWidgetVisible,
    syncPushedDefaultsNow,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    DEFAULT_SUITE_CONFIG,
    DEFAULT_UPDATE_SETTINGS,
    resolveAppearance,
    type ConfigStorageStatus,
    type GlobalSettings,
    type ImportSettingsMode,
    type ResetSettingsSection,
    type SuiteConfig,
    type UpdateSettings,
    type WidgetDescriptor,
    type WindowEffectState,
  } from '../../models/settings';
  import { formatBytes, type UpdateCheckResult } from '../../models/updater';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  type SettingsTab = 'appearance' | 'widgets' | 'updates';

  const CHECK_INTERVAL_OPTIONS = [
    { hours: 6, label: '每 6 小時' },
    { hours: 12, label: '每 12 小時' },
    { hours: 24, label: '每天 (24h)' },
    { hours: 72, label: '每 3 天' },
    { hours: 168, label: '每週' },
  ];

  let activeTab = $state<SettingsTab>('appearance');
  let config = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let widgets = $state<WidgetDescriptor[]>([]);
  let visibleIds = $state<string[]>([]);
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  // Updater & Layered Storage states
  let appVersion = $state<string>('0.0.0');
  let updateResult = $state<UpdateCheckResult | null>(null);
  let checkingUpdate = $state<boolean>(false);
  let installingUpdate = $state<boolean>(false);
  let updateApplyMsg = $state<string | null>(null);
  let updateError = $state<string | null>(null);
  let repoInput = $state<string>(DEFAULT_UPDATE_SETTINGS.githubRepo);

  let storageStatus = $state<ConfigStorageStatus | null>(null);
  let syncingDefaults = $state<boolean>(false);
  let exportIncludeApiKeys = $state<boolean>(false);
  let importMode = $state<ImportSettingsMode>('all');
  let importFileInput = $state<HTMLInputElement | null>(null);
  let storageMsg = $state<string | null>(null);
  let storageErr = $state<string | null>(null);
  let pendingResetSection = $state<ResetSettingsSection | null>(null);

  const inBrowserPreview = !isTauriRuntime();

  const rootStyle = $derived(
    buildAppearanceRootStyle(resolveAppearance(config.global), effectState, {
      minGlassOpacity: 0.88,
      forceFontScale: 1,
    }),
  );

  const updateSettings = $derived<UpdateSettings>({
    ...DEFAULT_UPDATE_SETTINGS,
    ...(config.global.update ?? {}),
  });

  const globalSaver = createCoalescedSaver(
    saveGlobalSettings,
    (st) => {
      effectState = st;
    },
    110,
  );

  async function refreshVisible() {
    visibleIds = await getVisibleWidgets();
  }

  function updateGlobal(patch: Partial<GlobalSettings>, immediate = false) {
    const nextGlobal: GlobalSettings = { ...config.global, ...patch };
    config = { ...config, global: nextGlobal };
    globalSaver.schedule(nextGlobal, immediate);
  }

  async function updateUpdatePolicy(patch: Partial<UpdateSettings>) {
    const nextUpdate: UpdateSettings = {
      ...updateSettings,
      ...patch,
    };
    await updateGlobal({ update: nextUpdate });
  }

  async function commitRepoInput() {
    const cleaned = repoInput.trim() || DEFAULT_UPDATE_SETTINGS.githubRepo;
    repoInput = cleaned;
    if (cleaned !== updateSettings.githubRepo) {
      await updateUpdatePolicy({ githubRepo: cleaned });
    }
  }

  async function handleSetWidgetVisible(widgetId: string, enabled: boolean) {
    visibleIds = await setWidgetVisible(widgetId, enabled);
  }

  async function handleDisableClockClickThrough() {
    await setClockClickThrough(false);
    config = { ...config, clock: { ...config.clock, clickThrough: false } };
  }

  async function handleCheckUpdates() {
    if (checkingUpdate) return;
    await commitRepoInput();
    checkingUpdate = true;
    updateError = null;
    updateApplyMsg = null;
    try {
      const res = await checkForUpdates();
      updateResult = res;
      config = {
        ...config,
        global: {
          ...config.global,
          update: {
            ...updateSettings,
            lastCheckedAt: res.checkedAt,
          },
        },
      };
    } catch (err) {
      updateError = err instanceof Error ? err.message : String(err);
    } finally {
      checkingUpdate = false;
    }
  }

  async function handleDownloadAndInstall() {
    if (!updateResult || installingUpdate) return;
    installingUpdate = true;
    updateError = null;
    updateApplyMsg = '正在從 GitHub Releases 下載並驗證更新檔，請稍候...';
    try {
      const res = await downloadAndInstallUpdate(updateResult, false);
      updateApplyMsg = res.message;
    } catch (err) {
      updateApplyMsg = null;
      updateError = err instanceof Error ? err.message : String(err);
    } finally {
      installingUpdate = false;
    }
  }

  async function refreshStorageStatus() {
    try {
      storageStatus = await getConfigStorageStatus();
    } catch {
      // Ignore storage diagnostics errors in preview
    }
  }

  async function handleSyncPushedDefaults() {
    if (syncingDefaults) return;
    syncingDefaults = true;
    storageErr = null;
    storageMsg = null;
    try {
      await commitRepoInput();
      storageStatus = await syncPushedDefaultsNow();
      config = await getSuiteConfig();
      storageMsg = `已檢查並同步非破壞性預設推送（版本：${storageStatus.defaultsPushVersion}），個人設定未受影響。`;
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    } finally {
      syncingDefaults = false;
    }
  }

  async function handleExportSettings() {
    storageErr = null;
    storageMsg = null;
    try {
      const json = await exportUserSettings(exportIncludeApiKeys);
      const stamp = new Date().toISOString().slice(0, 10);
      const blob = new Blob([json], { type: 'application/json;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `taiwan-widget-settings-${stamp}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
      storageMsg = exportIncludeApiKeys
        ? '已匯出完整使用者設定檔（含 API 金鑰，請妥善保管）。'
        : '已匯出使用者設定檔（已自動排除敏感 API 金鑰）。';
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleImportFileSelected(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    storageErr = null;
    storageMsg = null;
    try {
      const raw = await file.text();
      config = await importUserSettings(raw, importMode);
      await refreshStorageStatus();
      storageMsg =
        importMode === 'appearance-only'
          ? '已套用匯入檔的外觀配色（原氣象區、提醒、鬧鐘與金鑰已完整保留，並自動建立安全備份）。'
          : '已匯入設定檔並自動建立匯入前安全備份。';
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleResetSection(section: ResetSettingsSection) {
    if (pendingResetSection !== section) {
      pendingResetSection = section;
      return;
    }
    pendingResetSection = null;
    storageErr = null;
    storageMsg = null;
    try {
      config = await resetSettingsSection(section);
      await refreshStorageStatus();
      const labelMap: Record<ResetSettingsSection, string> = {
        appearance: '外觀配色',
        weather: '天氣小工具',
        calendar: '行事曆',
        clock: '桌面時鐘',
        market: '台美股看盤',
        all: '全部設定',
      };
      storageMsg = `已將「${labelMap[section]}」還原為版本預設值（已自動留存安全備份）。`;
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleRestoreBackup(filename: string) {
    storageErr = null;
    storageMsg = null;
    try {
      config = await restoreConfigBackup(filename);
      await refreshStorageStatus();
      storageMsg = `已從備份快照 ${filename} 還原設定。`;
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleOpenConfigFolder() {
    storageErr = null;
    try {
      await openConfigFolder();
    } catch (err) {
      storageErr = err instanceof Error ? err.message : String(err);
    }
  }

  function sectionBadgeLabel(sec: string): string {
    const map: Record<string, string> = {
      global: '共用外觀',
      weather: '氣象區與天氣',
      calendar: '行事曆',
      clock: '桌面時鐘',
      market: '台美股看盤',
      openWidgets: '開啟視窗',
      widgetOverrides: '獨立覆寫',
    };
    return map[sec] ?? sec;
  }

  function hasOverride(id: string): boolean {
    if (id === 'weather') return config.weather.overrides.enabled;
    if (id === 'calendar') return config.calendar.overrides.enabled;
    if (id === 'clock') return config.clock.overrides.enabled;
    if (id === 'market') return config.market.overrides.enabled;
    return false;
  }

  function strategyLabel(strategy: string): string {
    if (strategy === 'msi-installer') return 'MSI 官方安裝檔';
    if (strategy === 'atomic-replace') return 'NTFS 原子替換（無腳本）';
    return '手動前往頁面';
  }

  function formatTimestamp(ts?: string | null): string {
    if (!ts || !ts.trim()) return '尚未檢查';
    const parsed = new Date(ts);
    if (Number.isNaN(parsed.getTime())) return ts;
    return parsed.toLocaleString('zh-TW', {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    });
  }

  onMount(() => {
    let cleanup: (() => void) | undefined;
    (async () => {
      config = await getSuiteConfig();
      repoInput = config.global.update?.githubRepo || DEFAULT_UPDATE_SETTINGS.githubRepo;
      widgets = await listWidgets();
      await refreshVisible();
      appVersion = await getAppVersion();
      updateResult = await getCachedUpdate();
      await refreshStorageStatus();
      effectState = await applyWindowAppearance('settings-center');

      cleanup = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          // While dragging a color picker or slider locally, ignore stale echoed global snapshots
          // so `<input type="color" value>` never fights the user's cursor.
          const prevG = config.global;
          if (globalSaver.isBusy()) {
            config = { ...updated, global: config.global };
            return;
          }
          const needsCornerRefresh =
            updated.global.theme !== prevG.theme ||
            updated.global.backdropMode !== prevG.backdropMode ||
            updated.global.cornerStyle !== prevG.cornerStyle;
          config = updated;
          repoInput = updated.global.update?.githubRepo || DEFAULT_UPDATE_SETTINGS.githubRepo;
          if (needsCornerRefresh) {
            void applyWindowAppearance('settings-center').then((st) => {
              effectState = st;
            });
          }
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleIds = ids;
        },
        onUpdateStatus: (res) => {
          updateResult = res;
          updateError = null;
          checkingUpdate = false;
        },
        onFocusSettingsSection: (section) => {
          if (section === 'updates') activeTab = 'updates';
          else if (section === 'widgets' || section === 'system') activeTab = 'widgets';
          else if (section === 'appearance') activeTab = 'appearance';
        },
      });
    })();
    return () => {
      globalSaver.cancel();
      cleanup?.();
    };
  });
</script>

<main
  class="widget-root theme-{config.global.theme}"
  class:browser-stage={inBrowserPreview}
  style={rootStyle}
>
  <div class="widget-shell" style={inBrowserPreview ? 'width: 440px; height: 640px;' : undefined}>
    <div class="sheen-layer" aria-hidden="true"></div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header
      class="center-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <div class="title-block">
        <span class="t-title">小工具共用總設定</span>
        <span class="t-caption">管理外觀配色、桌面小工具、系統行為與版本更新</span>
      </div>
      <button
        type="button"
        class="icon-btn close-btn"
        onclick={() => void closeCurrentWindow()}
        aria-label="關閉設定視窗"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </header>

    <nav class="tab-bar-wrap" aria-label="設定分頁">
      <div class="tab-bar" role="tablist">
        <button
          type="button"
          role="tab"
          class="tab-pill"
          class:active={activeTab === 'appearance'}
          aria-selected={activeTab === 'appearance'}
          onclick={() => (activeTab = 'appearance')}
        >
          外觀與配色
        </button>
        <button
          type="button"
          role="tab"
          class="tab-pill"
          class:active={activeTab === 'widgets'}
          aria-selected={activeTab === 'widgets'}
          onclick={() => (activeTab = 'widgets')}
        >
          小工具與系統
        </button>
        <button
          type="button"
          role="tab"
          class="tab-pill"
          class:active={activeTab === 'updates'}
          aria-selected={activeTab === 'updates'}
          onclick={() => (activeTab = 'updates')}
        >
          <span>更新與備份</span>
          {#if updateResult?.hasUpdate}
            <span class="update-dot" aria-label="有可用更新"></span>
          {/if}
        </button>
      </div>
    </nav>

    <div class="center-scroll thin-scroll">
      {#if activeTab === 'appearance'}
        <AppearanceControls
          values={config.global}
          hoverFadeScope={config.global.hoverFadeScope ?? 'single'}
          extraPalettes={storageStatus?.extraPalettes ?? []}
          onChange={(patch) => void updateGlobal(patch)}
          onChangeHoverFadeScope={(scope) => void updateGlobal({ hoverFadeScope: scope })}
        />
      {:else if activeTab === 'widgets'}
        <!-- Multi-Widget Direct Switches & Click-Through Recovery -->
        <div class="group-label">桌面小工具開關（即時顯示 / 隱藏）</div>
        <div class="settings-group card-surface">
          {#each widgets as w (w.id)}
            {@const isVisible = visibleIds.includes(w.id)}
            <div class="widget-row">
              <div class="row-copy">
                <div class="widget-title-line">
                  <span class="row-title">{w.title}</span>
                  <span class="status-badge" class:live={isVisible}>
                    {isVisible ? '顯示中' : '已關閉'}
                  </span>
                  {#if hasOverride(w.id)}
                    <span class="status-badge override">獨立覆寫</span>
                  {/if}
                </div>
                <span class="row-sub">{w.description}</span>
              </div>

              <div class="widget-actions">
                {#if w.id === 'clock' && config.clock.clickThrough}
                  <button
                    type="button"
                    class="action-btn warn"
                    onclick={() => void handleDisableClockClickThrough()}
                    title="解除桌面鐘滑鼠穿透"
                  >
                    解除穿透
                  </button>
                {/if}
                <label class="ios-switch" class:on={isVisible} title={isVisible ? `關閉 ${w.title}` : `開啟 ${w.title}`}>
                  <input
                    type="checkbox"
                    checked={isVisible}
                    aria-label="開關 {w.title}"
                    onchange={(e) => void handleSetWidgetVisible(w.id, e.currentTarget.checked)}
                  />
                  <span class="thumb"></span>
                </label>
              </div>
            </div>
          {/each}
        </div>

        <div class="group-label">系統與多視窗共用行為</div>
        <div class="settings-group card-surface">
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">不在下方工作列顯示 (Skip Taskbar)</span>
              <span class="row-sub">常駐桌面與系統匣，不佔用工作列共用欄位</span>
            </div>
            <span class="ios-switch" class:on={config.global.hideFromTaskbar}>
              <input
                type="checkbox"
                checked={config.global.hideFromTaskbar}
                onchange={(e) => void updateGlobal({ hideFromTaskbar: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">預設視窗置頂 (Always on Top)</span>
              <span class="row-sub">讓所有繼承共用設定的小工具保持在最上層</span>
            </div>
            <span class="ios-switch" class:on={config.global.alwaysOnTop}>
              <input
                type="checkbox"
                checked={config.global.alwaysOnTop}
                onchange={(e) => void updateGlobal({ alwaysOnTop: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">開機自動啟動</span>
              <span class="row-sub">登入作業系統時自動啟動小工具套件</span>
            </div>
            <span class="ios-switch" class:on={config.global.autostart}>
              <input
                type="checkbox"
                checked={config.global.autostart}
                onchange={(e) => void updateGlobal({ autostart: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">關閉視窗時隱藏至系統匣</span>
              <span class="row-sub">點擊 ✕ 隱藏而不結束背景常駐程式</span>
            </div>
            <span class="ios-switch" class:on={config.global.closeToTray}>
              <input
                type="checkbox"
                checked={config.global.closeToTray}
                onchange={(e) => void updateGlobal({ closeToTray: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        </div>
      {:else}
        <!-- Tab 3: Updates (GitHub Releases) -->
        <div class="group-label">版本資訊與 GitHub Releases</div>
        <div class="settings-group card-surface">
          <div class="version-hero">
            <div class="row-copy">
              <div class="version-line">
                <span class="row-title">目前安裝版本</span>
                <span class="version-pill t-num">v{appVersion}</span>
              </div>
              <span class="row-sub">透過 GitHub Releases 安全檢查與校驗新版發佈</span>
            </div>
            <button
              type="button"
              class="primary-btn"
              disabled={checkingUpdate || installingUpdate}
              onclick={() => void handleCheckUpdates()}
            >
              {#if checkingUpdate}
                <span class="spinner" aria-hidden="true"></span>
                <span>檢查中...</span>
              {:else}
                <span>立即檢查更新</span>
              {/if}
            </button>
          </div>

          <div class="repo-row">
            <label class="row-copy" for="github-repo-input">
              <span class="row-title">GitHub 儲存庫 (owner/repo)</span>
              <span class="row-sub">預設為 NawaNae/widgets</span>
            </label>
            <input
              id="github-repo-input"
              type="text"
              class="text-input t-num"
              bind:value={repoInput}
              placeholder="NawaNae/widgets"
              onblur={() => void commitRepoInput()}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.currentTarget.blur();
                }
              }}
            />
          </div>
        </div>

        {#if updateError}
          <div class="feedback-banner error" role="alert">
            <span class="feedback-title">更新發生錯誤</span>
            <span class="feedback-text">{updateError}</span>
          </div>
        {/if}

        {#if updateApplyMsg}
          <div class="feedback-banner info" role="status">
            <span class="feedback-title">更新狀態</span>
            <span class="feedback-text">{updateApplyMsg}</span>
          </div>
        {/if}

        {#if updateResult}
          <div class="update-card card-surface" class:has-update={updateResult.hasUpdate}>
            <div class="update-card-head">
              <div class="update-ver-group">
                <span class="update-ver t-num">v{updateResult.latestVersion}</span>
                {#if updateResult.hasUpdate}
                  <span class="status-badge override">發現新版本</span>
                {:else}
                  <span class="status-badge live">已是最新版本</span>
                {/if}
                {#if updateResult.isPrerelease}
                  <span class="status-badge warn-badge">測試版</span>
                {/if}
              </div>
              <span class="row-sub t-num">{formatTimestamp(updateResult.publishedAt)}</span>
            </div>

            {#if updateResult.releaseName}
              <div class="release-name">{updateResult.releaseName}</div>
            {/if}

            <div class="meta-badges">
              <span
                class="meta-badge"
                class:verified={updateResult.sha256VerifiedAvailable}
                class:unverified={!updateResult.sha256VerifiedAvailable}
              >
                {updateResult.sha256VerifiedAvailable ? 'SHA-256 校驗可用' : '無校驗碼'}
              </span>
              <span class="meta-badge strategy">
                {strategyLabel(updateResult.installStrategy)}
              </span>
              {#if updateResult.asset}
                <span class="meta-badge neutral t-num">
                  {formatBytes(updateResult.asset.sizeBytes)}
                </span>
              {/if}
            </div>

            {#if updateResult.releaseNotes}
              <div class="release-notes thin-scroll">{updateResult.releaseNotes}</div>
            {/if}

            <div class="update-actions">
              {#if updateResult.hasUpdate}
                <button
                  type="button"
                  class="primary-btn grow"
                  disabled={installingUpdate || checkingUpdate}
                  onclick={() => void handleDownloadAndInstall()}
                >
                  {#if installingUpdate}
                    <span class="spinner" aria-hidden="true"></span>
                    <span>下載與安裝中...</span>
                  {:else}
                    <span>立即下載並安裝更新</span>
                  {/if}
                </button>
              {/if}
              {#if updateResult.htmlUrl}
                <button
                  type="button"
                  class="action-btn link-btn"
                  onclick={() => void openExternalUrl(updateResult!.htmlUrl)}
                >
                  前往 GitHub Release 頁面 ↗
                </button>
              {/if}
            </div>
          </div>
        {/if}

        <div class="group-label">更新排程與安全策略</div>
        <div class="settings-group card-surface">
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">允許定期檢查更新</span>
              <span class="row-sub">於背景定期查詢 GitHub Releases 是否有新版本</span>
            </div>
            <span class="ios-switch" class:on={updateSettings.autoCheck}>
              <input
                type="checkbox"
                checked={updateSettings.autoCheck}
                onchange={(e) => void updateUpdatePolicy({ autoCheck: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <div class="select-row" class:disabled-row={!updateSettings.autoCheck}>
            <label class="row-copy" for="check-interval-select">
              <span class="row-title">檢查週期</span>
              <span class="row-sub">自動背景檢查的最小間隔時間</span>
            </label>
            <select
              id="check-interval-select"
              class="select-input"
              disabled={!updateSettings.autoCheck}
              value={updateSettings.checkIntervalHours}
              onchange={(e) =>
                void updateUpdatePolicy({
                  checkIntervalHours: parseInt(e.currentTarget.value, 10) || 24,
                })}
            >
              {#each CHECK_INTERVAL_OPTIONS as opt (opt.hours)}
                <option value={opt.hours}>{opt.label}</option>
              {/each}
            </select>
          </div>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">允許自動更新</span>
              <span class="row-sub">僅在具備 SHA-256 校驗碼時執行無腳本安全更新，降低防毒誤報</span>
            </div>
            <span class="ios-switch" class:on={updateSettings.autoUpdate}>
              <input
                type="checkbox"
                checked={updateSettings.autoUpdate}
                onchange={(e) => void updateUpdatePolicy({ autoUpdate: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">包含測試版 (Pre-release)</span>
              <span class="row-sub">接收 GitHub Releases 上的 Beta / RC 預覽版本通知</span>
            </div>
            <span class="ios-switch" class:on={updateSettings.includePrerelease}>
              <input
                type="checkbox"
                checked={updateSettings.includePrerelease}
                onchange={(e) =>
                  void updateUpdatePolicy({ includePrerelease: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">接收非破壞性預設推送 (Defaults Push)</span>
              <span class="row-sub">僅補充未自訂欄位與擴充配色目錄，絕不覆蓋您的氣象區、風格與個人資料</span>
            </div>
            <span class="ios-switch" class:on={updateSettings.syncPushedDefaults ?? true}>
              <input
                type="checkbox"
                checked={updateSettings.syncPushedDefaults ?? true}
                onchange={(e) =>
                  void updateUpdatePolicy({ syncPushedDefaults: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <div class="meta-footer-row">
            <span class="row-sub">上次檢查時間</span>
            <span class="row-sub t-num">
              {formatTimestamp(updateResult?.checkedAt ?? updateSettings.lastCheckedAt)}
            </span>
          </div>
        </div>

        <!-- Layered User Settings Storage, Defaults Push, Export/Import & Auto Backups -->
        <div class="group-label">個人設定分層存檔與備份（更新不覆蓋）</div>

        {#if storageStatus?.lastMigrationNote}
          <div class="feedback-banner info" role="status">
            <span class="feedback-title">存檔系統狀態</span>
            <span class="feedback-text">{storageStatus.lastMigrationNote}</span>
          </div>
        {/if}

        {#if storageErr}
          <div class="feedback-banner error" role="alert">
            <span class="feedback-title">設定檔操作錯誤</span>
            <span class="feedback-text">{storageErr}</span>
          </div>
        {/if}

        {#if storageMsg}
          <div class="feedback-banner info" role="status">
            <span class="feedback-title">操作完成</span>
            <span class="feedback-text">{storageMsg}</span>
          </div>
        {/if}

        <div class="settings-group card-surface">
          <div class="storage-summary-row">
            <div class="row-copy">
              <div class="version-line">
                <span class="row-title">個人設定檔 (user-settings.json)</span>
                <span class="version-pill t-num">Schema v{storageStatus?.schemaVersion ?? 5}</span>
              </div>
              <span class="row-sub">
                已鎖定 <strong class="t-num">{storageStatus?.customFieldCount ?? 0}</strong> 項自訂設定 · 視窗座標獨立保存於 window-state.json
              </span>
              {#if (storageStatus?.customizedSections?.length ?? 0) > 0}
                <div class="meta-badges storage-badges">
                  {#each storageStatus?.customizedSections ?? [] as sec (sec)}
                    <span class="meta-badge neutral">{sectionBadgeLabel(sec)}</span>
                  {/each}
                </div>
              {/if}
            </div>
            <div class="storage-top-btns">
              <button
                type="button"
                class="action-btn"
                onclick={() => void handleOpenConfigFolder()}
                title={storageStatus?.configDir || '開啟本機設定資料夾'}
              >
                開啟資料夾
              </button>
              <button
                type="button"
                class="action-btn"
                disabled={syncingDefaults}
                onclick={() => void handleSyncPushedDefaults()}
                title="檢查 GitHub 非破壞性預設推送與額外配色群組"
              >
                {syncingDefaults ? '同步中...' : '同步預設推送'}
              </button>
            </div>
          </div>

          <div class="storage-io-row">
            <div class="io-line">
              <div class="row-copy">
                <span class="row-title">匯出 / 匯入個人設定</span>
                <span class="row-sub">換電腦、重灌或分享配色時可一鍵備份還原</span>
              </div>
              <div class="io-actions">
                <button type="button" class="action-btn" onclick={() => void handleExportSettings()}>
                  匯出 JSON
                </button>
                <button
                  type="button"
                  class="action-btn"
                  onclick={() => importFileInput?.click()}
                >
                  匯入 JSON
                </button>
                <input
                  bind:this={importFileInput}
                  type="file"
                  accept=".json,application/json"
                  class="sr-file-input"
                  onchange={handleImportFileSelected}
                />
              </div>
            </div>

            <div class="io-options">
              <label class="mini-check">
                <input type="checkbox" bind:checked={exportIncludeApiKeys} />
                <span>匯出包含 API 金鑰</span>
              </label>
              <div class="mini-seg" role="group" aria-label="匯入模式">
                <button
                  type="button"
                  class="mini-seg-btn"
                  class:active={importMode === 'all'}
                  onclick={() => (importMode = 'all')}
                >
                  完整匯入
                </button>
                <button
                  type="button"
                  class="mini-seg-btn"
                  class:active={importMode === 'appearance-only'}
                  onclick={() => (importMode = 'appearance-only')}
                >
                  僅套用外觀
                </button>
              </div>
            </div>
          </div>

          <div class="storage-reset-row">
            <div class="row-copy">
              <span class="row-title">分區還原為版本預設</span>
              <span class="row-sub">
                {pendingResetSection
                  ? '請再點一次相同按鈕確認還原（系統將自動先建立備份）'
                  : '僅清除該區自訂覆寫，不影響其他小工具個人資料'}
              </span>
            </div>
            <div class="reset-pills">
              {#each [
                { id: 'appearance', label: '外觀配色' },
                { id: 'weather', label: '天氣' },
                { id: 'calendar', label: '行事曆' },
                { id: 'clock', label: '時鐘' },
                { id: 'market', label: '台美股' },
              ] as item (item.id)}
                <button
                  type="button"
                  class="action-btn"
                  class:warn={pendingResetSection === item.id}
                  onclick={() => void handleResetSection(item.id as ResetSettingsSection)}
                >
                  {pendingResetSection === item.id ? `確認重設${item.label}` : item.label}
                </button>
              {/each}
            </div>
          </div>

          {#if (storageStatus?.backups?.length ?? 0) > 0}
            <div class="backup-list-wrap">
              <span class="row-title">自動安全備份快照（最多保留 5 份）</span>
              <div class="backup-list">
                {#each storageStatus?.backups ?? [] as b (b.filename)}
                  <div class="backup-item">
                    <div class="row-copy">
                      <span class="backup-reason">{b.reason}</span>
                      <span class="row-sub t-num">{b.createdAt} · {formatBytes(b.sizeBytes)}</span>
                    </div>
                    <button
                      type="button"
                      class="action-btn"
                      onclick={() => void handleRestoreBackup(b.filename)}
                    >
                      還原
                    </button>
                  </div>
                {/each}
              </div>
            </div>
          {/if}

          <div class="meta-footer-row">
            <span class="row-sub">預設推送層</span>
            <span class="row-sub t-num">
              {storageStatus?.defaultsPushVersion ?? 'bundled-v5'}
              {#if storageStatus?.defaultsPushSyncedAt}
                · {storageStatus.defaultsPushSyncedAt}
              {/if}
            </span>
          </div>
        </div>
      {/if}
    </div>
  </div>
</main>

<style>
  .widget-root {
    width: 100%;
    height: 100%;
    display: flex;
  }

  .widget-root.browser-stage {
    align-items: center;
    justify-content: center;
    background: radial-gradient(circle at 20% 20%, #3b82f6 0%, #1e293b 45%, #0f172a 100%);
    padding: 24px;
  }

  .widget-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--surface-shell);
    border-radius: var(--radius-shell);
    border: 1px solid var(--border-outer);
    box-shadow: var(--shell-shadow);
    overflow: hidden;
  }

  .sheen-layer {
    position: absolute;
    inset: 0;
    background: var(--shell-sheen);
    pointer-events: none;
    z-index: 1;
  }

  .center-header {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--border-inner);
    cursor: grab;
  }

  .title-block {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tab-bar-wrap {
    position: relative;
    z-index: 2;
    padding: 8px 14px 4px;
    flex-shrink: 0;
  }

  .tab-bar {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 3px;
    padding: 3px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .tab-pill {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    padding: 6px 8px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
    transition: background 150ms ease, color 150ms ease, box-shadow 150ms ease;
  }

  .tab-pill:hover:not(.active) {
    color: var(--text-primary);
    background: var(--surface-hover);
  }

  .tab-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.2);
  }

  .update-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--status-good);
    box-shadow: 0 0 0 2px rgba(52, 211, 153, 0.28);
    flex-shrink: 0;
  }

  .tab-pill.active .update-dot {
    background: var(--accent-contrast);
    box-shadow: none;
  }

  .center-scroll {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 10px 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .center-scroll > :global(*) {
    flex-shrink: 0;
  }

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .settings-group {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .switch-row,
  .widget-row,
  .version-hero,
  .repo-row,
  .select-row,
  .meta-footer-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .switch-row:last-child,
  .widget-row:last-child,
  .version-hero:last-child,
  .repo-row:last-child,
  .select-row:last-child,
  .meta-footer-row:last-child {
    border-bottom: none;
  }

  .switch-row {
    cursor: pointer;
  }

  .disabled-row {
    opacity: 0.52;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .widget-title-line,
  .version-line {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .row-title {
    font-size: var(--fs-sub);
    font-weight: 600;
    color: var(--text-primary);
  }

  .row-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .version-pill {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .status-badge {
    flex-shrink: 0;
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--surface-pill);
    color: var(--text-muted);
  }

  .status-badge.live {
    background: rgba(52, 211, 153, 0.16);
    color: var(--status-good);
  }

  .status-badge.override {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .status-badge.warn-badge {
    background: var(--alert-yellow-bg);
    color: var(--alert-yellow-fg);
  }

  .widget-actions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .primary-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: none;
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 6px 12px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    flex-shrink: 0;
    transition: opacity 130ms ease, transform 110ms ease;
  }

  .primary-btn:hover:not(:disabled) {
    opacity: 0.92;
  }

  .primary-btn:active:not(:disabled) {
    transform: scale(0.97);
  }

  .primary-btn:disabled {
    opacity: 0.58;
    cursor: default;
  }

  .primary-btn.grow {
    flex: 1;
  }

  .action-btn {
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 4px 10px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, border-color 130ms ease;
  }

  .action-btn:hover {
    background: var(--surface-hover);
    border-color: var(--accent-primary);
  }

  .action-btn.warn {
    background: var(--alert-orange-bg);
    border-color: var(--alert-orange-bd);
    color: var(--alert-orange-fg);
  }

  .action-btn.link-btn {
    padding: 6px 10px;
    border-radius: var(--radius-pill);
    font-size: var(--fs-caption);
  }

  .text-input,
  .select-input {
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    padding: 5px 8px;
    border-radius: var(--radius-pill);
    outline: none;
    transition: border-color 130ms ease, background 130ms ease;
  }

  .text-input {
    width: 162px;
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .text-input:focus,
  .select-input:focus {
    border-color: var(--accent-primary);
    background: var(--surface-hover);
  }

  .select-input {
    min-width: 112px;
    cursor: pointer;
  }

  .select-input option {
    background: var(--surface-elevated);
    color: var(--text-primary);
  }

  .feedback-banner {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 11px;
    border-radius: var(--radius-card);
    border: 1px solid transparent;
  }

  .feedback-banner.info {
    background: var(--alert-info-bg);
    border-color: var(--alert-info-bd);
    color: var(--alert-info-fg);
  }

  .feedback-banner.error {
    background: var(--alert-red-bg);
    border-color: var(--alert-red-bd);
    color: var(--alert-red-fg);
  }

  .feedback-title {
    font-size: var(--fs-micro);
    font-weight: 700;
  }

  .feedback-text {
    font-size: var(--fs-caption);
    line-height: 1.4;
    word-break: break-word;
  }

  .update-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
  }

  .update-card.has-update {
    border-color: var(--accent-primary);
  }

  .update-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .update-ver-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .update-ver {
    font-family: var(--font-mono);
    font-size: var(--fs-title);
    font-weight: 700;
    color: var(--text-primary);
  }

  .release-name {
    font-size: var(--fs-sub);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .meta-badges {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .meta-badge {
    font-size: 10px;
    font-weight: 650;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid transparent;
  }

  .meta-badge.verified {
    background: rgba(52, 211, 153, 0.16);
    border-color: rgba(52, 211, 153, 0.36);
    color: var(--status-good);
  }

  .meta-badge.unverified {
    background: var(--alert-yellow-bg);
    border-color: var(--alert-yellow-bd);
    color: var(--alert-yellow-fg);
  }

  .meta-badge.strategy {
    background: var(--accent-secondary-soft);
    border-color: color-mix(in srgb, var(--accent-secondary) 38%, transparent);
    color: var(--accent-secondary);
  }

  .meta-badge.neutral {
    background: var(--surface-pill);
    border-color: var(--border-inner);
    color: var(--text-secondary);
  }

  .release-notes {
    max-height: 116px;
    overflow-y: auto;
    padding: 8px 10px;
    border-radius: calc(var(--radius-card) - 2px);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    user-select: text;
  }

  .update-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding-top: 2px;
  }

  .spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-right-color: transparent;
    animation: spin 700ms linear infinite;
    flex-shrink: 0;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .ios-switch {
    position: relative;
    width: 38px;
    height: 22px;
    flex-shrink: 0;
    border-radius: 999px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    transition: background 180ms ease, border-color 180ms ease;
  }

  .ios-switch.on {
    background: var(--accent-primary);
    border-color: transparent;
  }

  .ios-switch input {
    position: absolute;
    opacity: 0;
    inset: 0;
    margin: 0;
    cursor: pointer;
  }

  .ios-switch .thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
    transition: transform 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }

  .close-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.2));
    color: var(--close-hover-fg, #fca5a5);
  }

  .storage-summary-row,
  .storage-io-row,
  .storage-reset-row,
  .backup-list-wrap {
    padding: 9px 11px;
    border-bottom: 1px solid var(--border-inner);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .storage-badges {
    margin-top: 3px;
  }

  .storage-top-btns,
  .io-actions,
  .reset-pills {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .io-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .io-options {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
    padding-top: 2px;
  }

  .mini-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .mini-check input {
    accent-color: var(--accent-primary);
    margin: 0;
  }

  .mini-seg {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .mini-seg-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 8px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    transition: background 130ms ease, color 130ms ease;
  }

  .mini-seg-btn.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .sr-file-input {
    display: none;
  }

  .backup-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .backup-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: calc(var(--radius-card) - 2px);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .backup-reason {
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--text-primary);
  }
</style>
