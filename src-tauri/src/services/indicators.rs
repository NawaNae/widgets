//! Pure deterministic technical indicator calculations (MA, VWAP, KD(9,3,3), MACD(12,26,9)).
//! Zero I/O, zero panics, 1:1 aligned output vectors for Canvas rendering.

use crate::models::{IndicatorBundle, MaSeries, OhlcvBar};

const STANDARD_MA_PERIODS: &[u16] = &[5, 10, 20, 60, 120, 240];

/// O(N) simple moving average aligned 1:1 with `values`.
pub fn compute_sma(values: &[f64], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    if period == 0 || n == 0 {
        return vec![None; n];
    }
    let mut out = vec![None; n];
    let mut sum = 0.0;
    for i in 0..n {
        sum += values[i];
        if i >= period {
            sum -= values[i - period];
        }
        if i + 1 >= period {
            out[i] = Some(sum / (period as f64));
        }
    }
    out
}

/// Standard Exponential Moving Average seeded with the initial SMA over `period` bars.
pub fn compute_ema(values: &[f64], period: usize) -> Vec<Option<f64>> {
    let n = values.len();
    if period == 0 || n < period {
        return vec![None; n];
    }
    let mut out = vec![None; n];
    let k = 2.0 / (period as f64 + 1.0);
    let seed: f64 = values[..period].iter().sum::<f64>() / (period as f64);
    let mut ema = seed;
    out[period - 1] = Some(ema);
    for i in period..n {
        ema = (values[i] - ema) * k + ema;
        out[i] = Some(ema);
    }
    out
}

/// Intraday cumulative Volume-Weighted Average Price (falls back to running average close for
/// indices that report zero volume).
pub fn compute_vwap(bars: &[OhlcvBar]) -> Vec<Option<f64>> {
    let mut out = Vec::with_capacity(bars.len());
    let mut cum_pv = 0.0;
    let mut cum_vol = 0.0;
    let mut cum_close = 0.0;

    for (i, bar) in bars.iter().enumerate() {
        let typical = (bar.high + bar.low + bar.close) / 3.0;
        let v = bar.volume as f64;
        cum_pv += typical * v;
        cum_vol += v;
        cum_close += bar.close;

        if cum_vol > 0.0 {
            out.push(Some(cum_pv / cum_vol));
        } else {
            out.push(Some(cum_close / ((i + 1) as f64)));
        }
    }
    out
}

/// Taiwan standard Stochastic KD(9, 3, 3):
/// `RSV = (C - L9) / (H9 - L9) * 100`, `K_t = 2/3 * K_{t-1} + 1/3 * RSV_t`, `D_t = 2/3 * D_{t-1} + 1/3 * K_t`.
pub fn compute_kd(bars: &[OhlcvBar], period: usize) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = bars.len();
    if period == 0 || n == 0 {
        return (vec![None; n], vec![None; n]);
    }
    let mut ks = vec![None; n];
    let mut ds = vec![None; n];
    let mut prev_k = 50.0;
    let mut prev_d = 50.0;

    for i in 0..n {
        if i + 1 < period {
            continue;
        }
        let window = &bars[(i + 1 - period)..=i];
        let mut high_n = f64::NEG_INFINITY;
        let mut low_n = f64::INFINITY;
        for b in window {
            if b.high > high_n {
                high_n = b.high;
            }
            if b.low < low_n {
                low_n = b.low;
            }
        }
        let span = high_n - low_n;
        let rsv = if span > 1e-12 {
            ((bars[i].close - low_n) / span * 100.0).clamp(0.0, 100.0)
        } else {
            50.0
        };
        let k = (prev_k * 2.0 + rsv) / 3.0;
        let d = (prev_d * 2.0 + k) / 3.0;
        prev_k = k;
        prev_d = d;
        ks[i] = Some(k);
        ds[i] = Some(d);
    }

    (ks, ds)
}

/// Standard MACD(12, 26, 9): `DIF = EMA12 - EMA26`, `DEA = EMA9(DIF)`, `OSC = DIF - DEA`.
pub fn compute_macd(
    closes: &[f64],
    fast: usize,
    slow: usize,
    signal: usize,
) -> (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = closes.len();
    if n < slow || fast == 0 || slow == 0 || signal == 0 {
        return (vec![None; n], vec![None; n], vec![None; n]);
    }

    let ema_fast = compute_ema(closes, fast);
    let ema_slow = compute_ema(closes, slow);

    let mut dif = vec![None; n];
    let mut dif_compact: Vec<f64> = Vec::with_capacity(n);
    let mut dif_indices: Vec<usize> = Vec::with_capacity(n);

    for i in 0..n {
        if let (Some(f), Some(s)) = (ema_fast[i], ema_slow[i]) {
            let v = f - s;
            dif[i] = Some(v);
            dif_compact.push(v);
            dif_indices.push(i);
        }
    }

    let dea_compact = compute_ema(&dif_compact, signal);
    let mut dea = vec![None; n];
    let mut osc = vec![None; n];
    for (compact_idx, &orig_idx) in dif_indices.iter().enumerate() {
        if let (Some(dif_v), Some(dea_v)) = (dif[orig_idx], dea_compact[compact_idx]) {
            dea[orig_idx] = Some(dea_v);
            osc[orig_idx] = Some(dif_v - dea_v);
        }
    }

    (dif, dea, osc)
}

/// Compute the full indicator bundle for a slice of OHLCV bars.
pub fn compute_indicator_bundle(bars: &[OhlcvBar], is_intraday: bool) -> IndicatorBundle {
    let closes: Vec<f64> = bars.iter().map(|b| b.close).collect();
    let volumes: Vec<f64> = bars.iter().map(|b| b.volume as f64).collect();

    let mas = if is_intraday {
        Vec::new()
    } else {
        STANDARD_MA_PERIODS
            .iter()
            .map(|&p| MaSeries {
                period: p,
                values: compute_sma(&closes, p as usize),
            })
            .collect()
    };

    let vol_ma5 = compute_sma(&volumes, 5);
    let vwap = if is_intraday {
        compute_vwap(bars)
    } else {
        vec![None; bars.len()]
    };
    let (kd_k, kd_d) = compute_kd(bars, 9);
    let (macd_dif, macd_dea, macd_osc) = compute_macd(&closes, 12, 26, 9);

    IndicatorBundle {
        mas,
        vol_ma5,
        vwap,
        kd_k,
        kd_d,
        macd_dif,
        macd_dea,
        macd_osc,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bars(closes: &[f64]) -> Vec<OhlcvBar> {
        closes
            .iter()
            .enumerate()
            .map(|(i, &c)| OhlcvBar {
                timestamp: 1_700_000_000 + (i as i64) * 86400,
                label: format!("D{}", i + 1),
                open: c - 0.5,
                high: c + 1.5,
                low: c - 1.5,
                close: c,
                volume: 1000 + (i as u64) * 100,
            })
            .collect()
    }

    #[test]
    fn sma_matches_hand_calculated_values() {
        let vals = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let ma3 = compute_sma(&vals, 3);
        assert_eq!(ma3[0], None);
        assert_eq!(ma3[1], None);
        assert!((ma3[2].expect("ma3[2]") - 20.0).abs() < 1e-9);
        assert!((ma3[3].expect("ma3[3]") - 30.0).abs() < 1e-9);
        assert!((ma3[4].expect("ma3[4]") - 40.0).abs() < 1e-9);
    }

    #[test]
    fn kd_stays_bounded_and_rises_on_uptrend() {
        let prices: Vec<f64> = (0..25).map(|i| 100.0 + (i as f64) * 2.0).collect();
        let bars = sample_bars(&prices);
        let (k, d) = compute_kd(&bars, 9);
        assert!(k[7].is_none());
        let k_last = k[24].expect("k24");
        let d_last = d[24].expect("d24");
        assert!(k_last > 80.0 && k_last <= 100.0);
        assert!(d_last > 70.0 && d_last <= 100.0);
        assert!(k_last >= d_last);
    }

    #[test]
    fn macd_produces_positive_dif_on_steady_uptrend() {
        let prices: Vec<f64> = (0..50).map(|i| 100.0 + (i as f64) * 1.5).collect();
        let (dif, dea, osc) = compute_macd(&prices, 12, 26, 9);
        assert!(dif[24].is_none());
        assert!(dif[25].is_some());
        assert!(dea[33].is_some());
        let last_dif = dif[49].expect("dif49");
        let last_dea = dea[49].expect("dea49");
        let last_osc = osc[49].expect("osc49");
        assert!(last_dif > 0.0);
        assert!((last_osc - (last_dif - last_dea)).abs() < 1e-9);
    }

    #[test]
    fn vwap_weights_higher_volume_bars_more_heavily() {
        let bars = vec![
            OhlcvBar {
                timestamp: 1,
                label: "09:00".into(),
                open: 100.0,
                high: 100.0,
                low: 100.0,
                close: 100.0,
                volume: 100,
            },
            OhlcvBar {
                timestamp: 2,
                label: "09:01".into(),
                open: 110.0,
                high: 110.0,
                low: 110.0,
                close: 110.0,
                volume: 300,
            },
        ];
        let vwap = compute_vwap(&bars);
        assert!((vwap[0].expect("v0") - 100.0).abs() < 1e-9);
        assert!((vwap[1].expect("v1") - 107.5).abs() < 1e-9);
    }
}
