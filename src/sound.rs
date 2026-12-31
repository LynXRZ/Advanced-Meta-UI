use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AlarmSoundKind {
    #[default]
    Chime,
    Bell,
    Pulse,
    Siren,
    Soft,
}

impl AlarmSoundKind {
    pub const ALL: [AlarmSoundKind; 5] = [
        AlarmSoundKind::Chime,
        AlarmSoundKind::Bell,
        AlarmSoundKind::Pulse,
        AlarmSoundKind::Siren,
        AlarmSoundKind::Soft,
    ];

    pub fn label(self, lang: crate::i18n::Language) -> &'static str {
        lang.pick(match self {
            AlarmSoundKind::Chime => [
                "Chime",
                "Zil",
                "Glockenspiel",
                "Carillon",
                "Campanilla",
                "Campanello",
                "Carrilhão",
                "झंकार",
                "Перезвон",
                "جھنکار",
            ],
            AlarmSoundKind::Bell => [
                "Bell",
                "Çan",
                "Glocke",
                "Cloche",
                "Campana",
                "Campana",
                "Sino",
                "घंटी",
                "Колокол",
                "گھنٹی",
            ],
            AlarmSoundKind::Pulse => [
                "Pulse",
                "Nabız",
                "Puls",
                "Impulsion",
                "Pulso",
                "Impulso",
                "Pulso",
                "पल्स",
                "Пульс",
                "پلس",
            ],
            AlarmSoundKind::Siren => [
                "Siren",
                "Siren",
                "Sirene",
                "Sirène",
                "Sirena",
                "Sirena",
                "Sirene",
                "सायरन",
                "Сирена",
                "سائرن",
            ],
            AlarmSoundKind::Soft => [
                "Soft",
                "Yumuşak",
                "Sanft",
                "Doux",
                "Suave",
                "Delicato",
                "Suave",
                "मृदु",
                "Мягкий",
                "نرم",
            ],
        })
    }

    pub fn default_for_priority(priority: u8) -> Self {
        match priority {
            1 => AlarmSoundKind::Pulse,
            2 => AlarmSoundKind::Chime,
            _ => AlarmSoundKind::Bell,
        }
    }
}

static ALARM_WAV_CHIME: OnceLock<Vec<u8>> = OnceLock::new();
static ALARM_WAV_BELL: OnceLock<Vec<u8>> = OnceLock::new();
static ALARM_WAV_PULSE: OnceLock<Vec<u8>> = OnceLock::new();
static ALARM_WAV_SIREN: OnceLock<Vec<u8>> = OnceLock::new();
static ALARM_WAV_SOFT: OnceLock<Vec<u8>> = OnceLock::new();
static TRADE_WAV_TP: OnceLock<Vec<u8>> = OnceLock::new();
static TRADE_WAV_SL: OnceLock<Vec<u8>> = OnceLock::new();
static TRADE_WAV_ORDER: OnceLock<Vec<u8>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeHitSoundKind {
    TakeProfit,
    StopLoss,
    OrderExecuted,
}

fn encode_notes_wav(notes: &[(f32, f32, f32)], total_secs: f32, decay_rate: f32) -> Vec<u8> {
    let total_samples = (SAMPLE_RATE as f32 * total_secs) as usize;
    let mut pcm = vec![0.0_f32; total_samples];

    for &(start_s, dur_s, freq) in notes {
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
            let decay = (-t * decay_rate).exp();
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
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for s in pcm {
        let clamped = s.clamp(-0.95, 0.95);
        let sample_i16 = (clamped * i16::MAX as f32) as i16;
        wav.extend_from_slice(&sample_i16.to_le_bytes());
    }
    wav
}

/// Synthesize a distinct Take-Profit or Stop-Loss notification WAV buffer.
pub fn build_trade_hit_wav(kind: TradeHitSoundKind) -> Vec<u8> {
    match kind {
        TradeHitSoundKind::TakeProfit => encode_notes_wav(
            &[
                (0.00, 0.16, 523.25),
                (0.09, 0.16, 659.25),
                (0.18, 0.18, 783.99),
                (0.27, 0.45, 1046.50),
            ],
            0.78,
            7.0,
        ),
        TradeHitSoundKind::StopLoss => encode_notes_wav(
            &[
                (0.00, 0.22, 440.00),
                (0.18, 0.36, 329.63),
                (0.34, 0.36, 261.63),
            ],
            0.75,
            7.5,
        ),
        TradeHitSoundKind::OrderExecuted => encode_notes_wav(
            &[(0.00, 0.09, 880.00), (0.075, 0.17, 1318.51)],
            0.28,
            14.0,
        ),
    }
}

/// Synthesize a crisp alert sound as a mono 16-bit 44.1 kHz WAV buffer.
pub fn build_alarm_wav_for(kind: AlarmSoundKind) -> Vec<u8> {
    let notes: &[(f32, f32, f32)] = match kind {
        AlarmSoundKind::Chime => &[(0.00, 0.19, 1046.50), (0.14, 0.22, 1318.51), (0.28, 0.36, 1567.98)],
        AlarmSoundKind::Bell => &[(0.00, 0.28, 1174.66), (0.22, 0.42, 1760.00)],
        AlarmSoundKind::Pulse => &[
            (0.00, 0.11, 1400.00),
            (0.15, 0.11, 1400.00),
            (0.30, 0.14, 1400.00),
        ],
        AlarmSoundKind::Siren => &[
            (0.00, 0.18, 1280.00),
            (0.16, 0.18, 920.00),
            (0.32, 0.26, 1360.00),
        ],
        AlarmSoundKind::Soft => &[(0.00, 0.24, 698.46), (0.20, 0.34, 880.00)],
    };
    encode_notes_wav(notes, 0.68, 9.5)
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

/// Play the default price alarm chime asynchronously without blocking the UI thread.
pub fn play_alarm_sound() {
    play_alarm_sound_kind(AlarmSoundKind::Chime);
}

fn play_wav_bytes(wav: &[u8]) {
    #[cfg(windows)]
    {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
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
    #[cfg(not(windows))]
    let _ = wav;
}

/// Play a specific price alarm sound asynchronously without blocking the UI thread.
pub fn play_alarm_sound_kind(kind: AlarmSoundKind) {
    let lock = match kind {
        AlarmSoundKind::Chime => &ALARM_WAV_CHIME,
        AlarmSoundKind::Bell => &ALARM_WAV_BELL,
        AlarmSoundKind::Pulse => &ALARM_WAV_PULSE,
        AlarmSoundKind::Siren => &ALARM_WAV_SIREN,
        AlarmSoundKind::Soft => &ALARM_WAV_SOFT,
    };
    let wav = lock.get_or_init(|| build_alarm_wav_for(kind));
    play_wav_bytes(wav);
}

/// Play the Take-Profit hit notification sound asynchronously.
pub fn play_tp_hit_sound() {
    let wav = TRADE_WAV_TP.get_or_init(|| build_trade_hit_wav(TradeHitSoundKind::TakeProfit));
    play_wav_bytes(wav);
}

/// Play the Stop-Loss hit notification sound asynchronously.
pub fn play_sl_hit_sound() {
    let wav = TRADE_WAV_SL.get_or_init(|| build_trade_hit_wav(TradeHitSoundKind::StopLoss));
    play_wav_bytes(wav);
}

/// Play the order execution confirmation sound asynchronously.
pub fn play_order_executed_sound() {
    let wav = TRADE_WAV_ORDER.get_or_init(|| build_trade_hit_wav(TradeHitSoundKind::OrderExecuted));
    play_wav_bytes(wav);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alarm_wav_has_valid_header_and_audible_samples() {
        let wav = build_alarm_wav_for(AlarmSoundKind::Chime);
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

    #[test]
    fn trade_hit_tp_and_sl_wavs_are_valid_and_distinct() {
        let tp = build_trade_hit_wav(TradeHitSoundKind::TakeProfit);
        let sl = build_trade_hit_wav(TradeHitSoundKind::StopLoss);
        let order = build_trade_hit_wav(TradeHitSoundKind::OrderExecuted);
        for wav in [&tp, &sl, &order] {
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(&wav[12..16], b"fmt ");
            assert_eq!(&wav[36..40], b"data");
            let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
            assert_eq!(wav.len(), 44 + data_len);
            assert!(data_len > 20_000);
        }
        assert_ne!(tp, sl);
        assert_ne!(tp, order);
        assert_ne!(sl, order);
    }
}
