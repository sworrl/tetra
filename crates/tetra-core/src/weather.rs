use crate::clock::{Season, TetraClock};
use crate::coords::Face;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeatherKind {
    // Bloom weather
    BlisteringClear,
    SmogBreak,
    DryStorm,
    WildfireHaze,
    // Morker weather
    DeadCalmDark,
    ColdMist,
    ChasmaDust,
    MountainSnow,
}

impl WeatherKind {
    pub fn label(self) -> &'static str {
        match self {
            WeatherKind::BlisteringClear => "Blistering Clear",
            WeatherKind::SmogBreak => "Smog Cloud Break",
            WeatherKind::DryStorm => "Dry Lightning Storm",
            WeatherKind::WildfireHaze => "Wildfire Haze",
            WeatherKind::DeadCalmDark => "Dead Calm Dark",
            WeatherKind::ColdMist => "Cold Morker Mist",
            WeatherKind::ChasmaDust => "Chasma Dust Squall",
            WeatherKind::MountainSnow => "Mountain Snow",
        }
    }

    pub fn temp_offset_c(self) -> f32 {
        match self {
            WeatherKind::BlisteringClear => 4.0,
            WeatherKind::SmogBreak => -5.0,
            WeatherKind::DryStorm => -2.0,
            WeatherKind::WildfireHaze => 5.5,
            WeatherKind::DeadCalmDark => 0.0,
            WeatherKind::ColdMist => -3.5,
            WeatherKind::ChasmaDust => -1.5,
            WeatherKind::MountainSnow => -8.0,
        }
    }

    pub fn fog_density(self) -> f32 {
        match self {
            WeatherKind::BlisteringClear => 0.008,
            WeatherKind::SmogBreak => 0.022,
            WeatherKind::DryStorm => 0.026,
            WeatherKind::WildfireHaze => 0.036,
            WeatherKind::DeadCalmDark => 0.018,
            WeatherKind::ColdMist => 0.045,
            WeatherKind::ChasmaDust => 0.040,
            WeatherKind::MountainSnow => 0.038,
        }
    }

    pub fn sun_mult(self) -> f32 {
        match self {
            WeatherKind::BlisteringClear => 1.15,
            WeatherKind::SmogBreak => 0.48,
            WeatherKind::DryStorm => 0.55,
            WeatherKind::WildfireHaze => 0.72,
            WeatherKind::DeadCalmDark
            | WeatherKind::ColdMist
            | WeatherKind::ChasmaDust
            | WeatherKind::MountainSnow => 0.0,
        }
    }

    pub fn wind_strength(self) -> f32 {
        match self {
            WeatherKind::BlisteringClear | WeatherKind::DeadCalmDark => 0.2,
            WeatherKind::SmogBreak | WeatherKind::ColdMist => 0.5,
            WeatherKind::WildfireHaze => 0.65,
            WeatherKind::DryStorm | WeatherKind::MountainSnow => 0.9,
            WeatherKind::ChasmaDust => 1.0,
        }
    }

    pub fn precipitation_rate(self) -> f32 {
        match self {
            WeatherKind::SmogBreak => 0.008,
            WeatherKind::ColdMist => 0.005,
            WeatherKind::MountainSnow => 0.003,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WeatherState {
    pub kind: WeatherKind,
    pub intensity: f32,
    pub dev_override: Option<WeatherKind>,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            kind: WeatherKind::BlisteringClear,
            intensity: 0.6,
            dev_override: None,
        }
    }
}

impl WeatherState {
    pub fn sample_natural(seed: u64, clock: &TetraClock, face: Face) -> WeatherKind {
        let hour_slot = (clock.elapsed_sim_seconds / 3600.0).floor() as u64;
        let mut h = seed ^ hour_slot.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 27;
        let roll = h % 100;

        match (clock.season(), face) {
            (Season::Bloom, Face::Chasma) => {
                if roll < 55 {
                    WeatherKind::BlisteringClear
                } else if roll < 85 {
                    WeatherKind::ChasmaDust
                } else {
                    WeatherKind::DryStorm
                }
            }
            (Season::Bloom, _) => {
                if roll < 55 {
                    WeatherKind::BlisteringClear
                } else if roll < 75 {
                    WeatherKind::SmogBreak
                } else if roll < 90 {
                    WeatherKind::DryStorm
                } else {
                    WeatherKind::WildfireHaze
                }
            }
            (Season::Morker, Face::Chasma) => {
                if roll < 45 {
                    WeatherKind::DeadCalmDark
                } else if roll < 80 {
                    WeatherKind::ChasmaDust
                } else {
                    WeatherKind::MountainSnow
                }
            }
            (Season::Morker, _) => {
                if roll < 45 {
                    WeatherKind::DeadCalmDark
                } else if roll < 82 {
                    WeatherKind::ColdMist
                } else {
                    WeatherKind::MountainSnow
                }
            }
        }
    }

    pub fn effective_kind(&self) -> WeatherKind {
        self.dev_override.unwrap_or(self.kind)
    }
}
