use std::f32::consts::PI;
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: f32 = 44100.0;

static ACTIVE_WAV: Mutex<Vec<u8>> = Mutex::new(Vec::new());

#[derive(Clone, Copy)]
enum WaveType {
    Sine,
    Triangle,
}

struct ToneSpec {
    freq: f32,
    wave: WaveType,
    start_sec: f32,
    duration_sec: f32,
    gain_peak: f32,
}

struct BiquadLowpass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadLowpass {
    fn new(cutoff_hz: f32) -> Self {
        let w0 = 2.0 * PI * (cutoff_hz.clamp(20.0, SAMPLE_RATE * 0.45) / SAMPLE_RATE);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let q = 1.0_f32;
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn build_tones(preset: &str, phase: &str) -> Vec<ToneSpec> {
    let is_break = phase == "break";
    let mut tones = Vec::new();

    match preset {
        "bell" => {
            let notes: &[(f32, f32, f32)] = if is_break {
                &[(587.33, 0.0, 1.0), (880.0, 0.24, 1.25)]
            } else {
                &[(528.0, 0.0, 1.35)]
            };
            for &(freq, offset, dur) in notes {
                let t = 0.01 + offset;
                tones.push(ToneSpec {
                    freq,
                    wave: WaveType::Sine,
                    start_sec: t,
                    duration_sec: dur,
                    gain_peak: 0.9,
                });
                tones.push(ToneSpec {
                    freq: freq * 2.0,
                    wave: WaveType::Sine,
                    start_sec: t,
                    duration_sec: dur * 0.65,
                    gain_peak: 0.24,
                });
                tones.push(ToneSpec {
                    freq: freq * 3.0,
                    wave: WaveType::Triangle,
                    start_sec: t,
                    duration_sec: dur * 0.35,
                    gain_peak: 0.08,
                });
            }
        }
        "zen" => {
            let notes: &[f32] = if is_break {
                &[523.25, 783.99, 1046.5]
            } else {
                &[440.0, 554.37, 659.25]
            };
            for (idx, &freq) in notes.iter().enumerate() {
                let t = 0.01 + idx as f32 * 0.13;
                tones.push(ToneSpec {
                    freq,
                    wave: WaveType::Triangle,
                    start_sec: t,
                    duration_sec: 0.72,
                    gain_peak: 0.55,
                });
                tones.push(ToneSpec {
                    freq,
                    wave: WaveType::Sine,
                    start_sec: t,
                    duration_sec: 0.85,
                    gain_peak: 0.45,
                });
            }
        }
        _ => {
            // Default: 'crystal'
            let notes: &[f32] = if is_break {
                &[783.99, 1174.66]
            } else {
                &[659.25, 987.77, 1318.51]
            };
            for (idx, &freq) in notes.iter().enumerate() {
                let t = 0.01 + idx as f32 * 0.11;
                tones.push(ToneSpec {
                    freq,
                    wave: WaveType::Sine,
                    start_sec: t,
                    duration_sec: 0.95,
                    gain_peak: 0.72,
                });
                tones.push(ToneSpec {
                    freq: freq * 2.0,
                    wave: WaveType::Sine,
                    start_sec: t,
                    duration_sec: 0.55,
                    gain_peak: 0.18,
                });
            }
        }
    }

    tones
}

fn synthesize_wav(preset: &str, volume: i32, phase: &str) -> Option<Vec<u8>> {
    let norm_vol = (volume.clamp(0, 100) as f32) / 100.0;
    if norm_vol <= 0.001 {
        return None;
    }
    let master_gain = norm_vol.powf(1.45) * 0.34;
    let tones = build_tones(preset, phase);
    let max_sec = tones
        .iter()
        .map(|t| t.start_sec + t.duration_sec + 0.06)
        .fold(0.5_f32, f32::max);
    let total_samples = (max_sec * SAMPLE_RATE).ceil() as usize;
    let mut mix = vec![0.0_f32; total_samples];

    for tone in tones {
        let start_idx = (tone.start_sec * SAMPLE_RATE).floor() as usize;
        let len_samples = ((tone.duration_sec + 0.04) * SAMPLE_RATE).ceil() as usize;
        let peak = (tone.gain_peak * master_gain).max(0.0001);
        let attack = 0.014_f32;
        let decay_span = (tone.duration_sec - attack).max(0.005);
        let mut filter = BiquadLowpass::new((tone.freq * 3.5).min(7200.0));

        for i in 0..len_samples {
            let idx = start_idx + i;
            if idx >= total_samples {
                break;
            }
            let local_t = i as f32 / SAMPLE_RATE;
            let osc = match tone.wave {
                WaveType::Sine => (2.0 * PI * tone.freq * local_t).sin(),
                WaveType::Triangle => {
                    let cyc = tone.freq * local_t;
                    2.0 * (2.0 * (cyc - (cyc + 0.5).floor())).abs() - 1.0
                }
            };
            let env = if local_t < attack {
                0.0001 + (peak - 0.0001) * (local_t / attack)
            } else if local_t <= tone.duration_sec {
                let frac = (local_t - attack) / decay_span;
                peak * (0.0001_f32 / peak).powf(frac.clamp(0.0, 1.0))
            } else {
                0.0001
            };
            mix[idx] += filter.process(osc) * env;
        }
    }

    // Build 16-bit mono PCM WAV in memory
    let data_bytes = (total_samples * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&(SAMPLE_RATE as u32).to_le_bytes());
    wav.extend_from_slice(&((SAMPLE_RATE as u32) * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for sample in mix {
        let clamped = sample.clamp(-0.98, 0.98);
        let pcm = (clamped * 32767.0) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }

    Some(wav)
}

pub fn play_chime(preset: &str, volume: i32, phase: &str) {
    let Some(wav) = synthesize_wav(preset, volume, phase) else {
        return;
    };
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_NODEFAULT);
        let mut guard = ACTIVE_WAV.lock().unwrap();
        *guard = wav;
        let ptr = guard.as_ptr() as *const u16;
        let _ = PlaySoundW(PCWSTR(ptr), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

pub fn play_preview(preset: &str, volume: i32) {
    play_chime(preset, volume, "focus");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_synthesize_wav_presets() {
        for preset in ["crystal", "bell", "zen"] {
            for phase in ["focus", "break"] {
                let wav = synthesize_wav(preset, 72, phase).expect("should synthesize wav");
                assert!(wav.len() > 44);
                assert_eq!(&wav[0..4], b"RIFF");
                assert_eq!(&wav[8..12], b"WAVE");
            }
        }
        assert!(synthesize_wav("crystal", 0, "focus").is_none());
    }
}
