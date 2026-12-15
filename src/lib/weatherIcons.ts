/**
 * Crisp inline vector weather & alert glyphs mapped to Taiwan CWA WeatherCode (01..42)
 * Zero external font/icon bloat — crisp at every DPI and ARM/Linux/Windows/macOS platform.
 */

export function getWeatherSvg(code: string, isNight = false): string {
  const n = parseInt(code, 10) || 4;

  // 01: Clear / Sunny
  if (n === 1) {
    return isNight
      ? `<svg viewBox="0 0 32 32" fill="none"><path d="M21.5 18.8A8.5 8.5 0 0 1 13.2 10.5a8.5 8.5 0 0 1 .9-3.8A9 9 0 1 0 25.3 17.9a8.5 8.5 0 0 1-3.8.9Z" fill="#FDE68A" stroke="#F59E0B" stroke-width="1.4" stroke-linejoin="round"/></svg>`
      : `<svg viewBox="0 0 32 32" fill="none"><circle cx="16" cy="16" r="6.2" fill="#FBBF24"/><g stroke="#FBBF24" stroke-width="2" stroke-linecap="round"><line x1="16" y1="4.2" x2="16" y2="7"/><line x1="16" y1="25" x2="16" y2="27.8"/><line x1="4.2" y1="16" x2="7" y2="16"/><line x1="25" y1="16" x2="27.8" y2="16"/><line x1="7.7" y1="7.7" x2="9.7" y2="9.7"/><line x1="22.3" y1="22.3" x2="24.3" y2="24.3"/><line x1="24.3" y1="7.7" x2="22.3" y2="9.7"/><line x1="9.7" y1="22.3" x2="7.7" y2="24.3"/></g></svg>`;
  }

  // 02-03: Partly cloudy
  if (n === 2 || n === 3) {
    return isNight
      ? `<svg viewBox="0 0 32 32" fill="none"><path d="M20 7.2a5.5 5.5 0 0 0 5.3 7.3A5.8 5.8 0 1 1 20 7.2Z" fill="#FDE68A"/><path d="M10.5 24.5h11.8a4.2 4.2 0 0 0 .5-8.4 5.8 5.8 0 0 0-11.2-1.4 4.8 4.8 0 0 0-1.1 9.8Z" fill="currentColor" fill-opacity="0.88"/></svg>`
      : `<svg viewBox="0 0 32 32" fill="none"><circle cx="20.5" cy="11.5" r="4.8" fill="#FBBF24"/><path d="M9.5 24.5h12a4.3 4.3 0 0 0 .4-8.6 6 6 0 0 0-11.4-1.3 4.8 4.8 0 0 0-1 9.9Z" fill="currentColor" fill-opacity="0.9"/></svg>`;
  }

  // 04-07: Cloudy / Overcast
  if (n >= 4 && n <= 7) {
    return `<svg viewBox="0 0 32 32" fill="none"><path d="M12 13.5a5 5 0 0 1 9.5-1.2 3.8 3.8 0 0 1 4.2 3.8c0 2-1.5 3.6-3.5 3.8" stroke="currentColor" stroke-opacity="0.45" stroke-width="2" stroke-linecap="round"/><path d="M9.2 24.2h12.6a4.4 4.4 0 0 0 .4-8.8 6 6 0 0 0-11.5-1.2 4.9 4.9 0 0 0-1.5 10Z" fill="currentColor" fill-opacity="0.85"/></svg>`;
  }

  // 15-18, 21-22, 33-36, 41: Thunderstorms
  if ([15, 16, 17, 18, 21, 22, 33, 34, 35, 36, 41].includes(n)) {
    return `<svg viewBox="0 0 32 32" fill="none"><path d="M9 20.5h13.5a4 4 0 0 0 .4-8 5.6 5.6 0 0 0-10.7-1.1 4.5 4.5 0 0 0-3.2 9.1Z" fill="currentColor" fill-opacity="0.85"/><path d="M17.2 19.5 13.5 25h3l-1.3 4.5 4.6-6h-3.1l1.5-4Z" fill="#FBBF24"/></svg>`;
  }

  // 24-28: Fog
  if (n >= 24 && n <= 28) {
    return `<svg viewBox="0 0 32 32" fill="none"><path d="M9.5 18.5h13a3.8 3.8 0 0 0 .4-7.6 5.3 5.3 0 0 0-10.2-1 4.2 4.2 0 0 0-3.2 8.6Z" fill="currentColor" fill-opacity="0.72"/><g stroke="currentColor" stroke-opacity="0.65" stroke-width="2" stroke-linecap="round"><line x1="7" y1="22.5" x2="25" y2="22.5"/><line x1="10" y1="26.5" x2="22" y2="26.5"/></g></svg>`;
  }

  // 23, 37, 42: Snow / Sleet
  if ([23, 37, 42].includes(n)) {
    return `<svg viewBox="0 0 32 32" fill="none"><path d="M9 20h13.5a4 4 0 0 0 .4-8 5.6 5.6 0 0 0-10.7-1.1A4.5 4.5 0 0 0 9 20Z" fill="currentColor" fill-opacity="0.82"/><g fill="#93C5FD"><circle cx="12" cy="24.5" r="1.6"/><circle cx="16.5" cy="26.5" r="1.6"/><circle cx="21" cy="24.5" r="1.6"/></g></svg>`;
  }

  // Rain (08-14, 19-20, 29-32, 38-39)
  return `<svg viewBox="0 0 32 32" fill="none"><path d="M9 20h13.5a4 4 0 0 0 .4-8 5.6 5.6 0 0 0-10.7-1.1A4.5 4.5 0 0 0 9 20Z" fill="currentColor" fill-opacity="0.88"/><g stroke="#60A5FA" stroke-width="2" stroke-linecap="round"><line x1="12" y1="22.8" x2="10.6" y2="27.2"/><line x1="16.8" y1="22.8" x2="15.4" y2="27.2"/><line x1="21.5" y1="22.8" x2="20.1" y2="27.2"/></g></svg>`;
}

export function getAlertSvg(eventOrHeadline: string): string {
  const s = eventOrHeadline;
  if (s.includes('颱風')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="10" cy="10" r="3"/><path d="M10 3a7 7 0 0 1 6.5 4.5M10 17a7 7 0 0 1-6.5-4.5"/></svg>`;
  }
  if (s.includes('強風') || s.includes('風')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M3 7.5h9.5a2 2 0 1 0-2-2"/><path d="M3 11h12a2.2 2.2 0 1 1-2.2 2.2"/><path d="M3 14.5h6"/></svg>`;
  }
  if (s.includes('豪雨') || s.includes('大雨') || s.includes('雷雨') || s.includes('雨')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M5.5 12.5h9a2.8 2.8 0 0 0 .3-5.6 4 4 0 0 0-7.7-.8A3.2 3.2 0 0 0 5.5 12.5Z"/><path d="M7.5 15.2 6.8 17.5M10.5 15.2 9.8 17.5M13.5 15.2 12.8 17.5"/></svg>`;
  }
  if (s.includes('低溫') || s.includes('寒')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M10 2.8v14.4M3.8 6.4l12.4 7.2M16.2 6.4 3.8 13.6"/></svg>`;
  }
  if (s.includes('高溫') || s.includes('熱')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M10 3v9.2a2.8 2.8 0 1 0 2.8 2.8A2.8 2.8 0 0 0 10 12.2"/><circle cx="10" cy="14.5" r="1.4" fill="currentColor"/></svg>`;
  }
  if (s.includes('濃霧') || s.includes('霧')) {
    return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M3 7h14M4.5 10.5h11M3 14h14"/></svg>`;
  }
  // General warning triangle
  return `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"><path d="M10 3.2 17.4 16H2.6L10 3.2Z"/><line x1="10" y1="8.2" x2="10" y2="11.6"/><circle cx="10" cy="14" r="0.6" fill="currentColor"/></svg>`;
}

export function getAqiColor(aqi: number): string {
  if (aqi <= 50) return 'var(--status-good)';
  if (aqi <= 100) return 'var(--status-moderate)';
  if (aqi <= 150) return 'var(--status-sensitive)';
  if (aqi <= 200) return 'var(--status-unhealthy)';
  return 'var(--status-purple)';
}
