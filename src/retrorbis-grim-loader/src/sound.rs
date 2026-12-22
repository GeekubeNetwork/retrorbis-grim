// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! sound of the CRT Degauss, synthesised by us (no third-party audio file): relay `thunk` + 50 Hz hum
//! Synthesizes a ~1.3 s damped harmonic Degauss thump as 16-bit mono 22050 Hz PCM WAV in memory.

pub const RATE: u32 = 22050;
pub const DUR_S: f32 = 1.3;

/// Builds a complete WAV buffer (44-byte RIFF header + PCM samples) scaled by volume 0..1.
pub fn degauss_wav(volume: f32) -> Vec<u8> {
    let v = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
    let n = (RATE as f32 * DUR_S) as usize;
    let mut seed: u32 = 0x1234_5678;
    let mut pcm: Vec<i16> = Vec::with_capacity(n);
    let tau = std::f32::consts::TAU;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 9) as f32 / 4_194_304.0 - 1.0;
        // Initial low thump (90 Hz pitch drop) + short noise transient in the first 25 ms.
        let thunk = (tau * (90.0 - 40.0 * t.min(0.08)) * t).sin() * (-t / 0.045).exp() * 0.9 + noise * (-t / 0.006).exp() * 0.35;
        // degauss hum: 50 Hz + odd harmonics (`electric` hum), rises in 30 ms and fades out
        let env = (t / 0.03).min(1.0) * (-t / 0.38).exp() * (1.0 - (t / DUR_S).powi(4));
        let wob = 1.0 + 0.004 * (tau * 3.0 * t).sin();
        let hum = (tau * 50.0 * wob * t).sin() * 0.55 + (tau * 100.0 * t).sin() * 0.25 + (tau * 150.0 * t).sin() * 0.18 + (tau * 250.0 * t).sin() * 0.08;
        let s = (thunk + hum * env * 0.8).clamp(-1.0, 1.0) * v * 0.85;
        pcm.push((s * 32767.0) as i16);
    }
    let data_len = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&RATE.to_le_bytes());
    w.extend_from_slice(&(RATE * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    fn peak(w: &[u8]) -> i32 {
        w[44..].chunks(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as i32).abs()).max().unwrap_or(0)
    }
    #[test]
    fn degauss_wav_header_len_volume() {
        let w = degauss_wav(0.6);
        let n = (RATE as f32 * DUR_S) as usize;
        assert_eq!(w.len(), 44 + n * 2);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes([w[4], w[5], w[6], w[7]]) as usize, w.len() - 8);
        assert_eq!(u32::from_le_bytes([w[24], w[25], w[26], w[27]]), RATE);
        assert_eq!(u16::from_le_bytes([w[34], w[35]]), 16);
        assert_eq!(u32::from_le_bytes([w[40], w[41], w[42], w[43]]) as usize, n * 2);
        assert!(w.len() < 64 * 1024, "compact: ~57 KB in memory");
        let p6 = peak(&w);
        let p3 = peak(&degauss_wav(0.3));
        assert!(p6 > 8000 && p6 <= (0.6 * 0.85 * 32767.0) as i32 + 1, "picco {}", p6);
        assert!((p3 as f32 / p6 as f32 - 0.5).abs() < 0.02, "volume scales samples");
        assert_eq!(peak(&degauss_wav(0.0)), 0);
        assert_eq!(peak(&degauss_wav(f32::NAN)), 0);
        assert_eq!(degauss_wav(7.0), degauss_wav(1.0), "volume clamped to 1");
    }
}
