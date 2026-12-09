use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;
use tetra_core::Season;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioKind {
    Footstep,
    ToolHit,
    Deconstruct,
    CollapseRumble,
    DoorCreak,
    ClunkSnap,
    JumpThud,
}

#[derive(Event, Debug, Clone, Copy)]
pub struct AudioEvent(pub AudioKind);

#[derive(Resource, Default)]
pub struct AudioUnlocked(pub bool);

#[derive(Component)]
pub struct AmbientAudioMarker {
    pub is_morker_hum: bool,
}

#[derive(Resource)]
pub struct AudioBank {
    pub wind_loop: Handle<AudioSource>,
    pub morker_hum: Handle<AudioSource>,
    pub footstep: Handle<AudioSource>,
    pub tool_hit: Handle<AudioSource>,
    pub deconstruct: Handle<AudioSource>,
    pub collapse_rumble: Handle<AudioSource>,
    pub door_creak: Handle<AudioSource>,
    pub clunk_snap: Handle<AudioSource>,
    pub jump_thud: Handle<AudioSource>,
    pub ambient_started: bool,
    pub last_clunk_state: Option<bool>,
}

fn encode_wav_pcm16(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let riff_len = 36 + data_len;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let q = (s.clamp(-1.0, 1.0) * 32760.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

fn lcg_noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*state >> 16) as f32 / 32768.0) - 1.0
}

fn synth_wind_loop(sr: u32, secs: f32) -> Vec<u8> {
    let n = (sr as f32 * secs) as usize;
    let mut out = Vec::with_capacity(n);
    let mut rng = 0x1234_5678u32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let swell = 0.55 + 0.45 * (t * std::f32::consts::TAU / secs).sin();
        let noise = lcg_noise(&mut rng);
        lp = lp * 0.96 + noise * 0.04;
        let whistle = (t * 210.0 * std::f32::consts::TAU).sin() * 0.04 * swell;
        let s = (lp * 2.2 * swell + whistle) * 0.35;
        out.push(s);
    }
    encode_wav_pcm16(sr, &out)
}

fn synth_hum_loop(sr: u32, secs: f32) -> Vec<u8> {
    let n = (sr as f32 * secs) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / sr as f32;
        let f1 = (t * 58.0 * std::f32::consts::TAU).sin() * 0.22;
        let f2 = (t * 116.0 * std::f32::consts::TAU).sin() * 0.09;
        let pulse = 0.85 + 0.15 * (t * 2.0 * std::f32::consts::TAU).sin();
        out.push((f1 + f2) * pulse * 0.45);
    }
    encode_wav_pcm16(sr, &out)
}

fn synth_impact(sr: u32, secs: f32, f0: f32, f1: f32, noise_mix: f32, seed: u32) -> Vec<u8> {
    let n = (sr as f32 * secs) as usize;
    let mut out = Vec::with_capacity(n);
    let mut rng = seed;
    let mut phase = 0.0f32;
    let mut lp = 0.0f32;
    for i in 0..n {
        let p = i as f32 / n as f32;
        let env = (1.0 - p).powf(2.2);
        let freq = f0 + (f1 - f0) * p;
        phase += freq * std::f32::consts::TAU / sr as f32;
        let tone = phase.sin();
        lp = lp * 0.72 + lcg_noise(&mut rng) * 0.28;
        let s = (tone * (1.0 - noise_mix) + lp * noise_mix) * env * 0.82;
        out.push(s);
    }
    encode_wav_pcm16(sr, &out)
}

pub fn init_audio_bank(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let sr = 22_050;
    let add = |sources: &mut Assets<AudioSource>, bytes: Vec<u8>| -> Handle<AudioSource> {
        sources.add(AudioSource {
            bytes: bytes.into(),
        })
    };

    commands.insert_resource(AudioBank {
        wind_loop: add(&mut sources, synth_wind_loop(sr, 3.0)),
        morker_hum: add(&mut sources, synth_hum_loop(sr, 2.0)),
        footstep: add(&mut sources, synth_impact(sr, 0.11, 145.0, 52.0, 0.70, 11)),
        tool_hit: add(&mut sources, synth_impact(sr, 0.18, 420.0, 120.0, 0.45, 22)),
        deconstruct: add(&mut sources, synth_impact(sr, 0.34, 210.0, 68.0, 0.68, 33)),
        collapse_rumble: add(&mut sources, synth_impact(sr, 1.15, 78.0, 32.0, 0.78, 44)),
        door_creak: add(&mut sources, synth_impact(sr, 0.28, 195.0, 275.0, 0.32, 55)),
        clunk_snap: add(&mut sources, synth_impact(sr, 0.22, 160.0, 72.0, 0.38, 66)),
        jump_thud: add(&mut sources, synth_impact(sr, 0.16, 115.0, 48.0, 0.55, 77)),
        ambient_started: false,
        last_clunk_state: None,
    });
}

pub fn unlock_and_tick_ambient_audio(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    screen: Res<crate::ui::ScreenState>,
    world_state: Res<crate::ClientWorldState>,
    mut unlocked: ResMut<AudioUnlocked>,
    mut bank: ResMut<AudioBank>,
    mut ev_audio: EventWriter<AudioEvent>,
    mut q_amb: Query<(&AmbientAudioMarker, &mut AudioSink)>,
) {
    if !unlocked.0
        && (mouse.get_just_pressed().next().is_some() || keys.get_just_pressed().next().is_some())
    {
        unlocked.0 = true;
    }
    if !unlocked.0 {
        return;
    }

    if *screen == crate::ui::ScreenState::Playing && !bank.ambient_started {
        bank.ambient_started = true;
        commands.spawn((
            AmbientAudioMarker {
                is_morker_hum: false,
            },
            AudioPlayer::new(bank.wind_loop.clone()),
            PlaybackSettings {
                mode: PlaybackMode::Loop,
                volume: Volume::new(0.14),
                ..default()
            },
        ));
        commands.spawn((
            AmbientAudioMarker {
                is_morker_hum: true,
            },
            AudioPlayer::new(bank.morker_hum.clone()),
            PlaybackSettings {
                mode: PlaybackMode::Loop,
                volume: Volume::new(0.0),
                ..default()
            },
        ));
    }

    let is_playing = *screen == crate::ui::ScreenState::Playing;
    let is_morker = world_state.clock.season() == Season::Morker;
    let wind_vol = if is_playing {
        let base = if is_morker { 0.16 } else { 0.12 };
        (base + world_state.weather.kind.wind_strength() * 0.10).clamp(0.05, 0.32)
    } else {
        0.04
    };
    let hum_vol = if is_playing && is_morker { 0.14 } else { 0.0 };
    for (marker, sink) in &mut q_amb {
        sink.set_volume(if marker.is_morker_hum { hum_vol } else { wind_vol });
    }

    let clunk_now =
        world_state.clock.season() == Season::Morker && world_state.clock.clunk_lights_on();
    if let Some(prev) = bank.last_clunk_state {
        if prev != clunk_now && *screen == crate::ui::ScreenState::Playing {
            ev_audio.send(AudioEvent(AudioKind::ClunkSnap));
        }
    }
    bank.last_clunk_state = Some(clunk_now);
}

pub fn play_audio_events(
    mut commands: Commands,
    unlocked: Res<AudioUnlocked>,
    bank: Res<AudioBank>,
    mut events: EventReader<AudioEvent>,
) {
    if !unlocked.0 {
        events.clear();
        return;
    }
    for (idx, ev) in events.read().enumerate() {
        if idx >= 6 {
            break;
        }
        let (handle, vol) = match ev.0 {
            AudioKind::Footstep => (bank.footstep.clone(), 0.22),
            AudioKind::ToolHit => (bank.tool_hit.clone(), 0.42),
            AudioKind::Deconstruct => (bank.deconstruct.clone(), 0.48),
            AudioKind::CollapseRumble => (bank.collapse_rumble.clone(), 0.68),
            AudioKind::DoorCreak => (bank.door_creak.clone(), 0.38),
            AudioKind::ClunkSnap => (bank.clunk_snap.clone(), 0.52),
            AudioKind::JumpThud => (bank.jump_thud.clone(), 0.32),
        };
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings {
                mode: PlaybackMode::Despawn,
                volume: Volume::new(vol),
                ..default()
            },
        ));
    }
}
