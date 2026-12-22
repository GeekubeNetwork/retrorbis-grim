// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! high precision frame pacer (QueryPerformanceCounter + timeBeginPeriod(1), sleep + short active wait)
//! for even times between frames: no jumps of the VRR/OLED monitor frequency (flicker). Pure logic here, Windows calls in win.rs.

/// tick of the counter for frame (0 = pacer off)
pub fn period_ticks(freq: i64, cap: u32) -> i64 {
    if cap == 0 || freq <= 0 { 0 } else { freq / cap as i64 }
}

/// Computes the next deadline after delivering a frame: fixed grid step (no drift); if the game fell
/// behind by more than one period (loading stall), restarts from now without catch-up bursts.
pub fn advance(next: i64, now: i64, period: i64) -> i64 {
    if period <= 0 {
        return 0;
    }
    // Also resync from now if the deadline is more than one period ahead (e.g. FPS cap raised
    // from 30 to 120 in F10: otherwise the grid stays ahead and stops pacing until caught up).
    if next == 0 || now - next > period || next - now > period {
        now + period
    } else {
        next + period
    }
}

/// FPS counter. Exponential moving average of the time between frames with constant ~0.5 s (independent of the fps):
/// prev_ms = previous EMA (0 = none), dt_ms = latest interval. Invalid intervals (<= 0, > 1 s, NaN) are ignored.
pub fn fps_smooth(prev_ms: f32, dt_ms: f32) -> f32 {
    if !(dt_ms > 0.0) || dt_ms > 1000.0 {
        return prev_ms;
    }
    if !(prev_ms > 0.0) {
        return dt_ms;
    }
    let a = 1.0 - (-dt_ms / 500.0).exp();
    prev_ms + a * (dt_ms - prev_ms)
}

/// Sleep budget for `rem` ticks: ms to sleep (leaving ~1.5 ms margin for busy-wait), 0 = busy-wait only.
pub fn sleep_ms(rem: i64, freq: i64) -> u32 {
    if rem <= 0 || freq <= 0 {
        return 0;
    }
    let us = rem * 1_000_000 / freq;
    if us > 2000 { ((us - 1500) / 1000) as u32 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pacer_grid_and_catchup() {
        let f = 10_000_000;
        assert_eq!(period_ticks(f, 120), 83_333);
        assert_eq!(period_ticks(f, 0), 0);
        let p = period_ticks(f, 120);
        let mut next = advance(0, 1000, p);
        assert_eq!(next, 1000 + p);
        for _ in 0..1000 {
            let n2 = advance(next, next + 10, p);
            assert_eq!(n2, next + p);
            next = n2;
        }
        assert_eq!(advance(next, next + 5 * p, p), next + 6 * p);
        assert_eq!(sleep_ms(p, f), 6);
        // Deadline more than one period ahead (cap raised 30 -> 120) -> resync.
        let p30 = period_ticks(f, 30);
        let next30 = 1_000_000 + p30;            // next deadline at 30 FPS cap (33 ms ahead)
        let now = 1_000_000 + p;                 // a frame after a cap 120
        assert!(next30 - now > p);
        assert_eq!(advance(next30, now, p), now + p);
        assert_eq!(advance(now + 4 * p, now, p), now + p);   // far ahead: resync
        assert_eq!(advance(now + p, now + 10, p), now + 2 * p); // one period ahead: normal grid
        assert_eq!(advance(now + 2, now, p), now + p + 2);      // as soon as ahead: normal grid
        assert_eq!(sleep_ms(15_000, f), 0);
        assert_eq!(sleep_ms(-5, f), 0);
    }

    #[test]
    fn fps_counter_smoothing() {
        // Starts from first interval, converges toward new cadence in ~0.5 s, ignores invalid intervals.
        assert_eq!(fps_smooth(0.0, 8.333), 8.333);
        let mut m = 8.333f32;          // 120 fps
        for _ in 0..15 { m = fps_smooth(m, 33.333); }   // ~0,5 s a 30 fps
        assert!(m > 20.0 && m < 26.0, "{}", m);          // roughly 1 - 1/e of the step
        for _ in 0..200 { m = fps_smooth(m, 33.333); }
        assert!((m - 33.333).abs() < 0.05, "{}", m);
        assert_eq!(fps_smooth(m, 0.0), m);
        assert_eq!(fps_smooth(m, 5000.0), m);
        assert_eq!(fps_smooth(m, f32::NAN), m);
        let fps = 1000.0 / m;
        assert!((fps - 30.0).abs() < 0.1);
    }
}
