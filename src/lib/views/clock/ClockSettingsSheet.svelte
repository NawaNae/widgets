<script lang="ts">
  import { handleDragRegionMouseDown, saveGlobalSettings } from '../../controllers/ipc';
  import {
    CLOCK_FONT_OPTIONS,
    CLOCK_FORMAT_PRESETS,
    CLOCK_STYLES,
  } from '../../models/clock';
  import {
    resolveAppearance,
    type AppearanceOverrides,
    type ClockWidgetConfig,
    type GlobalSettings,
    type HoverFadeScope,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  interface Props {
    globalSettings: GlobalSettings;
    clockConfig: ClockWidgetConfig;
    visibleWidgets: string[];
    onUpdateClock: (patch: Partial<ClockWidgetConfig>) => void;
    onOpenGlobalCenter: () => void;
    onSetWidgetVisible: (widgetId: string, visible: boolean) => void;
    onClose: () => void;
  }

  let {
    globalSettings,
    clockConfig,
    visibleWidgets,
    onUpdateClock,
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

  const LED_PRESETS = ['#38f2b8', '#60cdff', '#ffb020', '#ff5c72', '#c084fc', '#f8fafc'];

  const effectiveAppearance = $derived(
    resolveAppearance(globalSettings, clockConfig.overrides),
  );

  const isAnalog = $derived(
    clockConfig.style === 'analog-realistic' || clockConfig.style === 'analog-glass',
  );

  function toggleOverrides(enabled: boolean) {
    const nextOverrides: AppearanceOverrides = enabled
      ? {
          enabled: true,
          theme: clockConfig.overrides.theme ?? globalSettings.theme,
          backdropMode: clockConfig.overrides.backdropMode ?? globalSettings.backdropMode,
          cornerStyle: clockConfig.overrides.cornerStyle ?? globalSettings.cornerStyle,
          glassOpacity: clockConfig.overrides.glassOpacity ?? globalSettings.glassOpacity,
          glassBgColor: clockConfig.overrides.glassBgColor ?? globalSettings.glassBgColor ?? null,
          accentPrimary: clockConfig.overrides.accentPrimary ?? globalSettings.accentPrimary ?? null,
          accentSecondary:
            clockConfig.overrides.accentSecondary ?? globalSettings.accentSecondary ?? null,
          glowColor: clockConfig.overrides.glowColor ?? globalSettings.glowColor,
          glowStrength: clockConfig.overrides.glowStrength ?? globalSettings.glowStrength,
          widgetScale: clockConfig.overrides.widgetScale ?? globalSettings.widgetScale,
          fontScale: clockConfig.overrides.fontScale ?? globalSettings.fontScale,
          hoverFadeEnabled:
            clockConfig.overrides.hoverFadeEnabled ?? globalSettings.hoverFadeEnabled,
          hoverFadeOpacity:
            clockConfig.overrides.hoverFadeOpacity ?? globalSettings.hoverFadeOpacity,
          alwaysOnTop: clockConfig.overrides.alwaysOnTop ?? globalSettings.alwaysOnTop,
        }
      : { ...clockConfig.overrides, enabled: false };

    onUpdateClock({ overrides: nextOverrides });
  }

  function updateOverrideFields(patch: Partial<AppearanceOverrides>) {
    onUpdateClock({
      overrides: {
        ...clockConfig.overrides,
        enabled: true,
        ...patch,
      },
    });
  }

  function applyQuickPreset(preset: 'text-only' | 'glass-analog' | 'realistic' | 'neon-led') {
    if (preset === 'text-only') {
      onUpdateClock({
        style: 'digital-minimal',
        useCustomBgColor: false,
        shadowEnabled: true,
        overrides: {
          ...clockConfig.overrides,
          enabled: true,
          backdropMode: 'transparent-glow',
          glowStrength: 0.9,
        },
      });
    } else if (preset === 'glass-analog') {
      onUpdateClock({
        style: 'analog-glass',
        useCustomBgColor: false,
        overrides: {
          ...clockConfig.overrides,
          enabled: true,
          backdropMode: 'transparent-glow',
          glowStrength: 0.8,
        },
      });
    } else if (preset === 'realistic') {
      onUpdateClock({
        style: 'analog-realistic',
        useCustomBgColor: false,
        overrides: {
          ...clockConfig.overrides,
          enabled: true,
          backdropMode: 'transparent-glow',
          glowStrength: 0.4,
        },
      });
    } else if (preset === 'neon-led') {
      onUpdateClock({
        style: 'digital-electronic',
        useCustomBgColor: false,
        overrides: {
          ...clockConfig.overrides,
          enabled: true,
          backdropMode: 'transparent-glow',
          glowStrength: 1.0,
        },
      });
    }
  }

  function handleChangeHoverFadeScope(scope: HoverFadeScope) {
    void saveGlobalSettings({ ...globalSettings, hoverFadeScope: scope });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="桌面時鐘設定">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <span class="t-title">桌面時鐘設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <button type="button" class="global-banner card-surface" onclick={onOpenGlobalCenter}>
        <div class="row-copy">
          <span class="row-title">開啟共用外觀與系統總設定</span>
          <span class="row-sub">統一管理天氣、日曆、時鐘外觀與滑鼠穿透復原</span>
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

      <!-- Clock Style Selection -->
      <div class="group-label">時鐘樣式</div>
      <div class="style-grid">
        {#each CLOCK_STYLES as st (st.id)}
          <button
            type="button"
            class="style-card card-surface"
            class:selected={clockConfig.style === st.id}
            onclick={() => onUpdateClock({ style: st.id })}
          >
            <span class="st-name">{st.name}</span>
            <span class="st-sub">{st.subtitle}</span>
          </button>
        {/each}
      </div>

      <!-- 12/24 Hour & AM/PM Display (Universal across all clock styles) -->
      <div class="group-label">時間制與 AM/PM</div>
      <div class="settings-group card-surface">
        <div class="seg-setting-row">
          <div class="row-copy">
            <span class="row-title">小時顯示制式</span>
            <span class="row-sub">套用於電子鐘、純數字鐘與鬧鐘列表</span>
          </div>
          <div class="seg-pills">
            <button
              type="button"
              class="seg-pill"
              class:active={clockConfig.use24Hour}
              onclick={() => onUpdateClock({ use24Hour: true })}
            >
              24 小時制
            </button>
            <button
              type="button"
              class="seg-pill"
              class:active={!clockConfig.use24Hour}
              onclick={() => onUpdateClock({ use24Hour: false })}
            >
              12 小時制
            </button>
          </div>
        </div>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示 AM / PM 標記</span>
            <span class="row-sub">於實體錶面、電子鐘與純數字鐘顯示上下午</span>
          </div>
          <span class="ios-switch" class:on={clockConfig.showAmPm}>
            <input
              type="checkbox"
              checked={clockConfig.showAmPm}
              onchange={(e) => onUpdateClock({ showAmPm: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if clockConfig.showAmPm}
          <div class="seg-setting-row">
            <div class="row-copy">
              <span class="row-title">AM / PM 顯示樣式</span>
            </div>
            <div class="seg-pills">
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.amPmStyle === 'en'}
                onclick={() => onUpdateClock({ amPmStyle: 'en' })}
              >
                AM / PM
              </button>
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.amPmStyle === 'zh'}
                onclick={() => onUpdateClock({ amPmStyle: 'zh' })}
              >
                上午 / 下午
              </button>
            </div>
          </div>
        {/if}

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示 24 節氣</span>
            <span class="row-sub">預設僅於節氣當日顯示；電子／數字鐘位於日期旁，實體鐘置於 6 點鐘窗</span>
          </div>
          <span class="ios-switch" class:on={clockConfig.showSolarTerm}>
            <input
              type="checkbox"
              checked={clockConfig.showSolarTerm}
              onchange={(e) => onUpdateClock({ showSolarTerm: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if clockConfig.showSolarTerm}
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">持續顯示目前節氣區間</span>
              <span class="row-sub">開啟後非節氣日也會顯示所處節氣（約 15 天）；關閉則平常隱藏</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showSolarTermPeriod}>
              <input
                type="checkbox"
                checked={clockConfig.showSolarTermPeriod}
                onchange={(e) => onUpdateClock({ showSolarTermPeriod: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        {/if}
      </div>

      <!-- Quick Scene Presets -->
      <div class="group-label">一鍵桌面特效預設</div>
      <div class="preset-chips">
        <button type="button" class="chip-btn" onclick={() => applyQuickPreset('text-only')}>
          純字浮空光暈
        </button>
        <button type="button" class="chip-btn" onclick={() => applyQuickPreset('glass-analog')}>
          浮空玻璃實體鐘
        </button>
        <button type="button" class="chip-btn" onclick={() => applyQuickPreset('realistic')}>
          浮空經典寫實鐘
        </button>
        <button type="button" class="chip-btn" onclick={() => applyQuickPreset('neon-led')}>
          浮空霓虹電子鐘
        </button>
      </div>

      <!-- WPF-Desktop-Clock Anti-drag & Click-Through -->
      <div class="group-label">防誤觸與滑鼠穿透（雙擊時鐘可開關快捷列）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">禁止拖曳（鎖定位置）</span>
            <span class="row-sub">防止誤移視窗，仍可雙擊開啟設定或解鎖</span>
          </div>
          <span class="ios-switch" class:on={clockConfig.lockPosition}>
            <input
              type="checkbox"
              checked={clockConfig.lockPosition}
              onchange={(e) => onUpdateClock({ lockPosition: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">滑鼠穿透（看得到、點不到）</span>
            <span class="row-sub">完全不擋滑鼠點擊；可從系統匣選單或總設定解除穿透</span>
          </div>
          <span class="ios-switch" class:on={clockConfig.clickThrough}>
            <input
              type="checkbox"
              checked={clockConfig.clickThrough}
              onchange={(e) => {
                const enabled = e.currentTarget.checked;
                onUpdateClock({ clickThrough: enabled });
                if (enabled) onClose();
              }}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>

      <!-- Style-Specific Settings -->
      {#if isAnalog}
        <div class="group-label">實體時鐘細節</div>
        <div class="settings-group card-surface">
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">隱藏後方方形底框（僅顯示圓形毛玻璃）</span>
              <span class="row-sub">開啟時僅保留圓形錶面與毛玻璃背景，移除外層方形框架</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.hideAnalogFrame}>
              <input
                type="checkbox"
                checked={clockConfig.hideAnalogFrame}
                onchange={(e) => onUpdateClock({ hideAnalogFrame: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <div class="seg-setting-row">
            <div class="row-copy">
              <span class="row-title">錶面數字刻度</span>
              <span class="row-sub">選擇阿拉伯數字、羅馬數字或極簡線條</span>
            </div>
            <div class="seg-pills">
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.dialNumerals === 'arabic'}
                onclick={() => onUpdateClock({ dialNumerals: 'arabic' })}
              >
                數字
              </button>
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.dialNumerals === 'roman'}
                onclick={() => onUpdateClock({ dialNumerals: 'roman' })}
              >
                羅馬
              </button>
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.dialNumerals === 'minimal'}
                onclick={() => onUpdateClock({ dialNumerals: 'minimal' })}
              >
                極簡
              </button>
            </div>
          </div>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">顯示秒針</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showSeconds}>
              <input
                type="checkbox"
                checked={clockConfig.showSeconds}
                onchange={(e) => onUpdateClock({ showSeconds: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          {#if clockConfig.showSeconds}
            <label class="switch-row">
              <div class="row-copy">
                <span class="row-title">機械平滑掃秒</span>
                <span class="row-sub">關閉則呈現石英錶一秒一跳節奏</span>
              </div>
              <span class="ios-switch" class:on={clockConfig.smoothSweep}>
                <input
                  type="checkbox"
                  checked={clockConfig.smoothSweep}
                  onchange={(e) => onUpdateClock({ smoothSweep: e.currentTarget.checked })}
                />
                <span class="thumb"></span>
              </span>
            </label>
          {/if}

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">錶面顯示日期窗</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showDate}>
              <input
                type="checkbox"
                checked={clockConfig.showDate}
                onchange={(e) => onUpdateClock({ showDate: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        </div>
      {:else if clockConfig.style === 'digital-electronic'}
        <div class="group-label">電子鐘顯示</div>
        <div class="settings-group card-surface">
          <div class="color-row">
            <div class="row-copy">
              <span class="row-title">LED 發光色</span>
              <span class="row-sub">
                {clockConfig.useCustomElectronicColor ? '已自訂發光色' : '目前自動跟隨主題主色'}
              </span>
            </div>
            <div class="swatches">
              <button
                type="button"
                class="seg-pill follow-pill"
                class:active={!clockConfig.useCustomElectronicColor}
                onclick={() => onUpdateClock({ useCustomElectronicColor: false })}
                title="跟隨目前主題與配色盤的主色"
              >
                跟隨主色
              </button>
              {#each LED_PRESETS as col}
                <button
                  type="button"
                  class="color-dot"
                  class:active={clockConfig.useCustomElectronicColor && clockConfig.electronicColor.toLowerCase() === col}
                  style:background={col}
                  onclick={() =>
                    onUpdateClock({ useCustomElectronicColor: true, electronicColor: col })}
                  aria-label="選擇發光色 {col}"
                ></button>
              {/each}
              <input
                type="color"
                class="color-picker"
                value={clockConfig.electronicColor}
                oninput={(e) =>
                  onUpdateClock({
                    useCustomElectronicColor: true,
                    electronicColor: e.currentTarget.value,
                  })}
                title="自訂發光色"
              />
            </div>
          </div>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">顯示秒數</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showSeconds}>
              <input
                type="checkbox"
                checked={clockConfig.showSeconds}
                onchange={(e) => onUpdateClock({ showSeconds: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">顯示日期列</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showDate}>
              <input
                type="checkbox"
                checked={clockConfig.showDate}
                onchange={(e) => onUpdateClock({ showDate: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        </div>
      {:else}
        <!-- Digital Minimal / WPF-Desktop-Clock Full Customization -->
        <div class="group-label">時間與日期格式（相容 WPF-Desktop-Clock）</div>
        <div class="settings-group card-surface form-pad">
          <div class="preset-mini">
            {#each CLOCK_FORMAT_PRESETS as p}
              <button
                type="button"
                class="mini-pill"
                onclick={() =>
                  onUpdateClock({
                    timeFormat: p.timeFormat,
                    dateFormat: p.dateFormat,
                    showDate: p.dateFormat !== '',
                    use24Hour: p.use24Hour,
                    showAmPm: p.showAmPm,
                    amPmStyle: p.amPmStyle,
                  })}
              >
                {p.label}
              </button>
            {/each}
          </div>

          <label class="field-item">
            <span class="row-sub">主時間格式（支援 HH hh mm ss tt yyyy MM dd ddd dddd f F）</span>
            <input
              type="text"
              class="text-input"
              value={clockConfig.timeFormat}
              oninput={(e) => onUpdateClock({ timeFormat: e.currentTarget.value })}
              placeholder="HH:mm:ss"
            />
          </label>

          <label class="switch-row compact-switch">
            <div class="row-copy">
              <span class="row-title">顯示第二行日期</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.showDate}>
              <input
                type="checkbox"
                checked={clockConfig.showDate}
                onchange={(e) => onUpdateClock({ showDate: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          {#if clockConfig.showDate}
            <label class="field-item">
              <span class="row-sub">日期格式（例：yyyy/MM/dd dddd）</span>
              <input
                type="text"
                class="text-input"
                value={clockConfig.dateFormat}
                oninput={(e) => onUpdateClock({ dateFormat: e.currentTarget.value })}
                placeholder="yyyy/MM/dd dddd"
              />
            </label>
          {/if}
        </div>

        <div class="group-label">字型、大小與色彩</div>
        <div class="settings-group card-surface">
          <div class="field-row">
            <span class="row-title">字體風格</span>
            <select
              class="select-input"
              value={clockConfig.fontFamily}
              onchange={(e) => onUpdateClock({ fontFamily: e.currentTarget.value })}
            >
              {#each CLOCK_FONT_OPTIONS as opt}
                <option value={opt.id}>{opt.label}</option>
              {/each}
            </select>
          </div>

          <div class="slider-row">
            <div class="slider-top">
              <span class="row-title">時間字體大小</span>
              <span class="row-val t-num">{Math.round(clockConfig.fontSize)}px</span>
            </div>
            <input
              type="range"
              min="20"
              max="112"
              step="2"
              value={clockConfig.fontSize}
              oninput={(e) => onUpdateClock({ fontSize: parseFloat(e.currentTarget.value) })}
            />
          </div>

          <div class="seg-setting-row">
            <span class="row-title">字重與斜體</span>
            <div class="seg-pills">
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.fontBold}
                onclick={() => onUpdateClock({ fontBold: !clockConfig.fontBold })}
              >
                粗體 B
              </button>
              <button
                type="button"
                class="seg-pill"
                class:active={clockConfig.fontItalic}
                onclick={() => onUpdateClock({ fontItalic: !clockConfig.fontItalic })}
              >
                斜體 I
              </button>
            </div>
          </div>

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">自訂文字顏色與不透明度</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.useCustomTextColor}>
              <input
                type="checkbox"
                checked={clockConfig.useCustomTextColor}
                onchange={(e) => onUpdateClock({ useCustomTextColor: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          {#if clockConfig.useCustomTextColor}
            <div class="color-row">
              <span class="row-sub">文字色彩 / 透明度 {Math.round(clockConfig.textOpacity * 100)}%</span>
              <div class="swatches">
                <input
                  type="color"
                  class="color-picker"
                  value={clockConfig.textColor}
                  oninput={(e) => onUpdateClock({ textColor: e.currentTarget.value })}
                />
                <input
                  type="range"
                  class="mini-range"
                  min="0.15"
                  max="1"
                  step="0.05"
                  value={clockConfig.textOpacity}
                  oninput={(e) => onUpdateClock({ textOpacity: parseFloat(e.currentTarget.value) })}
                />
              </div>
            </div>
          {/if}

          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">自訂背景色（覆寫主題底色）</span>
              <span class="row-sub">可自訂任意半透明背景色塊</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.useCustomBgColor}>
              <input
                type="checkbox"
                checked={clockConfig.useCustomBgColor}
                onchange={(e) => onUpdateClock({ useCustomBgColor: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          {#if clockConfig.useCustomBgColor}
            <div class="color-row">
              <span class="row-sub">底色 / 不透明度 {Math.round(clockConfig.bgOpacity * 100)}%</span>
              <div class="swatches">
                <input
                  type="color"
                  class="color-picker"
                  value={clockConfig.bgColor}
                  oninput={(e) => onUpdateClock({ bgColor: e.currentTarget.value })}
                />
                <input
                  type="range"
                  class="mini-range"
                  min="0"
                  max="0.98"
                  step="0.02"
                  value={clockConfig.bgOpacity}
                  oninput={(e) => onUpdateClock({ bgOpacity: parseFloat(e.currentTarget.value) })}
                />
              </div>
            </div>
          {/if}
        </div>

        <div class="group-label">陰影角度、模糊與深度</div>
        <div class="settings-group card-surface">
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">啟用方向陰影</span>
            </div>
            <span class="ios-switch" class:on={clockConfig.shadowEnabled}>
              <input
                type="checkbox"
                checked={clockConfig.shadowEnabled}
                onchange={(e) => onUpdateClock({ shadowEnabled: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>

          {#if clockConfig.shadowEnabled}
            <div class="color-row">
              <span class="row-title">陰影顏色</span>
              <input
                type="color"
                class="color-picker"
                value={clockConfig.shadowColor}
                oninput={(e) => onUpdateClock({ shadowColor: e.currentTarget.value })}
              />
            </div>

            <div class="slider-row">
              <div class="slider-top">
                <span class="row-title">陰影角度</span>
                <span class="row-val t-num">{Math.round(clockConfig.shadowAngle)}°</span>
              </div>
              <input
                type="range"
                min="0"
                max="360"
                step="5"
                value={clockConfig.shadowAngle}
                oninput={(e) => onUpdateClock({ shadowAngle: parseFloat(e.currentTarget.value) })}
              />
            </div>

            <div class="slider-row">
              <div class="slider-top">
                <span class="row-title">陰影深度 (位移距離)</span>
                <span class="row-val t-num">{Math.round(clockConfig.shadowDepth)}px</span>
              </div>
              <input
                type="range"
                min="0"
                max="20"
                step="1"
                value={clockConfig.shadowDepth}
                oninput={(e) => onUpdateClock({ shadowDepth: parseFloat(e.currentTarget.value) })}
              />
            </div>

            <div class="slider-row">
              <div class="slider-top">
                <span class="row-title">陰影模糊半徑</span>
                <span class="row-val t-num">{Math.round(clockConfig.shadowBlur)}px</span>
              </div>
              <input
                type="range"
                min="0"
                max="36"
                step="1"
                value={clockConfig.shadowBlur}
                oninput={(e) => onUpdateClock({ shadowBlur: parseFloat(e.currentTarget.value) })}
              />
            </div>
          {/if}
        </div>
      {/if}

      <!-- Per-widget Appearance Override -->
      <div class="group-label">背景模式與共用外觀覆寫（毛玻璃 / 半透明 / 全透明光暈）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">獨立覆寫時鐘外觀</span>
            <span class="row-sub">
              {clockConfig.overrides.enabled
                ? '目前使用時鐘專屬主題、毛玻璃或全透明光暈'
                : '關閉時自動與天氣、日曆保持一致'}
            </span>
          </div>
          <span class="ios-switch" class:on={clockConfig.overrides.enabled}>
            <input
              type="checkbox"
              checked={clockConfig.overrides.enabled}
              onchange={(e) => toggleOverrides(e.currentTarget.checked)}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if clockConfig.overrides.enabled}
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">此視窗獨立置頂</span>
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

      {#if clockConfig.overrides.enabled}
        <AppearanceControls
          values={effectiveAppearance}
          hoverFadeScope={globalSettings.hoverFadeScope ?? 'single'}
          compact={true}
          onChange={(patch) => updateOverrideFields(patch)}
          onChangeHoverFadeScope={handleChangeHoverFadeScope}
        />
      {/if}
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 60;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    border: 1px solid var(--border-outer);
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
    padding-bottom: 12px;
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
    flex-shrink: 0;
  }

  .global-banner:hover,
  .quick-launch-btn:hover,
  .style-card:hover,
  .chip-btn:hover {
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

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .style-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    flex-shrink: 0;
  }

  .style-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 8px 10px;
    text-align: left;
    font-family: inherit;
    cursor: pointer;
    border: 1.5px solid var(--border-inner);
    transition: border-color 140ms ease, background 140ms ease;
  }

  .style-card.selected {
    border-color: var(--accent-primary);
    background: var(--accent-soft);
  }

  .st-name {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .st-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .preset-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    flex-shrink: 0;
  }

  .chip-btn,
  .mini-pill {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, color 130ms ease;
  }

  .chip-btn:hover,
  .mini-pill:hover {
    color: var(--text-primary);
    border-color: var(--accent-primary);
  }

  .settings-group {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .form-pad {
    padding: 9px 11px;
    gap: 8px;
  }

  .preset-mini {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .switch-row,
  .seg-setting-row,
  .slider-row,
  .color-row,
  .field-row {
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .switch-row:last-child,
  .seg-setting-row:last-child,
  .slider-row:last-child,
  .color-row:last-child,
  .field-row:last-child {
    border-bottom: none;
  }

  .compact-switch {
    padding: 4px 0;
    border-bottom: none;
  }

  .switch-row,
  .seg-setting-row,
  .color-row,
  .field-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .switch-row {
    cursor: pointer;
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

  .swatches {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .color-dot {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    padding: 0;
  }

  .color-dot.active {
    border-color: #ffffff;
    box-shadow: 0 0 0 1.5px var(--accent-primary);
  }

  .color-picker {
    width: 24px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--border-outer);
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .mini-range {
    width: 96px;
  }

  .field-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .text-input,
  .select-input {
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    outline: none;
  }

  .select-input {
    font-family: inherit;
    max-width: 205px;
  }

  .select-input option {
    background: #141923;
    color: #f4f7fb;
  }

  .text-input:focus,
  .select-input:focus {
    border-color: var(--accent-primary);
  }

  .seg-pills {
    display: inline-flex;
    flex-shrink: 0;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .seg-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 8px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
  }

  .seg-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .follow-pill {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
  }

  .follow-pill.active {
    border-color: transparent;
  }

  .slider-row {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .slider-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .row-val {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--accent-primary);
  }

  input[type='range'] {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    outline: none;
    cursor: pointer;
  }

  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--accent-primary);
    border: 2px solid var(--surface-elevated);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    cursor: pointer;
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
</style>
