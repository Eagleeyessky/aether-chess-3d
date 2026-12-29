#[cfg(not(target_os = "android"))]
use std::f32::consts::TAU;

pub struct SoundEngine {
    pub muted: bool,
    #[cfg(not(target_os = "android"))]
    _stream: Option<rodio::OutputStream>,
    #[cfg(not(target_os = "android"))]
    handle: Option<rodio::OutputStreamHandle>,
}

impl SoundEngine {
    pub fn new() -> Self {
        #[cfg(not(target_os = "android"))]
        {
            match rodio::OutputStream::try_default() {
                Ok((stream, handle)) => Self {
                    muted: false,
                    _stream: Some(stream),
                    handle: Some(handle),
                },
                Err(_) => Self {
                    muted: false,
                    _stream: None,
                    handle: None,
                },
            }
        }
        #[cfg(target_os = "android")]
        {
            Self { muted: false }
        }
    }

    pub fn play_move(&self) {
        self.play_synth(145.0, 95.0, 0.085, 0.24, false);
    }

    pub fn play_step(&self) {
        self.play_synth(220.0, 150.0, 0.048, 0.14, false);
    }

    pub fn play_capture(&self) {
        self.play_synth(520.0, 110.0, 0.18, 0.34, true);
    }

    pub fn play_check(&self) {
        self.play_synth(392.0, 587.0, 0.26, 0.28, false);
    }

    pub fn play_select(&self) {
        self.play_synth(440.0, 520.0, 0.04, 0.10, false);
    }

    pub fn play_victory(&self) {
        self.play_synth(330.0, 660.0, 0.42, 0.30, false);
    }

    #[cfg(not(target_os = "android"))]
    fn play_synth(&self, f0: f32, f1: f32, dur: f32, gain: f32, metallic: bool) {
        if self.muted {
            return;
        }
        let Some(handle) = &self.handle else {
            return;
        };
        let sr = 44100u32;
        let len = (sr as f32 * dur) as usize;
        let mut samples = Vec::with_capacity(len);
        let mut phase = 0.0f32;
        let mut noise_state = 0x1234_5678u32;
        for i in 0..len {
            let t = i as f32 / len.max(1) as f32;
            let env = (1.0 - t).powf(2.2) * (t * 28.0).min(1.0);
            let freq = f0 + (f1 - f0) * t;
            phase += TAU * freq / sr as f32;
            let mut s = phase.sin() * 0.72 + (phase * 2.02).sin() * 0.28;
            if metallic {
                noise_state = noise_state.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = ((noise_state >> 16) as f32 / 32768.0) - 1.0;
                s = s * 0.55 + (phase * 3.71).sin() * 0.32 + n * 0.35 * (1.0 - t).powf(3.0);
            }
            samples.push((s * env * gain).clamp(-0.95, 0.95));
        }
        let buf = rodio::buffer::SamplesBuffer::new(1, sr, samples);
        let _ = handle.play_raw(buf);
    }

    #[cfg(target_os = "android")]
    fn play_synth(&self, _f0: f32, _f1: f32, _dur: f32, _gain: f32, _metallic: bool) {}
}
