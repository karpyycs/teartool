//! The interface sounds and how loud each one is.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    SwitchOn,
    SwitchOff,
    DropdownOpen,
    DropdownClose,
    ButtonPress,
    TabSwitch,
    Success,
    Error,
    OptimizeComplete,
}

impl SoundCue {
    #[cfg(windows)]
    pub const ALL: [Self; 9] = [
        Self::SwitchOn, Self::SwitchOff, Self::DropdownOpen, Self::DropdownClose,
        Self::ButtonPress, Self::TabSwitch, Self::Success, Self::Error, Self::OptimizeComplete,
    ];

    /// Exact file name of the built-in recording in `assets/sounds/`.
    #[cfg(any(test, not(windows)))]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::SwitchOn | Self::DropdownOpen | Self::ButtonPress => "click_002.wav",
            Self::SwitchOff | Self::DropdownClose | Self::TabSwitch => "click_003.wav",
            Self::Success => "box_shine.mp3",
            Self::OptimizeComplete => "published.wav",
            Self::Error => "bong_001.wav",
        }
    }

    /// Cues that swell in softly; their front must not be trimmed away.
    #[cfg(windows)]
    pub const fn swell(self) -> bool {
        matches!(self, Self::Success | Self::OptimizeComplete)
    }

    /// Peak level in dBFS. Sounds heard most often sit lowest.
    pub const fn level_db(self) -> f32 {
        match self {
            Self::SwitchOn => -15.0,
            Self::SwitchOff => -16.0,
            Self::ButtonPress => -15.5,
            Self::DropdownOpen => -17.0,
            Self::DropdownClose => -17.5,
            Self::TabSwitch => -17.5,
            Self::Success => -13.5,
            Self::OptimizeComplete => -12.5,
            Self::Error => -14.5,
        }
    }
}
