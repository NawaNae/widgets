<script lang="ts">
  import { handleDragRegionMouseDown, saveGlobalSettings } from '../../controllers/ipc';
  import type {
    CalendarProviderId,
    CalendarSubscription,
    CalendarSyncResult,
    QuickCalendarProvider,
  } from '../../models/calendar';
  import {
    resolveAppearance,
    type AppearanceOverrides,
    type CalendarWidgetConfig,
    type GlobalSettings,
    type HoverFadeScope,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  interface Props {
    globalSettings: GlobalSettings;
    calendarConfig: CalendarWidgetConfig;
    visibleWidgets: string[];
    syncState: CalendarSyncResult;
    syncing: boolean;
    onUpdateCalendar: (patch: Partial<CalendarWidgetConfig>) => void;
    onSyncSubscriptions: () => void;
    onOpenGlobalCenter: () => void;
    onSetWidgetVisible: (widgetId: string, visible: boolean) => void;
    onClose: () => void;
  }

  let {
    globalSettings,
    calendarConfig,
    visibleWidgets,
    syncState,
    syncing,
    onUpdateCalendar,
    onSyncSubscriptions,
    onOpenGlobalCenter,
    onSetWidgetVisible,
    onClose,
  }: Props = $props();

  const SUITE_WIDGETS = [
    { id: 'weather', label: '臺灣天氣' },
    { id: 'calendar', label: '臺灣行事曆' },
    { id: 'clock', label: '桌面時鐘' },
    { id: 'market', label: '台美股看盤' },
  ] as const;

  const PROVIDERS: Array<{ id: CalendarProviderId; label: string; hint: string }> = [
    {
      id: 'gmail',
      label: 'Gmail',
      hint: '免公開日曆！開啟 Google 日曆電腦網頁版 → 設定 → 左側「我的日曆」→「整合日曆」→ 複製「iCal 格式的私密網址」（含 private-，勿貼公開網址）',
    },
    {
      id: 'outlook',
      label: 'Outlook',
      hint: '免公開搜尋！開啟 Outlook 網頁版 → 設定 → 行事曆 → 共用行事曆 →「發佈行事曆」→ 複製專屬 ICS 連結（僅持有連結者可讀）',
    },
    {
      id: 'icloud',
      label: 'iCloud',
      hint: 'iCloud 受 Apple 限制須開啟「公開行事曆」才會提供 webcal:// 唯讀訂閱連結（點選日曆旁分享圖示即可複製）',
    },
    {
      id: 'custom',
      label: '其他 ICS',
      hint: '貼上任何標準 iCalendar（https:// 或 webcal:// 結尾 .ics）訂閱連結即可自動同步',
    },
  ];

  const SUB_COLORS = ['#60cdff', '#34d399', '#f472b6', '#fbbf24', '#a78bfa', '#fb7185'];

  let subFormOpen = $state(false);
  let draftProvider = $state<CalendarProviderId>('gmail');
  let draftName = $state('');
  let draftUrl = $state('');
  let draftColor = $state('#60cdff');
  let formError = $state('');

  const effectiveAppearance = $derived(
    resolveAppearance(globalSettings, calendarConfig.overrides),
  );

  const subscriptions = $derived(calendarConfig.subscriptions ?? []);
  const activeProviderMeta = $derived(
    PROVIDERS.find((p) => p.id === draftProvider) ?? PROVIDERS[0],
  );

  function toggleOverrides(enabled: boolean) {
    const nextOverrides: AppearanceOverrides = enabled
      ? {
          enabled: true,
          theme: calendarConfig.overrides.theme ?? globalSettings.theme,
          backdropMode: calendarConfig.overrides.backdropMode ?? globalSettings.backdropMode,
          cornerStyle: calendarConfig.overrides.cornerStyle ?? globalSettings.cornerStyle,
          glassOpacity: calendarConfig.overrides.glassOpacity ?? globalSettings.glassOpacity,
          glassBgColor: calendarConfig.overrides.glassBgColor ?? globalSettings.glassBgColor ?? null,
          accentPrimary: calendarConfig.overrides.accentPrimary ?? globalSettings.accentPrimary ?? null,
          accentSecondary: calendarConfig.overrides.accentSecondary ?? globalSettings.accentSecondary ?? null,
          glowColor: calendarConfig.overrides.glowColor ?? globalSettings.glowColor,
          glowStrength: calendarConfig.overrides.glowStrength ?? globalSettings.glowStrength,
          widgetScale: calendarConfig.overrides.widgetScale ?? globalSettings.widgetScale,
          fontScale: calendarConfig.overrides.fontScale ?? globalSettings.fontScale,
          hoverFadeEnabled: calendarConfig.overrides.hoverFadeEnabled ?? globalSettings.hoverFadeEnabled,
          hoverFadeOpacity: calendarConfig.overrides.hoverFadeOpacity ?? globalSettings.hoverFadeOpacity,
          alwaysOnTop: calendarConfig.overrides.alwaysOnTop ?? globalSettings.alwaysOnTop,
        }
      : { ...calendarConfig.overrides, enabled: false };

    onUpdateCalendar({ overrides: nextOverrides });
  }

  function updateOverrideFields(patch: Partial<AppearanceOverrides>) {
    onUpdateCalendar({
      overrides: {
        ...calendarConfig.overrides,
        enabled: true,
        ...patch,
      },
    });
  }

  function handleAddSubscription() {
    const url = draftUrl.trim();
    if (!url) {
      formError = '請貼上 iCalendar (.ics / webcal://) 訂閱網址';
      return;
    }
    if (!/^(https?|webcals?):\/\//i.test(url)) {
      formError = '網址須以 https://、http:// 或 webcal:// 開頭';
      return;
    }
    formError = '';
    const defaultName =
      draftProvider === 'gmail'
        ? 'Gmail 行事曆'
        : draftProvider === 'outlook'
          ? 'Outlook 行事曆'
          : draftProvider === 'icloud'
            ? 'iCloud 行事曆'
            : '訂閱行事曆';
    const nextSub: CalendarSubscription = {
      id: `sub-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
      name: draftName.trim() || defaultName,
      provider: draftProvider,
      url,
      color: draftColor,
      enabled: true,
    };
    onUpdateCalendar({ subscriptions: [...subscriptions, nextSub] });
    draftName = '';
    draftUrl = '';
    subFormOpen = false;
    setTimeout(() => onSyncSubscriptions(), 80);
  }

  function toggleSubscription(id: string, enabled: boolean) {
    onUpdateCalendar({
      subscriptions: subscriptions.map((s) => (s.id === id ? { ...s, enabled } : s)),
    });
    setTimeout(() => onSyncSubscriptions(), 80);
  }

  function removeSubscription(id: string) {
    onUpdateCalendar({
      subscriptions: subscriptions.filter((s) => s.id !== id),
    });
    setTimeout(() => onSyncSubscriptions(), 80);
  }

  function setQuickProvider(provider: QuickCalendarProvider) {
    onUpdateCalendar({ quickCalendarProvider: provider });
  }

  function handleChangeHoverFadeScope(scope: HoverFadeScope) {
    void saveGlobalSettings({ ...globalSettings, hoverFadeScope: scope });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="臺灣行事曆設定">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <span class="t-title">臺灣行事曆設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <button type="button" class="global-banner card-surface" onclick={onOpenGlobalCenter}>
        <div class="row-copy">
          <span class="row-title">開啟共用外觀與系統總設定</span>
          <span class="row-sub">統一調整三款小工具的主題、全透明光暈與系統行為</span>
        </div>
        <span class="banner-arrow">↗</span>
      </button>

      <div class="group-label">快速開關桌面小工具</div>
      <div class="quick-launch-row">
        {#each SUITE_WIDGETS as sw (sw.id)}
          {@const on = visibleWidgets.includes(sw.id)}
          <button
            type="button"
            class="quick-launch-btn card-surface"
            class:on
            aria-pressed={on}
            onclick={() => onSetWidgetVisible(sw.id, !on)}
          >
            <span class="q-dot" aria-hidden="true"></span>
            <span>{sw.label}</span>
          </button>
        {/each}
      </div>

      <!-- Email / External Calendar Sync -->
      <div class="group-label-row">
        <span class="group-label">信箱行事曆同步（Gmail / Outlook / iCloud）</span>
        <button
          type="button"
          class="mini-action-btn"
          onclick={() => {
            formError = '';
            subFormOpen = !subFormOpen;
          }}
        >
          {subFormOpen ? '收合' : '+ 連結信箱'}
        </button>
      </div>

      <div class="settings-group card-surface">
        {#if subFormOpen}
          <div class="sub-form">
            <div class="provider-row">
              {#each PROVIDERS as p (p.id)}
                <button
                  type="button"
                  class="provider-pill"
                  class:active={draftProvider === p.id}
                  onclick={() => (draftProvider = p.id)}
                >
                  {p.label}
                </button>
              {/each}
            </div>

            <div class="provider-hint">{activeProviderMeta.hint}</div>

            <input
              type="text"
              class="field-input"
              bind:value={draftName}
              maxlength="24"
              placeholder="顯示名稱（例：Gmail 個人、公司 Outlook）"
              aria-label="行事曆名稱"
            />
            <input
              type="url"
              class="field-input t-num"
              bind:value={draftUrl}
              placeholder="貼上 https:// 或 webcal:// ... .ics 連結"
              aria-label="iCalendar 訂閱網址"
            />

            <div class="color-action-row">
              <div class="color-swatches" role="radiogroup" aria-label="標記顏色">
                {#each SUB_COLORS as c (c)}
                  <button
                    type="button"
                    class="swatch-dot"
                    class:selected={draftColor === c}
                    style="background: {c};"
                    onclick={() => (draftColor = c)}
                    aria-label="選擇顏色 {c}"
                  ></button>
                {/each}
              </div>
              <button type="button" class="save-sub-btn" onclick={handleAddSubscription}>
                新增並同步
              </button>
            </div>

            {#if formError}
              <div class="form-err">{formError}</div>
            {/if}
          </div>
        {/if}

        {#if subscriptions.length === 0 && !subFormOpen}
          <div class="sub-empty">
            <span class="row-title">尚未連結信箱行事曆</span>
            <span class="row-sub">
              透過標準 iCal (.ics) 訂閱連結，安全讀取 Gmail / Outlook / iCloud 行程並標記於日曆上
            </span>
          </div>
        {:else if subscriptions.length > 0}
          {#each subscriptions as sub (sub.id)}
            <div class="sub-row">
              <span class="sub-color-dot" style="background: {sub.color};"></span>
              <div class="row-copy">
                <span class="row-title">{sub.name}</span>
                <span class="row-sub">{sub.provider.toUpperCase()} · ICS 訂閱</span>
              </div>
              <div class="sub-controls">
                <label class="ios-switch compact" class:on={sub.enabled}>
                  <input
                    type="checkbox"
                    checked={sub.enabled}
                    onchange={(e) => toggleSubscription(sub.id, e.currentTarget.checked)}
                  />
                  <span class="thumb"></span>
                </label>
                <button
                  type="button"
                  class="del-btn"
                  onclick={() => removeSubscription(sub.id)}
                  title="移除訂閱"
                  aria-label="移除訂閱"
                >
                  ×
                </button>
              </div>
            </div>
          {/each}

          <div class="sync-bar">
            <span class="row-sub t-num">
              {#if syncing}
                同步行程中...
              {:else if syncState.syncedAt}
                已同步 {syncState.events.length} 筆（{syncState.syncedAt}）
              {:else}
                尚未同步
              {/if}
            </span>
            <button
              type="button"
              class="mini-action-btn"
              disabled={syncing}
              onclick={onSyncSubscriptions}
            >
              {syncing ? '同步中...' : '立即同步'}
            </button>
          </div>

          {#if syncState.errors.length > 0}
            <div class="sync-errors">
              {#each syncState.errors as err}
                <div class="form-err">{err}</div>
              {/each}
            </div>
          {/if}
        {/if}

        <div class="seg-row">
          <div class="row-copy">
            <span class="row-title">新增提醒快捷寫入信箱</span>
            <span class="row-sub">建立本地提醒時，一鍵開啟網頁版填入行事曆</span>
          </div>
          <div class="seg-pills">
            <button
              type="button"
              class="seg-pill"
              class:active={(calendarConfig.quickCalendarProvider ?? 'google') === 'google'}
              onclick={() => setQuickProvider('google')}
            >
              Google
            </button>
            <button
              type="button"
              class="seg-pill"
              class:active={calendarConfig.quickCalendarProvider === 'outlook'}
              onclick={() => setQuickProvider('outlook')}
            >
              Outlook
            </button>
            <button
              type="button"
              class="seg-pill"
              class:active={calendarConfig.quickCalendarProvider === 'none'}
              onclick={() => setQuickProvider('none')}
            >
              關閉
            </button>
          </div>
        </div>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">同步行程到期桌面提醒</span>
            <span class="row-sub">信箱行事曆內含明確時間的行程，開始前 5 分鐘跳出視窗提醒</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.notifySyncedEvents}>
            <input
              type="checkbox"
              checked={calendarConfig.notifySyncedEvents}
              onchange={(e) => onUpdateCalendar({ notifySyncedEvents: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>

      <div class="group-label">此小工具外觀（可獨立覆寫）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">覆寫共用外觀設定</span>
            <span class="row-sub">
              {calendarConfig.overrides.enabled
                ? '目前使用行事曆獨立主題與透明光暈設定'
                : '關閉時自動跟隨「共用總設定」'}
            </span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.overrides.enabled}>
            <input
              type="checkbox"
              checked={calendarConfig.overrides.enabled}
              onchange={(e) => toggleOverrides(e.currentTarget.checked)}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if calendarConfig.overrides.enabled}
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">此視窗獨立置頂</span>
              <span class="row-sub">僅覆寫臺灣行事曆的置頂狀態</span>
            </div>
            <span class="ios-switch" class:on={effectiveAppearance.alwaysOnTop}>
              <input
                type="checkbox"
                checked={effectiveAppearance.alwaysOnTop}
                onchange={(e) => updateOverrideFields({ alwaysOnTop: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        {/if}
      </div>

      {#if calendarConfig.overrides.enabled}
        <AppearanceControls
          values={effectiveAppearance}
          hoverFadeScope={globalSettings.hoverFadeScope ?? 'single'}
          compact={true}
          onChange={(patch) => updateOverrideFields(patch)}
          onChangeHoverFadeScope={handleChangeHoverFadeScope}
        />
      {/if}

      <div class="group-label">行事曆顯示偏好</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">週日為每週第一天</span>
            <span class="row-sub">開啟為「日～六」（臺灣傳統月曆），關閉為「一～日」</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.weekStartSunday}>
            <input
              type="checkbox"
              checked={calendarConfig.weekStartSunday}
              onchange={(e) => onUpdateCalendar({ weekStartSunday: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示民國年份</span>
            <span class="row-sub">標題同步顯示民國紀年（例：民國 115 年）</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.showRocYear}>
            <input
              type="checkbox"
              checked={calendarConfig.showRocYear}
              onchange={(e) => onUpdateCalendar({ showRocYear: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示 24 節氣標記</span>
            <span class="row-sub">於月曆節氣日格與下方日期詳情顯示傳統二十四節氣</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.showSolarTerms}>
            <input
              type="checkbox"
              checked={calendarConfig.showSolarTerms}
              onchange={(e) => onUpdateCalendar({ showSolarTerms: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示節日詳情、提醒與倒數列</span>
            <span class="row-sub">顯示所選日期的節日、提醒事項、信箱行程與下個國定假日</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.showHolidayPanel}>
            <input
              type="checkbox"
              checked={calendarConfig.showHolidayPanel}
              onchange={(e) => onUpdateCalendar({ showHolidayPanel: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 50;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    overflow: hidden;
  }

  .sheet-card {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 12px 14px;
    gap: 8px;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 2px;
    cursor: grab;
  }

  .sheet-header:active {
    cursor: grabbing;
  }

  .done-btn {
    border: none;
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-sub);
    font-weight: 650;
    padding: 4px 12px;
    border-radius: 999px;
    cursor: pointer;
  }

  .settings-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-right: 4px;
    padding-bottom: 10px;
  }

  .global-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 9px 11px;
    text-align: left;
    font-family: inherit;
    cursor: pointer;
    border-color: var(--border-outer);
    transition: background 140ms ease;
  }

  .global-banner:hover {
    background: var(--surface-hover);
  }

  .banner-arrow {
    color: var(--accent-primary);
    font-weight: 700;
  }

  .quick-launch-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 5px;
    flex-shrink: 0;
  }

  .quick-launch-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 7px 6px;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    cursor: pointer;
    transition: background 140ms ease, border-color 140ms ease, color 140ms ease;
  }

  .quick-launch-btn:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .quick-launch-btn.on {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--text-primary);
  }

  .q-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-muted);
    opacity: 0.45;
    flex-shrink: 0;
  }

  .quick-launch-btn.on .q-dot {
    background: var(--status-good);
    opacity: 1;
    box-shadow: 0 0 6px var(--status-good);
  }

  .group-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex-shrink: 0;
    padding-top: 4px;
  }

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .group-label-row .group-label {
    padding-top: 0;
  }

  .mini-action-btn {
    border: 1px solid var(--border-outer);
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 2px 8px;
    border-radius: 999px;
    cursor: pointer;
    flex-shrink: 0;
  }

  .mini-action-btn:hover:not(:disabled) {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .mini-action-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .settings-group {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .sub-form {
    padding: 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    border-bottom: 1px solid var(--border-inner);
  }

  .provider-row {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .provider-pill {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 999px;
    cursor: pointer;
  }

  .provider-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .provider-hint {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.35;
    padding: 5px 7px;
    border-radius: calc(var(--radius-card) - 4px);
    background: var(--surface-pill);
  }

  .field-input {
    width: 100%;
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    outline: none;
  }

  .field-input:focus {
    border-color: var(--accent-primary);
  }

  .color-action-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .color-swatches {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .swatch-dot {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    padding: 0;
  }

  .swatch-dot.selected {
    border-color: #ffffff;
    box-shadow: 0 0 0 1.5px var(--accent-primary);
  }

  .save-sub-btn {
    border: none;
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 700;
    padding: 5px 10px;
    border-radius: 999px;
    cursor: pointer;
  }

  .sub-empty {
    padding: 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    border-bottom: 1px solid var(--border-inner);
  }

  .sub-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .sub-color-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .sub-controls {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .del-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 15px;
    line-height: 1;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    cursor: pointer;
  }

  .del-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.22));
    color: var(--close-hover-fg, #fca5a5);
  }

  .sync-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 6px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .sync-errors {
    padding: 5px 11px;
    border-bottom: 1px solid var(--border-inner);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .form-err {
    font-size: var(--fs-micro);
    color: var(--alert-red-fg, #fca5a5);
    line-height: 1.3;
  }

  .seg-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .seg-pills {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
    flex-shrink: 0;
  }

  .seg-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 7px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
  }

  .seg-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
    cursor: pointer;
  }

  .switch-row:last-child {
    border-bottom: none;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .row-title {
    font-size: var(--fs-sub);
    font-weight: 550;
    color: var(--text-primary);
  }

  .row-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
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

  .ios-switch.compact {
    width: 32px;
    height: 18px;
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

  .ios-switch.compact .thumb {
    width: 12px;
    height: 12px;
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }

  .ios-switch.compact.on .thumb {
    transform: translateX(14px);
  }
</style>
