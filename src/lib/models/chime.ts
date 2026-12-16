/**
 * Lightweight zero-asset Web Audio API synthesized chime utility for
 * desktop clock alarms and countdown timers.
 */

export type ChimeKind = 'alarm' | 'timer';

let sharedCtx: AudioContext | null = null;
let repeatTimer: ReturnType<typeof setInterval> | null = null;
let autoStopTimer: ReturnType<typeof setTimeout> | null = null;

function getAudioContext(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  try {
    const AudioCtx =
      window.AudioContext ??
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;
    if (!sharedCtx || sharedCtx.state === 'closed') {
      sharedCtx = new AudioCtx();
    }
    if (sharedCtx.state === 'suspended') {
      void sharedCtx.resume().catch(() => {});
    }
    return sharedCtx;
  } catch {
    return null;
  }
}

function scheduleBellNote(
  ctx: AudioContext,
  freqHz: number,
  startAt: number,
  durationSec: number,
  peakGain: number,
) {
  const osc = ctx.createOscillator();
  const overtone = ctx.createOscillator();
  const gain = ctx.createGain();
  const overtoneGain = ctx.createGain();

  osc.type = 'sine';
  osc.frequency.setValueAtTime(freqHz, startAt);

  // Subtle 2nd harmonic triangle adds a warm bell/marimba shimmer
  overtone.type = 'triangle';
  overtone.frequency.setValueAtTime(freqHz * 2, startAt);

  gain.gain.setValueAtTime(0.0001, startAt);
  gain.gain.linearRampToValueAtTime(peakGain, startAt + 0.014);
  gain.gain.exponentialRampToValueAtTime(0.0006, startAt + durationSec);

  overtoneGain.gain.setValueAtTime(0.0001, startAt);
  overtoneGain.gain.linearRampToValueAtTime(peakGain * 0.22, startAt + 0.01);
  overtoneGain.gain.exponentialRampToValueAtTime(0.0004, startAt + durationSec * 0.6);

  osc.connect(gain);
  overtone.connect(overtoneGain);
  overtoneGain.connect(gain);
  gain.connect(ctx.destination);

  osc.start(startAt);
  overtone.start(startAt);
  osc.stop(startAt + durationSec + 0.04);
  overtone.stop(startAt + durationSec + 0.04);

  osc.onended = () => {
    try {
      osc.disconnect();
      overtone.disconnect();
      overtoneGain.disconnect();
      gain.disconnect();
    } catch {
      // Ignore already disconnected nodes
    }
  };
}

/** Play a pleasant 3-note synthesized bell/marimba arpeggio once. Fails silently if unavailable. */
export function playAlertChime(kind: ChimeKind): void {
  const ctx = getAudioContext();
  if (!ctx) return;

  try {
    const t0 = ctx.currentTime + 0.02;
    if (kind === 'alarm') {
      // Warm bright C5 -> E5 -> G5 bell arpeggio
      const notes = [523.25, 659.25, 783.99];
      notes.forEach((freq, idx) => {
        scheduleBellNote(ctx, freq, t0 + idx * 0.16, 0.72, 0.22);
      });
    } else {
      // Crisp gentle F5 -> A5 -> C6 marimba chime
      const notes = [698.46, 880.0, 1046.5];
      notes.forEach((freq, idx) => {
        scheduleBellNote(ctx, freq, t0 + idx * 0.13, 0.56, 0.2);
      });
    }
  } catch {
    // Fail silently if audio hardware or autoplay policy blocks playback
  }
}

/** Start repeating the alert chime until `stopRepeatingChime()` is called (auto-stops after 5 minutes). */
export function startRepeatingChime(kind: ChimeKind): void {
  stopRepeatingChime();
  playAlertChime(kind);
  const periodMs = kind === 'alarm' ? 2100 : 1750;
  repeatTimer = setInterval(() => {
    playAlertChime(kind);
  }, periodMs);
  autoStopTimer = setTimeout(() => {
    stopRepeatingChime();
  }, 5 * 60 * 1000);
}

/** Stop any active repeating chime immediately. */
export function stopRepeatingChime(): void {
  if (repeatTimer !== null) {
    clearInterval(repeatTimer);
    repeatTimer = null;
  }
  if (autoStopTimer !== null) {
    clearTimeout(autoStopTimer);
    autoStopTimer = null;
  }
}
