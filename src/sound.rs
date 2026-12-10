use std::sync::OnceLock;

const SAMPLE_RATE: u32 = 44_100;

static ALARM_WAV: OnceLock<Vec<u8>> = OnceLock::new();

/// Synthesize a crisp 3-note ascending alert chime as a mono 16-bit 44.1 kHz WAV buffer.
pub fn build_alarm_wav() -> Vec<u8> {
    let notes: [(f32, f32, f32); 3] = [
        (0.00, 0.19, 1046.50), // C6
        (0.14, 0.22, 1318.51), // E6
        (0.28, 0.36, 1567.98), // G6
    ];
    let total_secs = 0.68;
    let total_samples = (SAMPLE_RATE as f32 * total_secs) as usize;
    let mut pcm = vec![0.0_f32; total_samples];

    for (start_s, dur_s, freq) in notes {
        let start_i = (start_s * SAMPLE_RATE as f32) as usize;
        let len_i = (dur_s * SAMPLE_RATE as f32) as usize;
        let attack_i = (0.006 * SAMPLE_RATE as f32).max(1.0) as usize;
        for k in 0..len_i {
            let idx = start_i + k;
            if idx >= total_samples {
                break;
            }
            let t = k as f32 / SAMPLE_RATE as f32;
            let attack = if k < attack_i {
                k as f32 / attack_i as f32
            } else {
                1.0
            };
            let decay = (-t * 9.5).exp();
            let tone = 0.78 * (2.0 * std::f32::consts::PI * freq * t).sin()
                + 0.22 * (2.0 * std::f32::consts::PI * (freq * 2.0) * t).sin();
            pcm[idx] += 0.38 * attack * decay * tone;
        }
    }

    let data_bytes = (total_samples * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes()); // PCM fmt chunk size
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // Byte rate
    wav.extend_from_slice(&2_u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for s in pcm {
        let clamped = s.clamp(-0.95, 0.95);
        let sample_i16 = (clamped * i16::MAX as f32) as i16;
        wav.extend_from_slice(&sample_i16.to_le_bytes());
    }
    wav
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundA(
        psz_sound: *const u8,
        hmod: *mut core::ffi::c_void,
        fdw_sound: u32,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBeep(u_type: u32) -> i32;
}

/// Play the price alarm chime asynchronously without blocking the UI thread.
pub fn play_alarm_sound() {
    #[cfg(windows)]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;

        let wav = ALARM_WAV.get_or_init(build_alarm_wav);
        unsafe {
            let ok = PlaySoundA(
                wav.as_ptr(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
            if ok == 0 {
                let _ = MessageBeep(0x0000_0040);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alarm_wav_has_valid_header_and_audible_samples() {
        let wav = build_alarm_wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");

        let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
        assert_eq!(wav.len(), 44 + data_len);
        assert!(data_len > 40_000);

        let peak = wav[44..]
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(peak > 3_000, "alarm waveform peak too quiet: {peak}");
    }
}
