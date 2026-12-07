//! Tempo divisions and factory presets.

use crate::engine::Settings;
use nih_plug::prelude::Enum;

#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum EchoDivision {
    #[name = "1/32"]
    ThirtySecond,
    #[name = "1/16 T"]
    SixteenthTriplet,
    #[name = "1/16"]
    Sixteenth,
    #[name = "1/16 ."]
    SixteenthDotted,
    #[name = "1/8 T"]
    EighthTriplet,
    #[name = "1/8"]
    Eighth,
    #[name = "1/8 ."]
    EighthDotted,
    #[name = "1/4 T"]
    QuarterTriplet,
    #[name = "1/4"]
    Quarter,
    #[name = "1/4 ."]
    QuarterDotted,
    #[name = "1/2"]
    Half,
}

impl EchoDivision {
    /// Length in quarter-note beats.
    pub fn beats(self) -> f32 {
        match self {
            Self::ThirtySecond => 0.125,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthDotted => 0.375,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Quarter => 1.0,
            Self::QuarterDotted => 1.5,
            Self::Half => 2.0,
        }
    }

    pub fn ms(self, bpm: f32) -> f32 {
        60_000.0 / bpm.max(1.0) * self.beats()
    }
}

#[derive(Enum, Debug, PartialEq, Eq, Clone, Copy)]
pub enum LfoDivision {
    #[name = "1/4"]
    Quarter,
    #[name = "1/2"]
    Half,
    #[name = "1 bar"]
    OneBar,
    #[name = "2 bars"]
    TwoBars,
    #[name = "4 bars"]
    FourBars,
    #[name = "8 bars"]
    EightBars,
    #[name = "16 bars"]
    SixteenBars,
}

impl LfoDivision {
    /// Length of one LFO cycle in quarter-note beats (4/4).
    pub fn beats(self) -> f32 {
        match self {
            Self::Quarter => 1.0,
            Self::Half => 2.0,
            Self::OneBar => 4.0,
            Self::TwoBars => 8.0,
            Self::FourBars => 16.0,
            Self::EightBars => 32.0,
            Self::SixteenBars => 64.0,
        }
    }

    pub fn hz(self, bpm: f32) -> f32 {
        bpm.max(1.0) / 60.0 / self.beats()
    }
}

pub struct Preset {
    pub name: &'static str,
    pub settings: Settings,
    /// `Some` = echo locked to tempo, `None` = free echo time from `settings`.
    pub echo_sync: Option<EchoDivision>,
    /// `Some` = LFO locked to tempo, `None` = free rate from `settings`.
    pub rate_sync: Option<LfoDivision>,
}

const BASE: Settings = Settings::DEFAULT;

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Init",
        settings: BASE,
        echo_sync: Some(EchoDivision::EighthDotted),
        rate_sync: None,
    },
    Preset {
        name: "Gentle Haze",
        settings: Settings {
            rate_hz: 0.15,
            warp: 0.2,
            phaser: 0.35,
            resonance: 0.3,
            echo: 0.15,
            feedback: 0.35,
            space: 0.35,
            decay_s: 3.0,
            shimmer: 0.0,
            width: 1.2,
            ..BASE
        },
        echo_sync: Some(EchoDivision::QuarterDotted),
        rate_sync: None,
    },
    Preset {
        name: "Liquid Dream",
        settings: Settings {
            rate_hz: 0.3,
            warp: 0.55,
            phaser: 0.5,
            resonance: 0.5,
            echo: 0.3,
            feedback: 0.5,
            space: 0.5,
            decay_s: 6.0,
            shimmer: 0.25,
            width: 1.4,
            ..BASE
        },
        echo_sync: Some(EchoDivision::EighthDotted),
        rate_sync: Some(LfoDivision::TwoBars),
    },
    Preset {
        name: "Kaleidoscope",
        settings: Settings {
            rate_hz: 1.2,
            warp: 0.35,
            phaser: 0.9,
            resonance: 0.8,
            echo: 0.35,
            feedback: 0.6,
            space: 0.4,
            decay_s: 4.0,
            shimmer: 0.4,
            width: 1.7,
            ..BASE
        },
        echo_sync: Some(EchoDivision::Sixteenth),
        rate_sync: Some(LfoDivision::OneBar),
    },
    Preset {
        name: "Cathedral of Light",
        settings: Settings {
            rate_hz: 0.1,
            warp: 0.15,
            phaser: 0.2,
            resonance: 0.2,
            echo: 0.2,
            feedback: 0.4,
            space: 0.9,
            decay_s: 14.0,
            shimmer: 0.8,
            width: 1.6,
            ..BASE
        },
        echo_sync: Some(EchoDivision::Quarter),
        rate_sync: Some(LfoDivision::FourBars),
    },
    Preset {
        name: "Total Melt",
        settings: Settings {
            trip: 0.8,
            rate_hz: 2.5,
            warp: 0.8,
            phaser: 0.8,
            resonance: 0.85,
            echo: 0.45,
            feedback: 0.6,
            space: 0.3,
            decay_s: 3.0,
            shimmer: 0.15,
            width: 1.9,
            ..BASE
        },
        echo_sync: Some(EchoDivision::EighthTriplet),
        rate_sync: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_math() {
        assert!((EchoDivision::EighthDotted.ms(120.0) - 375.0).abs() < 1e-3);
        assert!((EchoDivision::Quarter.ms(90.0) - 666.667).abs() < 1e-2);
        assert!((LfoDivision::OneBar.hz(120.0) - 0.5).abs() < 1e-6);
    }
}
