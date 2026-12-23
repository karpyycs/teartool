//! Interface sounds: decoded once, mixed on one background thread that opens the audio
//! device on the first sound and never blocks the UI.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

pub use crate::sys::cues::SoundCue;

pub const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const MAX_VOICES: usize = 8;
const CUE_RATE_LIMIT: Duration = Duration::from_millis(20);
/// Sounds longer than this are cut; chimes keep their reverb tail.
const MAX_SECONDS: usize = 6;

const CLICK_2: &[u8] = include_bytes!("../../assets/sounds/click_002.wav");
const CLICK_3: &[u8] = include_bytes!("../../assets/sounds/click_003.wav");
const BONG_1: &[u8] = include_bytes!("../../assets/sounds/bong_001.wav");
const BOX_SHINE: &[u8] = include_bytes!("../../assets/sounds/box_shine.mp3");
const PUBLISHED: &[u8] = include_bytes!("../../assets/sounds/published.wav");

impl SoundCue {
    /// File name (without extension) of a custom sound.
    const fn file_stem(self) -> &'static str {
        match self {
            Self::SwitchOn => "switch_on",
            Self::SwitchOff => "switch_off",
            Self::DropdownOpen => "dropdown_open",
            Self::DropdownClose => "dropdown_close",
            Self::ButtonPress => "button_press",
            Self::TabSwitch => "tab_switch",
            Self::Success => "success",
            Self::Error => "error",
            Self::OptimizeComplete => "optimize_complete",
        }
    }

    /// The built-in recording, embedded once per sound file.
    const fn recording(self) -> &'static [u8] {
        match self {
            Self::SwitchOn => CLICK_2,
            Self::SwitchOff => CLICK_3,
            Self::DropdownOpen => CLICK_2,
            Self::DropdownClose => CLICK_3,
            Self::ButtonPress => CLICK_2,
            Self::TabSwitch => CLICK_3,
            Self::Success => BOX_SHINE,
            Self::OptimizeComplete => PUBLISHED,
            Self::Error => BONG_1,
        }
    }

}

struct Pack([Option<Arc<[f32]>>; SoundCue::ALL.len()]);

impl Pack {
    fn load() -> Self {
        Self(SoundCue::ALL.map(|cue| load_custom(cue).or_else(|| decode(cue, cue.recording().to_vec()))))
    }
}

/// The user's own `%APPDATA%\Tear\sounds\<cue>.ogg`, `.wav` or `.mp3`, if there is one.
fn load_custom(cue: SoundCue) -> Option<Arc<[f32]>> {
    let dir = crate::sys::backup::user_dir()?.join("sounds");
    let bytes = ["ogg", "wav", "mp3"]
        .iter()
        .find_map(|ext| std::fs::read(dir.join(format!("{}.{ext}", cue.file_stem()))).ok())?;
    decode(cue, bytes)
}

/// 48 kHz interleaved stereo at the cue's level, with edges that cannot click.
fn decode(cue: SoundCue, bytes: Vec<u8>) -> Option<Arc<[f32]>> {
    const EDGE_FRAMES: usize = SAMPLE_RATE as usize / 500;
    let stereo = CHANNELS as usize;
    let decoder = rodio::Decoder::new(std::io::Cursor::new(bytes)).ok()?;
    let mut samples: Vec<f32> = rodio::source::UniformSourceIterator::new(decoder, CHANNELS, SAMPLE_RATE)
        .take(MAX_SECONDS * SAMPLE_RATE as usize * stereo)
        .collect();
    samples.truncate(samples.len() / stereo * stereo);
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if !peak.is_finite() || peak < 1e-4 {
        return None;
    }
    // Encoders pad the start with silence, which would be heard as a late click. Swells that fade
    // in softly need a gentler threshold so their front is kept, not clipped away.
    let lead = if cue.swell() { peak * 0.002 } else { peak * 0.01 };
    let quiet = samples.iter().position(|s| s.abs() > lead).unwrap_or(0) / stereo;
    samples.drain(..quiet.saturating_sub(EDGE_FRAMES) * stereo);
    let gain = 10f32.powf(cue.level_db() / 20.0) / peak;
    let frames = samples.len() / stereo;
    for (i, frame) in samples.chunks_exact_mut(stereo).enumerate() {
        let edge = (i.min(frames - 1 - i) as f32 / EDGE_FRAMES as f32).min(1.0);
        frame.iter_mut().for_each(|s| *s *= gain * edge);
    }
    Some(samples.into())
}

/// Plays a shared buffer once and frees its voice slot when dropped by the mixer.
struct Voice {
    samples: Arc<[f32]>,
    pos: usize,
    volume: f32,
    active: Arc<AtomicUsize>,
}

impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = *self.samples.get(self.pos)?;
        self.pos += 1;
        Some(s * self.volume)
    }
}

impl rodio::Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        CHANNELS
    }
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Handle held by the UI. Sending never blocks; dropping it ends the audio thread.
pub struct Audio(Sender<(SoundCue, f32)>);

impl Audio {
    pub fn start() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || run(&rx));
        Self(tx)
    }

    pub fn play(&self, cue: SoundCue, volume: f32) {
        let _ = self.0.send((cue, volume.clamp(0.0, 1.0)));
    }
}

fn run(rx: &Receiver<(SoundCue, f32)>) {
    let pack = Pack::load();
    let mut stream: Option<rodio::OutputStream> = None;
    let mut retry_at: Option<Instant> = None;
    let mut last_played: [Option<Instant>; SoundCue::ALL.len()] = [None; SoundCue::ALL.len()];
    let active = Arc::new(AtomicUsize::new(0));
    while let Ok((cue, volume)) = rx.recv() {
        let slot = cue as usize;
        let now = Instant::now();
        if last_played[slot].is_some_and(|t| now.duration_since(t) < CUE_RATE_LIMIT) {
            continue;
        }
        last_played[slot] = Some(now);
        if stream.is_none() && retry_at.is_none_or(|t| now >= t) {
            match rodio::OutputStreamBuilder::open_default_stream() {
                Ok(mut opened) => {
                    opened.log_on_drop(false);
                    stream = Some(opened);
                }
                // No output device: stay silent and look again later, not on every click.
                Err(_) => retry_at = Some(now + Duration::from_secs(10)),
            }
        }
        let (Some(stream), Some(samples)) = (&stream, &pack.0[slot]) else { continue };
        if active.load(Ordering::Relaxed) >= MAX_VOICES {
            continue;
        }
        active.fetch_add(1, Ordering::Relaxed);
        stream.mixer().add(Voice { samples: samples.clone(), pos: 0, volume, active: active.clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_dsp_buffers_valid_and_click_free() {
        let mut total = 0;
        for cue in SoundCue::ALL {
            let s = decode(cue, cue.recording().to_vec()).unwrap_or_else(|| panic!("{cue:?} does not decode"));
            total += s.len() * 4;
            assert!(!s.is_empty() && s.len().is_multiple_of(2), "{cue:?}");
            assert!(s.iter().all(|v| v.is_finite()), "{cue:?}");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.02..=0.55).contains(&peak), "{cue:?} peak {peak}");
            for edge in [s[0], s[1], s[s.len() - 2], s[s.len() - 1]] {
                assert!(edge.abs() < 0.005, "{cue:?} clicks: {edge}");
            }
            // A sound that starts late would feel detached from the click that caused it;
            // swelling chimes are allowed their fade-in.
            let start = s.iter().position(|v| v.abs() > peak * 0.1).unwrap() / 2;
            println!(
                "{} {cue:?}: {} ms duration, attack {} ms, peak {peak:.3}",
                cue.file_name(),
                s.len() / 96,
                start / 48
            );
            if !cue.swell() {
                assert!(start / 48 < 40, "{cue:?} starts {} ms late", start / 48);
            }
        }
        println!("audio_dsp_buffers_valid_and_click_free cues={} bytes={total}", SoundCue::ALL.len());
    }
}
