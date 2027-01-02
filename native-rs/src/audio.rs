use std::f32::consts::TAU;
use std::sync::Arc;

#[cfg(target_os = "android")]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

const SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    Select,
    Move,
    StepA,
    StepB,
    Capture,
    Castle,
    Check,
    Promote,
    Victory,
    Defeat,
    LowClock,
    Premove,
    Thunder,
    RainBed,
    WindBed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HapticPattern {
    Select = 0,
    Move = 1,
    Step = 2,
    Capture = 3,
    Castle = 4,
    Check = 5,
    Victory = 6,
    LowClock = 7,
}

struct SoundBank {
    select: Arc<Vec<f32>>,
    move_thud: Arc<Vec<f32>>,
    step_a: Arc<Vec<f32>>,
    step_b: Arc<Vec<f32>>,
    capture: Arc<Vec<f32>>,
    castle: Arc<Vec<f32>>,
    check: Arc<Vec<f32>>,
    promote: Arc<Vec<f32>>,
    victory: Arc<Vec<f32>>,
    defeat: Arc<Vec<f32>>,
    low_clock: Arc<Vec<f32>>,
    premove: Arc<Vec<f32>>,
    thunder: Arc<Vec<f32>>,
    rain_bed: Arc<Vec<f32>>,
    wind_bed: Arc<Vec<f32>>,
}

impl SoundBank {
    fn build() -> Self {
        Self {
            select: Arc::new(synth_select()),
            move_thud: Arc::new(synth_move_thud()),
            step_a: Arc::new(synth_footstep(1.0)),
            step_b: Arc::new(synth_footstep(0.89)),
            capture: Arc::new(synth_steel_capture()),
            castle: Arc::new(synth_castle_slam()),
            check: Arc::new(synth_war_horn_check()),
            promote: Arc::new(synth_royal_promote()),
            victory: Arc::new(synth_victory_fanfare()),
            defeat: Arc::new(synth_defeat_drum()),
            low_clock: Arc::new(synth_clock_tick()),
            premove: Arc::new(synth_premove_lock()),
            thunder: Arc::new(synth_distant_thunder()),
            rain_bed: Arc::new(synth_rain_patter()),
            wind_bed: Arc::new(synth_wind_gust()),
        }
    }

    fn samples(&self, cue: SoundCue) -> &Arc<Vec<f32>> {
        match cue {
            SoundCue::Select => &self.select,
            SoundCue::Move => &self.move_thud,
            SoundCue::StepA => &self.step_a,
            SoundCue::StepB => &self.step_b,
            SoundCue::Capture => &self.capture,
            SoundCue::Castle => &self.castle,
            SoundCue::Check => &self.check,
            SoundCue::Promote => &self.promote,
            SoundCue::Victory => &self.victory,
            SoundCue::Defeat => &self.defeat,
            SoundCue::LowClock => &self.low_clock,
            SoundCue::Premove => &self.premove,
            SoundCue::Thunder => &self.thunder,
            SoundCue::RainBed => &self.rain_bed,
            SoundCue::WindBed => &self.wind_bed,
        }
    }
}

// ==================== PROCEDURAL MEDIEVAL FOLEY & BRASS SYNTHESIZER (48 kHz) ====================

#[inline]
fn lcg_noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*state >> 16) as f32 / 32_768.0) - 1.0
}

fn synth_select() -> Vec<f32> {
    // Crisp leather gauntlet & wooden latch detent click
    let dur = 0.055;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p1 = 0.0f32;
    let mut p2 = 0.0f32;
    let mut rng = 0x1A2B_3C4Du32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let env = (1.0 - t).powf(3.0) * (t * 45.0).min(1.0);
        p1 += TAU * (520.0 + 180.0 * t) / SAMPLE_RATE as f32;
        p2 += TAU * 1_480.0 / SAMPLE_RATE as f32;
        let click = lcg_noise(&mut rng) * (1.0 - t).powf(9.0) * 0.30;
        let s = (p1.sin() * 0.55 + p2.sin() * 0.25 + click) * env * 0.30;
        out.push(s.clamp(-0.95, 0.95));
    }
    out
}

fn synth_move_thud() -> Vec<f32> {
    // Carved marble & heavy oak tournament piece placement thud
    let dur = 0.135;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p_body = 0.0f32;
    let mut p_wood = 0.0f32;
    let mut lp = 0.0f32;
    let mut rng = 0x51A7_9021u32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let attack = (t * 60.0).min(1.0);
        let env_body = (1.0 - t).powf(2.6) * attack;
        let env_tap = (1.0 - t).powf(7.5) * attack;
        let f_body = 138.0 - 74.0 * t.powf(0.6);
        let f_wood = 365.0 - 110.0 * t;
        p_body += TAU * f_body / SAMPLE_RATE as f32;
        p_wood += TAU * f_wood / SAMPLE_RATE as f32;
        let n = lcg_noise(&mut rng);
        lp += 0.22 * (n - lp);
        let s = p_body.sin() * 0.65 * env_body
            + (p_wood.sin() * 0.42 + (p_wood * 1.94).sin() * 0.18) * env_tap
            + lp * 0.42 * env_tap;
        out.push((s * 0.58).clamp(-0.95, 0.95));
    }
    out
}

fn synth_footstep(pitch_mul: f32) -> Vec<f32> {
    // Armored warrior boot + subtle plate greave clink on stone
    let dur = 0.068;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p_step = 0.0f32;
    let mut p_clink = 0.0f32;
    let mut lp = 0.0f32;
    let mut rng = if pitch_mul > 0.95 { 0x3344_5566 } else { 0x7788_99AA };
    for i in 0..len {
        let t = i as f32 / len as f32;
        let env = (1.0 - t).powf(3.2) * (t * 50.0).min(1.0);
        p_step += TAU * (175.0 * pitch_mul * (1.0 - 0.35 * t)) / SAMPLE_RATE as f32;
        p_clink += TAU * (2_150.0 * pitch_mul) / SAMPLE_RATE as f32;
        let n = lcg_noise(&mut rng);
        lp += 0.28 * (n - lp);
        let s = (p_step.sin() * 0.55 + lp * 0.45) * env
            + p_clink.sin() * 0.14 * (1.0 - t).powf(6.0);
        out.push((s * 0.26).clamp(-0.95, 0.95));
    }
    out
}

fn synth_steel_capture() -> Vec<f32> {
    // Forged steel sword clash + heavy heater-shield impact + metallic ring decay
    let dur = 0.29;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p_slam = 0.0f32;
    let mut p_m1 = 0.0f32;
    let mut p_m2 = 0.0f32;
    let mut p_m3 = 0.0f32;
    let mut p_m4 = 0.0f32;
    let mut prev_n = 0.0f32;
    let mut rng = 0xCAFE_BABEu32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let attack = (t * 95.0).min(1.0);
        // Shield thump
        let f_slam = 185.0 - 125.0 * t.powf(0.5);
        p_slam += TAU * f_slam / SAMPLE_RATE as f32;
        let slam = p_slam.sin() * (1.0 - t).powf(3.4) * 0.62;
        // Inharmonic forged steel partials
        p_m1 += TAU * 1_190.0 / SAMPLE_RATE as f32;
        p_m2 += TAU * 1_765.0 / SAMPLE_RATE as f32;
        p_m3 += TAU * 2_710.0 / SAMPLE_RATE as f32;
        p_m4 += TAU * 3_860.0 / SAMPLE_RATE as f32;
        let ring_env = (1.0 - t).powf(1.9) * attack;
        let ring = (p_m1.sin() * 0.36
            + p_m2.sin() * 0.30
            + p_m3.sin() * 0.22
            + p_m4.sin() * 0.14)
            * ring_env;
        // High-passed steel spark burst
        let n = lcg_noise(&mut rng);
        let hp = n - prev_n * 0.72;
        prev_n = n;
        let spark = hp * (1.0 - t).powf(5.5) * 0.42;

        let s = (slam + ring * 0.62 + spark) * attack * 0.66;
        out.push(s.tanh().clamp(-0.95, 0.95));
    }
    out
}

fn synth_castle_slam() -> Vec<f32> {
    // Sequential twin stone rook & king drawbridge thud + lock bolt clunk
    let dur = 0.30;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = vec![0.0f32; len];
    let hit = synth_move_thud();
    let offset = (SAMPLE_RATE as f32 * 0.125) as usize;
    for (i, &v) in hit.iter().enumerate() {
        if i < len {
            out[i] += v * 0.92;
        }
        if i + offset < len {
            out[i + offset] += v * 1.05;
        }
    }
    // Add heavy iron gate latch clank at second hit
    let mut p = 0.0f32;
    for i in offset..len {
        let t = (i - offset) as f32 / (len - offset).max(1) as f32;
        p += TAU * (680.0 - 180.0 * t) / SAMPLE_RATE as f32;
        out[i] = (out[i] + p.sin() * (1.0 - t).powf(4.5) * 0.22).clamp(-0.95, 0.95);
    }
    out
}

fn synth_war_horn_check() -> Vec<f32> {
    // Medieval brass war-horn fifth (D4 -> A4) with brass harmonics & cathedral tail
    let dur = 0.38;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut phase = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let freq = if t < 0.34 { 293.66 } else { 440.0 };
        let vib = 1.0 + (t * 24.0).sin() * 0.004;
        phase += TAU * (freq * vib) / SAMPLE_RATE as f32;
        let env = (t * 16.0).min(1.0) * (1.0 - t).powf(1.35);
        // Warm brass timbre (fundamental + 2nd + 3rd + soft 4th harmonic)
        let brass = phase.sin() * 0.52
            + (phase * 2.0).sin() * 0.28
            + (phase * 3.0).sin() * 0.14
            + (phase * 4.0).sin() * 0.06;
        out.push((brass * env * 0.44).clamp(-0.95, 0.95));
    }
    out
}

fn synth_royal_promote() -> Vec<f32> {
    // Bright ascending royal triad (C5 -> E5 -> G5 -> C6)
    let dur = 0.46;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let notes = [523.25f32, 659.25, 783.99, 1046.50];
    let mut out = vec![0.0f32; len];
    for (ni, &freq) in notes.iter().enumerate() {
        let start = (ni as f32 * 0.075 * SAMPLE_RATE as f32) as usize;
        let mut p = 0.0f32;
        for i in start..len {
            let t = (i - start) as f32 / (len - start).max(1) as f32;
            p += TAU * freq / SAMPLE_RATE as f32;
            let env = (t * 35.0).min(1.0) * (1.0 - t).powf(1.8);
            let s = (p.sin() * 0.65 + (p * 2.0).sin() * 0.25 + (p * 3.0).sin() * 0.10) * env * 0.22;
            out[i] = (out[i] + s).clamp(-0.95, 0.95);
        }
    }
    out
}

fn synth_victory_fanfare() -> Vec<f32> {
    // Majestic heraldic brass & chime chord progression (C4 -> G4 -> C5 -> E5)
    let dur = 0.72;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let notes: &[(f32, f32)] = &[
        (0.00, 261.63),
        (0.11, 392.00),
        (0.22, 523.25),
        (0.32, 659.25),
    ];
    let mut out = vec![0.0f32; len];
    for &(onset_s, freq) in notes {
        let start = (onset_s * SAMPLE_RATE as f32) as usize;
        let mut p = 0.0f32;
        for i in start..len {
            let t = (i - start) as f32 / (len - start).max(1) as f32;
            p += TAU * freq / SAMPLE_RATE as f32;
            let env = (t * 22.0).min(1.0) * (1.0 - t).powf(1.3);
            let brass = p.sin() * 0.55 + (p * 2.0).sin() * 0.27 + (p * 3.0).sin() * 0.12;
            out[i] = (out[i] + brass * env * 0.22).clamp(-0.95, 0.95);
        }
    }
    out
}

fn synth_defeat_drum() -> Vec<f32> {
    // Deep war kettle drum + descending solemn horn (A3 -> F3)
    let dur = 0.48;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p_drum = 0.0f32;
    let mut p_horn = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        p_drum += TAU * (92.0 - 38.0 * t) / SAMPLE_RATE as f32;
        let hf = if t < 0.42 { 220.0 } else { 174.61 };
        p_horn += TAU * hf / SAMPLE_RATE as f32;
        let drum = p_drum.sin() * (1.0 - t).powf(2.4) * 0.45;
        let horn = (p_horn.sin() * 0.6 + (p_horn * 2.0).sin() * 0.28)
            * (t * 14.0).min(1.0)
            * (1.0 - t).powf(1.4)
            * 0.34;
        out.push((drum + horn).clamp(-0.95, 0.95));
    }
    out
}

fn synth_clock_tick() -> Vec<f32> {
    // Crisp mechanical chronometer escapement tick (<30s low time alert)
    let dur = 0.048;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut p = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        p += TAU * 1_880.0 / SAMPLE_RATE as f32;
        let env = (1.0 - t).powf(5.0) * (t * 65.0).min(1.0);
        out.push(((p.sin() * 0.7 + (p * 2.4).sin() * 0.3) * env * 0.36).clamp(-0.95, 0.95));
    }
    out
}

fn synth_premove_lock() -> Vec<f32> {
    // Subtle quick double-click confirming premove queued
    let dur = 0.075;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = vec![0.0f32; len];
    let half = len / 2;
    let mut p = 0.0f32;
    for i in 0..len {
        let local_t = if i < half {
            i as f32 / half.max(1) as f32
        } else {
            (i - half) as f32 / (len - half).max(1) as f32
        };
        let freq = if i < half { 640.0 } else { 860.0 };
        p += TAU * freq / SAMPLE_RATE as f32;
        let env = (1.0 - local_t).powf(4.0) * (local_t * 40.0).min(1.0);
        out[i] = (p.sin() * env * 0.24).clamp(-0.95, 0.95);
    }
    out
}

fn synth_distant_thunder() -> Vec<f32> {
    // Deep cinematic distant thunderstorm roll (sharp initial crack -> deep 42-88Hz rolling valley rumble!)
    let dur = 2.15;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut rng = 0x7468_756Eu32;
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut p_sub = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let n = lcg_noise(&mut rng);
        lp1 += 0.028 * (n - lp1);
        lp2 += 0.012 * (lp1 - lp2);
        let crack = n * (1.0 - (t * 8.5).min(1.0)).powf(3.0) * 0.22;
        let roll_mod = 0.62 + 0.38 * (t * 11.5).sin() * (t * 5.2 + 0.7).cos();
        let env = (t * 12.0).min(1.0) * (1.0 - t).powf(1.55);
        p_sub += TAU * (56.0 - 18.0 * t) / SAMPLE_RATE as f32;
        let s = (lp2 * 2.8 * roll_mod + p_sub.sin() * 0.16 + crack) * env * 0.72;
        out.push(s.tanh().clamp(-0.92, 0.92));
    }
    out
}

fn synth_rain_patter() -> Vec<f32> {
    // Seamless 2.6s soft medieval rain patter bed (filtered pink-ish noise + gentle crossfade edges for click-free overlap!)
    let dur = 2.6;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut rng = 0x5241_494Eu32;
    let mut b0 = 0.0f32;
    let mut b1 = 0.0f32;
    let mut b2 = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let fade = (t * 6.5).min(1.0) * ((1.0 - t) * 6.5).min(1.0);
        let w = lcg_noise(&mut rng);
        b0 = 0.97 * b0 + w * 0.05;
        b1 = 0.86 * b1 + w * 0.14;
        b2 = 0.52 * b2 + w * 0.22;
        // Occasional crisp droplet sparkle
        let drop_hit = if (rng & 0x3FF) == 0 { w * 0.35 } else { 0.0 };
        let s = (b0 * 0.45 + b1 * 0.35 + (b2 - b1) * 0.30 + drop_hit) * fade * 0.24;
        out.push(s.clamp(-0.65, 0.65));
    }
    out
}

fn synth_wind_gust() -> Vec<f32> {
    // Seamless 2.6s gentle alpine breeze / winter highland wind swell
    let dur = 2.6;
    let len = (SAMPLE_RATE as f32 * dur) as usize;
    let mut out = Vec::with_capacity(len);
    let mut rng = 0x5749_4E44u32;
    let mut lp = 0.0f32;
    let mut bp = 0.0f32;
    for i in 0..len {
        let t = i as f32 / len as f32;
        let fade = (t * 5.0).min(1.0) * ((1.0 - t) * 5.0).min(1.0);
        let swell = 0.55 + 0.45 * (t * TAU * 0.5).sin();
        let w = lcg_noise(&mut rng);
        let cutoff = 0.035 + 0.025 * swell;
        lp += cutoff * (w - lp);
        bp += 0.015 * (lp - bp);
        let s = (lp - bp * 0.65) * swell * fade * 0.36;
        out.push(s.clamp(-0.65, 0.65));
    }
    out
}

// ==================== ANDROID NDK AAUDIO (API 26+) + JNI HAPTICS BACKEND ====================

#[cfg(target_os = "android")]
mod android_backend {
    use super::*;
    use std::ffi::c_void;
    use std::thread;
    use std::time::Duration;

    #[repr(C)]
    struct AAudioStreamBuilder {
        _private: [u8; 0],
    }
    #[repr(C)]
    struct AAudioStream {
        _private: [u8; 0],
    }

    const AAUDIO_OK: i32 = 0;
    const AAUDIO_DIRECTION_OUTPUT: i32 = 0;
    const AAUDIO_FORMAT_PCM_FLOAT: i32 = 2;
    const AAUDIO_SHARING_MODE_SHARED: i32 = 1;
    const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;

    #[link(name = "aaudio")]
    extern "C" {
        fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> i32;
        fn AAudioStreamBuilder_setDirection(builder: *mut AAudioStreamBuilder, direction: i32);
        fn AAudioStreamBuilder_setSampleRate(builder: *mut AAudioStreamBuilder, sample_rate: i32);
        fn AAudioStreamBuilder_setChannelCount(builder: *mut AAudioStreamBuilder, channel_count: i32);
        fn AAudioStreamBuilder_setFormat(builder: *mut AAudioStreamBuilder, format: i32);
        fn AAudioStreamBuilder_setSharingMode(builder: *mut AAudioStreamBuilder, sharing_mode: i32);
        fn AAudioStreamBuilder_setPerformanceMode(builder: *mut AAudioStreamBuilder, mode: i32);
        fn AAudioStreamBuilder_openStream(
            builder: *mut AAudioStreamBuilder,
            stream: *mut *mut AAudioStream,
        ) -> i32;
        fn AAudioStreamBuilder_delete(builder: *mut AAudioStreamBuilder) -> i32;
        fn AAudioStream_requestStart(stream: *mut AAudioStream) -> i32;
        fn AAudioStream_requestStop(stream: *mut AAudioStream) -> i32;
        fn AAudioStream_close(stream: *mut AAudioStream) -> i32;
        fn AAudioStream_getSampleRate(stream: *mut AAudioStream) -> i32;
        fn AAudioStream_write(
            stream: *mut AAudioStream,
            buffer: *const c_void,
            num_frames: i32,
            timeout_nanoseconds: i64,
        ) -> i32;
    }

    pub struct Voice {
        pub samples: Arc<Vec<f32>>,
        pub pos: f32,
        pub gain: f32,
    }

    pub struct AndroidAudioMixer {
        voices: Arc<Mutex<Vec<Voice>>>,
        suspended: Arc<AtomicBool>,
    }

    impl AndroidAudioMixer {
        pub fn start() -> Self {
            let voices: Arc<Mutex<Vec<Voice>>> = Arc::new(Mutex::new(Vec::with_capacity(16)));
            let suspended = Arc::new(AtomicBool::new(false));
            let v_clone = voices.clone();
            let s_clone = suspended.clone();

            thread::spawn(move || {
                Self::mixer_loop(v_clone, s_clone);
            });

            Self { voices, suspended }
        }

        pub fn push_voice(&self, samples: Arc<Vec<f32>>, gain: f32) {
            if let Ok(mut list) = self.voices.lock() {
                if list.len() >= 16 {
                    list.remove(0);
                }
                list.push(Voice {
                    samples,
                    pos: 0.0,
                    gain,
                });
            }
        }

        pub fn set_suspended(&self, val: bool) {
            self.suspended.store(val, Ordering::Relaxed);
            if val {
                if let Ok(mut list) = self.voices.lock() {
                    list.clear();
                }
            }
        }

        fn open_stream() -> Option<(*mut AAudioStream, f32)> {
            unsafe {
                let mut builder: *mut AAudioStreamBuilder = std::ptr::null_mut();
                if AAudio_createStreamBuilder(&mut builder) != AAUDIO_OK || builder.is_null() {
                    return None;
                }
                AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
                AAudioStreamBuilder_setSampleRate(builder, SAMPLE_RATE as i32);
                AAudioStreamBuilder_setChannelCount(builder, 1);
                AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
                AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED);
                AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);

                let mut stream: *mut AAudioStream = std::ptr::null_mut();
                let res = AAudioStreamBuilder_openStream(builder, &mut stream);
                AAudioStreamBuilder_delete(builder);
                if res != AAUDIO_OK || stream.is_null() {
                    return None;
                }
                if AAudioStream_requestStart(stream) != AAUDIO_OK {
                    AAudioStream_close(stream);
                    return None;
                }
                let actual_sr = AAudioStream_getSampleRate(stream).max(8_000) as f32;
                Some((stream, SAMPLE_RATE as f32 / actual_sr))
            }
        }

        fn mixer_loop(voices: Arc<Mutex<Vec<Voice>>>, suspended: Arc<AtomicBool>) {
            const CHUNK: usize = 256;
            let mut buf = [0.0f32; CHUNK];
            let mut stream_opt: Option<(*mut AAudioStream, f32)> = None;
            let mut idle_chunks = 0u32;

            loop {
                if suspended.load(Ordering::Relaxed) {
                    if let Some((st, _)) = stream_opt.take() {
                        unsafe {
                            AAudioStream_requestStop(st);
                            AAudioStream_close(st);
                        }
                    }
                    thread::sleep(Duration::from_millis(45));
                    continue;
                }

                let has_voices = voices
                    .lock()
                    .map(|l| !l.is_empty())
                    .unwrap_or(false);

                if !has_voices {
                    idle_chunks = idle_chunks.saturating_add(1);
                    if stream_opt.is_none() {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    // Keep stream warm for ~1.5s of silence (instant response!), then close to save battery
                    if idle_chunks > 280 {
                        if let Some((st, _)) = stream_opt.take() {
                            unsafe {
                                AAudioStream_requestStop(st);
                                AAudioStream_close(st);
                            }
                        }
                        thread::sleep(Duration::from_millis(14));
                        continue;
                    }
                } else {
                    idle_chunks = 0;
                    if stream_opt.is_none() {
                        stream_opt = Self::open_stream();
                        if stream_opt.is_none() {
                            thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    }
                }

                let Some((st, step)) = stream_opt else {
                    continue;
                };

                buf.fill(0.0);
                if let Ok(mut list) = voices.lock() {
                    let mut i = list.len();
                    while i > 0 {
                        i -= 1;
                        let v = &mut list[i];
                        let src = &v.samples;
                        let src_len = src.len();
                        for out_s in &mut buf {
                            let idx = v.pos as usize;
                            if idx >= src_len {
                                break;
                            }
                            *out_s += src[idx] * v.gain;
                            v.pos += step;
                        }
                        if (v.pos as usize) >= src_len {
                            list.swap_remove(i);
                        }
                    }
                }
                // Soft limiter so polyphonic sword clashes never clip
                for s in &mut buf {
                    if s.abs() > 0.85 {
                        *s = s.tanh();
                    }
                }

                let written = unsafe {
                    AAudioStream_write(
                        st,
                        buf.as_ptr() as *const c_void,
                        CHUNK as i32,
                        60_000_000, // 60ms timeout
                    )
                };
                if written < 0 {
                    // Stream disconnected (e.g. Bluetooth headphones switched) — reopen cleanly!
                    unsafe {
                        AAudioStream_requestStop(st);
                        AAudioStream_close(st);
                    }
                    stream_opt = None;
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
    }

    pub struct AndroidHaptics {
        vm: jni::JavaVM,
        activity: jni::objects::GlobalRef,
    }

    impl AndroidHaptics {
        pub fn new(vm_ptr: *mut c_void, activity_ptr: *mut c_void) -> Option<Self> {
            if vm_ptr.is_null() || activity_ptr.is_null() {
                return None;
            }
            let vm = unsafe { jni::JavaVM::from_raw(vm_ptr as *mut jni::sys::JavaVM) }.ok()?;
            let activity = {
                let env = vm.attach_current_thread().ok()?;
                let local =
                    unsafe { jni::objects::JObject::from_raw(activity_ptr as jni::sys::jobject) };
                let global = env.new_global_ref(&local).ok();
                std::mem::forget(local);
                global?
            };
            Some(Self { vm, activity })
        }

        pub fn trigger(&self, pattern: HapticPattern) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                let _ = env.call_method(
                    self.activity.as_obj(),
                    "triggerHaptic",
                    "(I)V",
                    &[jni::objects::JValue::Int(pattern as i32)],
                );
                let _ = env.exception_clear();
            }
        }

        pub fn show_soft_input(&self) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                let _ = env.call_method(self.activity.as_obj(), "showSoftInput", "()V", &[]);
                let _ = env.exception_clear();
            }
        }

        pub fn hide_soft_input(&self) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                let _ = env.call_method(self.activity.as_obj(), "hideSoftInput", "()V", &[]);
                let _ = env.exception_clear();
            }
        }

        pub fn prompt_text_input(&self, title: &str, initial: &str, is_password: bool) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                if let (Ok(jtitle), Ok(jinit)) = (env.new_string(title), env.new_string(initial)) {
                    let _ = env.call_method(
                        self.activity.as_obj(),
                        "promptTextInput",
                        "(Ljava/lang/String;Ljava/lang/String;Z)V",
                        &[
                            jni::objects::JValue::from(&jtitle),
                            jni::objects::JValue::from(&jinit),
                            jni::objects::JValue::Bool(if is_password { 1 } else { 0 }),
                        ],
                    );
                }
                let _ = env.exception_clear();
            }
        }

        pub fn poll_prompt_result(&self) -> Option<String> {
            let mut env = self.vm.attach_current_thread().ok()?;
            let res = env
                .call_method(
                    self.activity.as_obj(),
                    "pollPromptResult",
                    "()Ljava/lang/String;",
                    &[],
                )
                .ok()
                .and_then(|v| v.l().ok());
            let out = res.and_then(|obj| {
                if obj.is_null() {
                    None
                } else {
                    let jstr = jni::objects::JString::from(obj);
                    env.get_string(&jstr)
                        .ok()
                        .and_then(|s| s.to_str().ok().map(|v| v.to_string()))
                }
            });
            let _ = env.exception_clear();
            out
        }

        pub fn get_clipboard_text(&self) -> Option<String> {
            let mut env = self.vm.attach_current_thread().ok()?;
            let res = env
                .call_method(
                    self.activity.as_obj(),
                    "getClipboardText",
                    "()Ljava/lang/String;",
                    &[],
                )
                .ok()
                .and_then(|v| v.l().ok());
            let out = res.and_then(|obj| {
                if obj.is_null() {
                    None
                } else {
                    let jstr = jni::objects::JString::from(obj);
                    env.get_string(&jstr)
                        .ok()
                        .and_then(|s| s.to_str().ok().map(|v| v.to_string()))
                }
            });
            let _ = env.exception_clear();
            out
        }

        pub fn set_clipboard_text(&self, text: &str) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                if let Ok(jtext) = env.new_string(text) {
                    let _ = env.call_method(
                        self.activity.as_obj(),
                        "setClipboardText",
                        "(Ljava/lang/String;)V",
                        &[jni::objects::JValue::from(&jtext)],
                    );
                }
                let _ = env.exception_clear();
            }
        }

        pub fn get_safe_insets_px(&self) -> [i32; 4] {
            let Ok(mut env) = self.vm.attach_current_thread() else {
                return [0; 4];
            };
            let top = env
                .call_method(self.activity.as_obj(), "getSafeInsetTop", "()I", &[])
                .ok()
                .and_then(|v| v.i().ok())
                .unwrap_or(0);
            let bot = env
                .call_method(self.activity.as_obj(), "getSafeInsetBottom", "()I", &[])
                .ok()
                .and_then(|v| v.i().ok())
                .unwrap_or(0);
            let left = env
                .call_method(self.activity.as_obj(), "getSafeInsetLeft", "()I", &[])
                .ok()
                .and_then(|v| v.i().ok())
                .unwrap_or(0);
            let right = env
                .call_method(self.activity.as_obj(), "getSafeInsetRight", "()I", &[])
                .ok()
                .and_then(|v| v.i().ok())
                .unwrap_or(0);
            let _ = env.exception_clear();
            [top, bot, left, right]
        }

        pub fn consume_back_press(&self) -> bool {
            let Ok(mut env) = self.vm.attach_current_thread() else {
                return false;
            };
            let pressed = env
                .call_method(self.activity.as_obj(), "consumeBackPress", "()Z", &[])
                .ok()
                .and_then(|v| v.z().ok())
                .unwrap_or(false);
            let _ = env.exception_clear();
            pressed
        }

        pub fn finish_app(&self) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                let _ = env.call_method(self.activity.as_obj(), "finishApp", "()V", &[]);
                let _ = env.exception_clear();
            }
        }

        pub fn open_external_url(&self, url: &str) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                if let Ok(jurl) = env.new_string(url) {
                    let _ = env.call_method(
                        self.activity.as_obj(),
                        "openExternalUrl",
                        "(Ljava/lang/String;)V",
                        &[jni::objects::JValue::from(&jurl)],
                    );
                }
                let _ = env.exception_clear();
            }
        }

        pub fn poll_oauth_callback(&self) -> Option<String> {
            let mut env = self.vm.attach_current_thread().ok()?;
            let res = env
                .call_method(
                    self.activity.as_obj(),
                    "pollOAuthCallbackUrl",
                    "()Ljava/lang/String;",
                    &[],
                )
                .ok()
                .and_then(|v| v.l().ok());
            let out = res.and_then(|obj| {
                if obj.is_null() {
                    None
                } else {
                    let jstr = jni::objects::JString::from(obj);
                    env.get_string(&jstr)
                        .ok()
                        .and_then(|s| s.to_str().ok().map(|v| v.to_string()))
                }
            });
            let _ = env.exception_clear();
            out
        }

        pub fn share_text(&self, title: &str, text: &str) {
            if let Ok(mut env) = self.vm.attach_current_thread() {
                if let (Ok(jtitle), Ok(jtext)) = (env.new_string(title), env.new_string(text)) {
                    let _ = env.call_method(
                        self.activity.as_obj(),
                        "shareText",
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        &[
                            jni::objects::JValue::from(&jtitle),
                            jni::objects::JValue::from(&jtext),
                        ],
                    );
                }
                let _ = env.exception_clear();
            }
        }
    }
}

// ==================== CROSS-PLATFORM UNIFIED SOUND & HAPTICS ENGINE ====================

pub struct SoundEngine {
    pub muted: bool,
    pub volume: f32,
    pub haptics_enabled: bool,
    pub weather_audio_enabled: bool,
    bank: SoundBank,
    step_flip: std::sync::atomic::AtomicBool,
    #[cfg(not(target_os = "android"))]
    _stream: Option<rodio::OutputStream>,
    #[cfg(not(target_os = "android"))]
    handle: Option<rodio::OutputStreamHandle>,
    #[cfg(target_os = "android")]
    android_mixer: android_backend::AndroidAudioMixer,
    #[cfg(target_os = "android")]
    android_haptics: Option<android_backend::AndroidHaptics>,
}

impl SoundEngine {
    pub fn new() -> Self {
        let bank = SoundBank::build();
        #[cfg(not(target_os = "android"))]
        {
            match rodio::OutputStream::try_default() {
                Ok((stream, handle)) => Self {
                    muted: false,
                    volume: 0.85,
                    haptics_enabled: true,
                    weather_audio_enabled: true,
                    bank,
                    step_flip: std::sync::atomic::AtomicBool::new(false),
                    _stream: Some(stream),
                    handle: Some(handle),
                },
                Err(_) => Self {
                    muted: false,
                    volume: 0.85,
                    haptics_enabled: true,
                    weather_audio_enabled: true,
                    bank,
                    step_flip: std::sync::atomic::AtomicBool::new(false),
                    _stream: None,
                    handle: None,
                },
            }
        }
        #[cfg(target_os = "android")]
        {
            Self {
                muted: false,
                volume: 0.85,
                haptics_enabled: true,
                weather_audio_enabled: true,
                bank,
                step_flip: std::sync::atomic::AtomicBool::new(false),
                android_mixer: android_backend::AndroidAudioMixer::start(),
                android_haptics: None,
            }
        }
    }

    #[cfg(target_os = "android")]
    pub fn attach_android_haptics(
        &mut self,
        vm_ptr: *mut std::ffi::c_void,
        activity_ptr: *mut std::ffi::c_void,
    ) {
        self.android_haptics = android_backend::AndroidHaptics::new(vm_ptr, activity_ptr);
    }

    #[cfg(target_os = "android")]
    pub fn set_suspended(&self, suspended: bool) {
        self.android_mixer.set_suspended(suspended);
    }

    #[cfg(not(target_os = "android"))]
    pub fn set_suspended(&self, _suspended: bool) {}

    pub fn trigger_haptic(&self, pattern: HapticPattern) {
        if !self.haptics_enabled {
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.trigger(pattern);
        }
        #[cfg(not(target_os = "android"))]
        let _ = pattern;
    }

    pub fn play_cue(&self, cue: SoundCue, haptic: Option<HapticPattern>) {
        if let Some(hp) = haptic {
            self.trigger_haptic(hp);
        }
        if self.muted || self.volume <= 0.01 {
            return;
        }
        let gain = self.volume.clamp(0.0, 1.0);
        let samples = self.bank.samples(cue);

        #[cfg(not(target_os = "android"))]
        if let Some(handle) = &self.handle {
            let scaled: Vec<f32> = samples.iter().map(|&s| (s * gain).clamp(-0.95, 0.95)).collect();
            let buf = rodio::buffer::SamplesBuffer::new(1, SAMPLE_RATE, scaled);
            let _ = handle.play_raw(buf);
        }

        #[cfg(target_os = "android")]
        self.android_mixer.push_voice(Arc::clone(samples), gain);
    }

    pub fn play_select(&self) {
        self.play_cue(SoundCue::Select, Some(HapticPattern::Select));
    }

    pub fn play_move(&self) {
        self.play_cue(SoundCue::Move, Some(HapticPattern::Move));
    }

    pub fn play_step(&self) {
        let flip = self
            .step_flip
            .fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
        let cue = if flip { SoundCue::StepA } else { SoundCue::StepB };
        self.play_cue(cue, Some(HapticPattern::Step));
    }

    pub fn play_capture(&self) {
        self.play_cue(SoundCue::Capture, Some(HapticPattern::Capture));
    }

    pub fn play_castle(&self) {
        self.play_cue(SoundCue::Castle, Some(HapticPattern::Castle));
    }

    pub fn play_check(&self) {
        self.play_cue(SoundCue::Check, Some(HapticPattern::Check));
    }

    pub fn play_promote(&self) {
        self.play_cue(SoundCue::Promote, Some(HapticPattern::Victory));
    }

    pub fn play_victory(&self) {
        self.play_cue(SoundCue::Victory, Some(HapticPattern::Victory));
    }

    pub fn play_defeat(&self) {
        self.play_cue(SoundCue::Defeat, Some(HapticPattern::Check));
    }

    pub fn play_low_clock(&self) {
        self.play_cue(SoundCue::LowClock, Some(HapticPattern::LowClock));
    }

    pub fn play_premove(&self) {
        self.play_cue(SoundCue::Premove, Some(HapticPattern::Select));
    }

    pub fn play_weather_scaled(&self, cue: SoundCue, scale: f32) {
        if self.muted || !self.weather_audio_enabled || self.volume <= 0.01 || scale <= 0.02 {
            return;
        }
        let gain = (self.volume * scale).clamp(0.0, 1.0);
        let samples = self.bank.samples(cue);

        #[cfg(not(target_os = "android"))]
        if let Some(handle) = &self.handle {
            let scaled: Vec<f32> = samples.iter().map(|&s| (s * gain).clamp(-0.95, 0.95)).collect();
            let buf = rodio::buffer::SamplesBuffer::new(1, SAMPLE_RATE, scaled);
            let _ = handle.play_raw(buf);
        }

        #[cfg(target_os = "android")]
        self.android_mixer.push_voice(Arc::clone(samples), gain);
    }

    pub fn play_thunder(&self) {
        self.play_weather_scaled(SoundCue::Thunder, 0.78);
    }

    pub fn show_soft_input(&self) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.show_soft_input();
        }
    }

    pub fn hide_soft_input(&self) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.hide_soft_input();
        }
    }

    pub fn prompt_text_input(&self, _title: &str, _initial: &str, _is_password: bool) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.prompt_text_input(_title, _initial, _is_password);
        }
    }

    pub fn poll_prompt_result(&self) -> Option<String> {
        #[cfg(target_os = "android")]
        {
            return self.android_haptics.as_ref().and_then(|h| h.poll_prompt_result());
        }
        #[cfg(not(target_os = "android"))]
        None
    }

    pub fn get_clipboard_text(&self) -> Option<String> {
        #[cfg(target_os = "android")]
        {
            return self.android_haptics.as_ref().and_then(|h| h.get_clipboard_text());
        }
        #[cfg(not(target_os = "android"))]
        None
    }

    pub fn set_clipboard_text(&self, _text: &str) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.set_clipboard_text(_text);
        }
    }

    pub fn get_safe_insets_px(&self) -> [i32; 4] {
        #[cfg(target_os = "android")]
        {
            return self
                .android_haptics
                .as_ref()
                .map(|h| h.get_safe_insets_px())
                .unwrap_or([0; 4]);
        }
        #[cfg(not(target_os = "android"))]
        [0; 4]
    }

    pub fn consume_back_press(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            return self
                .android_haptics
                .as_ref()
                .map(|h| h.consume_back_press())
                .unwrap_or(false);
        }
        #[cfg(not(target_os = "android"))]
        false
    }

    pub fn finish_app(&self) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.finish_app();
        }
    }

    pub fn open_external_url(&self, url: &str) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.open_external_url(url);
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let safe_url = url.replace('"', "");
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", ""])
                .raw_arg(format!("\"{}\"", safe_url))
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(url).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    pub fn poll_oauth_callback(&self) -> Option<String> {
        #[cfg(target_os = "android")]
        {
            return self
                .android_haptics
                .as_ref()
                .and_then(|h| h.poll_oauth_callback());
        }
        #[cfg(not(target_os = "android"))]
        None
    }

    pub fn share_text(&self, _title: &str, _text: &str) {
        #[cfg(target_os = "android")]
        if let Some(h) = &self.android_haptics {
            h.share_text(_title, _text);
        }
    }
}
