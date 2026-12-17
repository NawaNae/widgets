<script lang="ts">
  import './lib/styles/themes.css';
  import WeatherWidget from './lib/views/weather/WeatherWidget.svelte';
  import CalendarWidget from './lib/views/calendar/CalendarWidget.svelte';
  import ClockWidget from './lib/views/clock/ClockWidget.svelte';
  import MarketWidget from './lib/views/market/MarketWidget.svelte';
  import TickerWindow from './lib/views/market/TickerWindow.svelte';
  import GlobalSettingsCenter from './lib/views/settings/GlobalSettingsCenter.svelte';
  import AlertPopupWindow from './lib/views/shared/AlertPopupWindow.svelte';

  const viewRole =
    typeof window !== 'undefined'
      ? new URLSearchParams(window.location.search).get('view') ?? 'weather'
      : 'weather';
</script>

{#if viewRole === 'settings-center'}
  <GlobalSettingsCenter />
{:else if viewRole === 'alert'}
  <AlertPopupWindow />
{:else if viewRole === 'calendar'}
  <CalendarWidget />
{:else if viewRole === 'clock'}
  <ClockWidget />
{:else if viewRole === 'market'}
  <MarketWidget />
{:else if viewRole === 'ticker'}
  <TickerWindow />
{:else}
  <WeatherWidget />
{/if}
