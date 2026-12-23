//! Stands in for the Windows modules in the browser. It only has the types the UI names; without a
//! worker, `state.rs` plays every flow with sample data.
#![allow(dead_code)]

pub mod cues;
pub mod messages;

pub const SANDBOX: bool = true;

pub mod audio {
    pub use crate::sys::cues::SoundCue;

    #[wasm_bindgen::prelude::wasm_bindgen(
        inline_js = "export function playCue(file, peak) { globalThis.__tearPlaySound?.(file, peak); }"
    )]
    extern "C" {
        #[wasm_bindgen(js_name = playCue)]
        fn play_cue(file: &str, peak: f32);
    }

    /// The page plays the recordings, so they are not part of the download.
    pub struct Audio;

    impl Audio {
        pub fn start() -> Self {
            Self
        }

        pub fn play(&self, cue: SoundCue, volume: f32) {
            play_cue(cue.file_name(), 10f32.powf(cue.level_db() / 20.0) * volume.clamp(0.0, 1.0));
        }
    }
}

pub mod backup {
    #[derive(Clone)]
    pub struct UserSettings {
        pub sound_enabled: bool,
        pub sound_volume: f32,
    }

    impl Default for UserSettings {
        fn default() -> Self {
            Self { sound_enabled: true, sound_volume: 0.45 }
        }
    }
}

pub mod cleanup_win {
    #[derive(Clone, Copy)]
    pub struct StorageInfo {
        pub total_gb: f32,
        pub used_gb: f32,
        pub cache_mb: f32,
    }
}

pub mod startup_win {
    #[derive(Clone)]
    pub struct StartupEntry {
        pub id: String,
        pub name: String,
        pub command: String,
        pub enabled: bool,
        pub machine: bool,
    }
}

pub mod debloat_win {
    pub fn windows_default_app_icon_rgba() -> Option<(u32, u32, Vec<u8>)> {
        None
    }
}

pub mod engine {
    pub use crate::sys::messages::*;

    /// Never started here.
    pub struct Engine {
        pub events: std::sync::mpsc::Receiver<Event>,
    }

    impl Engine {
        pub fn send(&self, _job: Job) {}
    }
}
