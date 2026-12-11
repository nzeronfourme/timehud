//! Chime synthesis. The bell is generated as an in-memory WAV so the binary
//! ships without audio assets and playback needs no decoder.

const SAMPLE_RATE: u32 = 44_100;

fn hz(note: u32) -> f64 {
    // Rising arpeggio: A5, D6, E6, G6.
    [880.0, 1174.66, 1318.51, 1567.98]
        .get(note as usize)
        .copied()
        .unwrap_or(880.0)
}

fn render_strike(out: &mut [f32], start: usize, freq: f64) {
    let len = (SAMPLE_RATE as f64 * 0.9) as usize;
    for i in 0..len {
        let idx = start + i;
        if idx >= out.len() {
            break;
        }
        let t = i as f64 / SAMPLE_RATE as f64;
        // Bell: fundamental plus two partials, exponential decay.
        let env = (-t * 4.2).exp() * (1.0 - (-t * 900.0).exp());
        let s = (std::f64::consts::TAU * freq * t).sin() * 0.55
            + (std::f64::consts::TAU * freq * 2.01 * t).sin() * 0.24
            + (std::f64::consts::TAU * freq * 3.02 * t).sin() * 0.10;
        out[idx] += (s * env * 0.42) as f32;
    }
}

fn wav_bytes(strikes: u32, volume: f32) -> Vec<u8> {
    let strikes = strikes.clamp(1, 4);
    let gain = volume.clamp(0.0, 1.0);
    let gap = (SAMPLE_RATE as f64 * 0.42) as usize;
    let total = gap * strikes as usize + SAMPLE_RATE as usize / 2;
    let mut samples = vec![0.0f32; total];

    for i in 0..strikes {
        render_strike(&mut samples, i as usize * gap, hz(i));
    }

    let mut data = Vec::with_capacity(total * 2);
    let peak = samples.iter().fold(0.0f32, |acc, s| acc.max(s.abs()));
    let norm = if peak > 0.99 { 0.99 / peak } else { 1.0 };
    for s in &samples {
        let v = (s * norm * gain * i16::MAX as f32) as i16;
        data.extend_from_slice(&v.to_le_bytes());
    }

    let mut wav = Vec::with_capacity(data.len() + 44);
    let data_len = data.len() as u32;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

/// Renders and plays on a detached thread. Synchronous playback keeps the WAV
/// buffer alive for the whole sound without any global cache.
pub fn play_strikes(strikes: u32, volume: f32) {
    if strikes == 0 || volume <= 0.005 {
        return;
    }
    std::thread::spawn(move || {
        let wav = wav_bytes(strikes, volume);
        #[cfg(windows)]
        crate::win::play_sound_blocking(&wav);
        #[cfg(not(windows))]
        let _ = wav;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_lengths_are_consistent() {
        let wav = wav_bytes(2, 0.6);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        let riff = u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff + 8, wav.len());
        let data = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
        assert_eq!(data + 44, wav.len());
    }

    #[test]
    fn strikes_are_bounded() {
        assert_eq!(wav_bytes(0, 0.6).len(), wav_bytes(1, 0.6).len());
        assert_eq!(wav_bytes(9, 0.6).len(), wav_bytes(4, 0.6).len());
    }

    #[test]
    fn volume_scales_amplitude() {
        let quiet = wav_bytes(1, 0.1);
        let loud = wav_bytes(1, 1.0);
        let peak = |wav: &[u8]| {
            wav[44..]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
                .max()
                .unwrap_or(0)
        };
        assert!(peak(&quiet) < peak(&loud) / 4);
        assert!(peak(&quiet) > 0);
    }
}
