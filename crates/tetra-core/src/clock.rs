use crate::coords::Face;
use serde::{Deserialize, Serialize};

pub const SIM_SECONDS_PER_DAY: f64 = 86_400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    /// 365 days of continuous sun.
    Bloom,
    /// 730 days of continuous darkness.
    Morker,
}

impl Season {
    pub fn label(self) -> &'static str {
        match self {
            Season::Bloom => "Bloom",
            Season::Morker => "Morker",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Holiday {
    None,
    /// Start of Bloom / end of Morker.
    SigurdagFest,
    /// Middle of Bloom.
    Jaanisol,
    /// End of Bloom / start of Morker.
    SamhainNacht,
    /// Middle of Morker.
    Yuule,
}

impl Holiday {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Holiday::None => None,
            Holiday::SigurdagFest => Some("Sigurdag Fest"),
            Holiday::Jaanisol => Some("Jaanisol"),
            Holiday::SamhainNacht => Some("Samhain Nacht"),
            Holiday::Yuule => Some("Yuule"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClockConfig {
    pub day_time_scale: f64,
    pub bloom_days: u32,
    pub morker_days: u32,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            day_time_scale: 3.0,
            bloom_days: 365,
            morker_days: 730,
        }
    }
}

/// Global Tetra calendar and seasonal state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TetraClock {
    pub elapsed_sim_seconds: f64,
    pub config: ClockConfig,
    pub dev_season_override: Option<Season>,
}

impl Default for TetraClock {
    fn default() -> Self {
        Self {
            elapsed_sim_seconds: 0.25 * SIM_SECONDS_PER_DAY,
            config: ClockConfig::default(),
            dev_season_override: None,
        }
    }
}

impl TetraClock {
    pub fn with_config(config: ClockConfig) -> Self {
        Self {
            elapsed_sim_seconds: 0.25 * SIM_SECONDS_PER_DAY,
            config,
            dev_season_override: None,
        }
    }

    /// Advances the clock by `real_dt_secs * day_time_scale` simulated seconds.
    /// Returns the elapsed simulated seconds added.
    pub fn advance(&mut self, real_dt_secs: f64) -> f64 {
        let sim_dt = real_dt_secs.max(0.0) * self.config.day_time_scale.max(0.0);
        self.elapsed_sim_seconds += sim_dt;
        sim_dt
    }

    pub fn days_per_tetra_year(&self) -> u32 {
        (self.config.bloom_days + self.config.morker_days).max(1)
    }

    pub fn total_sim_days(&self) -> u64 {
        (self.elapsed_sim_seconds / SIM_SECONDS_PER_DAY).floor().max(0.0) as u64
    }

    pub fn tetra_year(&self) -> u32 {
        (self.total_sim_days() / self.days_per_tetra_year() as u64) as u32 + 1
    }

    /// Zero-based day within the current Tetra year.
    pub fn day_of_year(&self) -> u32 {
        (self.total_sim_days() % self.days_per_tetra_year() as u64) as u32
    }

    /// Normalized time of day in `0.0..1.0`.
    pub fn time_of_day(&self) -> f32 {
        let day_sec = self.elapsed_sim_seconds.rem_euclid(SIM_SECONDS_PER_DAY);
        (day_sec / SIM_SECONDS_PER_DAY) as f32
    }

    pub fn season(&self) -> Season {
        if let Some(forced) = self.dev_season_override {
            return forced;
        }
        if self.day_of_year() < self.config.bloom_days {
            Season::Bloom
        } else {
            Season::Morker
        }
    }

    /// Countdown hours remaining until the next season shift (Bloom 8,760h -> 0, Morker 17,520h -> 0).
    pub fn hours_until_season_shift(&self) -> u32 {
        let day = self.day_of_year();
        let frac_hour = (self.time_of_day() * 24.0).floor().clamp(0.0, 23.0) as u32;
        match self.season() {
            Season::Bloom => {
                let total = self.config.bloom_days * 24;
                let elapsed = day.min(self.config.bloom_days) * 24 + frac_hour;
                total.saturating_sub(elapsed)
            }
            Season::Morker => {
                let total = self.config.morker_days * 24;
                let morker_day = day.saturating_sub(self.config.bloom_days).min(self.config.morker_days);
                let elapsed = morker_day * 24 + frac_hour;
                total.saturating_sub(elapsed)
            }
        }
    }

    pub fn holiday(&self) -> Holiday {
        let d = self.day_of_year();
        let b = self.config.bloom_days;
        let m = self.config.morker_days;
        if d == 0 {
            Holiday::SigurdagFest
        } else if d == b / 2 {
            Holiday::Jaanisol
        } else if d == b {
            Holiday::SamhainNacht
        } else if d == b + m / 2 {
            Holiday::Yuule
        } else {
            Holiday::None
        }
    }

    /// In Morker, municipal generator lights clunk on for the work day and off at night.
    pub fn clunk_lights_on(&self) -> bool {
        match self.season() {
            Season::Bloom => false,
            Season::Morker => {
                let t = self.time_of_day();
                (0.25..0.85).contains(&t)
            }
        }
    }

    /// Ambient temperature in Celsius driven by season, face, and elevation.
    pub fn ambient_temp_c(&self, face: Face, elevation_m: f32) -> f32 {
        let base = match (face, self.season()) {
            (Face::Innangaard, Season::Bloom) => 36.0,
            (Face::Innangaard, Season::Morker) => 7.0,
            (Face::Chasma, Season::Bloom) => 44.0,
            (Face::Chasma, Season::Morker) => -4.0,
            (Face::Perata, Season::Bloom) => 8.0,
            (Face::Perata, Season::Morker) => -22.0,
            (Face::Neder, _) => -18.0,
        };
        let lapse = (elevation_m.max(0.0) / 100.0) * 1.4;
        base - lapse
    }
}
