use psxel_engine::{Audio, SoundId};

use crate::beats::{self, Beats};
use crate::biome::Weather;
use crate::car::Ground;
use crate::codriver::{self, Word};
use crate::daytime;
use crate::music::{Cue, Music};

macro_rules! asset {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/sounds/", $name, ".wav"))
    };
}

const ENGINE_RPMS: [f32; 6] = [1000.0, 2000.0, 3000.0, 4500.0, 6000.0, 7500.0];
const OVERRUN_RPMS: [f32; 3] = [2000.0, 4500.0, 7000.0];
const OVERRUN_SHARE: f32 = 0.85;
const OVERRUN_LEVEL: f32 = 0.55;
const OVERRUN_FROM: f32 = 1500.0;
const ENGINE_LEVEL: f32 = 0.85;
const VOICE_LEVEL: f32 = 0.9;
const VOICE_TIER_LEVEL: [f32; 3] = [1.2, 1.2, 1.3];
const VOICE_DRIVE: [f32; 3] = [0.0, 0.0, 2.5];
const VOICE_OVERLAP: f64 = 0.04;
const VOICE_GAP: f64 = 0.4;
const VOICE_LAG: f64 = 1.2;
const ENGINE_IDLE_LOAD: f32 = 0.35;
const PUNCH_STAB: f32 = 0.15;
const PUNCH_DECAY: f32 = 0.93;
const PUNCH_GAIN: f32 = 0.35;
const LOPE_STEP: f32 = std::f32::consts::TAU / 60.0;
const LOPE_RATES: [f32; 4] = [1.3, 2.9, 4.7, 7.3];
const LOPE_WEIGHTS: [f32; 4] = [0.6, 0.5, 0.35, 0.25];
const LOPE_DEPTH: f32 = 0.0105;
const LOPE_SWELL: f32 = 16.0;
const BLIP_GAIN: f32 = 1.4;
const ENGINE_CHANNEL: usize = 0;
const OVERRUN_CHANNEL: usize = 6;
const SURFACE_CHANNEL: usize = 10;
const SKID_LOOSE_CHANNEL: usize = 20;
const SKID_TARMAC_CHANNEL: usize = 21;
const WIND_CHANNEL: usize = 22;
const RAIN_CHANNEL: usize = 23;
const JUNGLE_CHANNEL: usize = 24;
const BIRDS_CHANNEL: usize = 25;
const STREAM_CHANNEL: usize = 26;
const JUNGLE_VOLUME: f32 = 0.4;
const BIRDS_VOLUME: f32 = 0.3;
const STREAM_VOLUME: f32 = 0.5;
const STORM_CHANNEL: usize = 27;
const GUSTS_CHANNEL: usize = 28;
const COUNTRY_BIRDS_CHANNEL: usize = 29;
const NIGHT_CHANNEL: usize = 33;
const STORM_VOLUME: f32 = 0.45;
const GUSTS_VOLUME: f32 = 0.35;
const COUNTRY_BIRDS_VOLUME: f32 = 0.22;
const NIGHT_VOLUME: f32 = 0.3;
const RAIN_VOLUME: f32 = 0.32;
const MUSIC_VOLUME: f32 = 0.7;
const MUSIC_SPEED_LIFT: f32 = 0.25;
const BEATS_SPEED_FROM: f32 = 5.0;
const BEATS_SPEED_RANGE: f32 = 30.0;
const BEATS_SPEED_SHARE: f32 = 0.65;
const BEATS_MOVING: f32 = 1.0;
const BEATS_VOLUME: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Gravel,
    Tarmac,
    Sand,
    Snow,
}

impl Surface {
    pub fn from_name(name: &str) -> Self {
        match name {
            "TARMAC" => Self::Tarmac,
            "SAND" => Self::Sand,
            "SNOW" => Self::Snow,
            _ => Self::Gravel,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Effect {
    Thud,
    Pop,
    Crackle,
    Thunder,
    Call,
    Splash,
}

#[derive(Clone, Copy, Default)]
pub struct Mix {
    pub rpm: f32,
    pub throttle: f32,
    pub speed: f32,
    pub slide: f32,
    pub handbrake: bool,
    pub airborne: bool,
    pub ground: Option<Ground>,
    pub surface: Option<Surface>,
    pub weather: Option<Weather>,
    pub precipitation: f32,
    pub storm: f32,
    pub gusts: f32,
    pub country_birds: f32,
    pub insects: f32,
    pub biomes: (usize, usize, f32),
    pub clock: f32,
    pub rhythm: f32,
    pub reverb: f32,
    pub engine_volume: f32,
    pub blip: f32,
    pub jungle: f32,
    pub birds: f32,
    pub stream: (f32, f32),
    pub listener: Listener,
    pub racing: bool,
    pub countdown: Option<f32>,
    pub fill: bool,
}

#[derive(Clone, Copy)]
pub struct Listener {
    pub gain: f32,
    pub pan: f32,
    pub rate: f32,
    pub calls: bool,
}

impl Default for Listener {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            rate: 1.0,
            calls: true,
        }
    }
}

struct Voice {
    clips: Vec<[(SoundId, f64); codriver::TIERS]>,
}

fn load_voice(audio: &mut Audio, bytes: &[u8], drive: f32) -> SoundId {
    if drive <= 0.0 {
        return audio.load_wav(bytes);
    }
    let Some(sound) = psxel_engine::audio::decode_wav(bytes) else {
        return audio.load_wav(bytes);
    };
    let peak = sound
        .samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
        .max(1e-4);
    let samples = sound
        .samples
        .iter()
        .map(|sample| (sample / peak * drive).tanh() / drive.tanh() * peak)
        .collect();
    audio.load_samples(sound.rate, samples)
}

fn clip_length(bytes: &[u8]) -> f64 {
    psxel_engine::audio::decode_wav(bytes).map_or(0.0, |sound| {
        sound.samples.len() as f64 / sound.rate.max(1) as f64
    })
}

struct Bank {
    engines: Vec<SoundId>,
    overruns: Vec<SoundId>,
    surfaces: [(Surface, SoundId); 4],
    skid_loose: SoundId,
    skid_tarmac: SoundId,
    wind: SoundId,
    rain: SoundId,
    jungle: SoundId,
    birds: SoundId,
    stream: SoundId,
    thud: SoundId,
    pop: SoundId,
    call: SoundId,
    splash: SoundId,
    storm: SoundId,
    gusts: SoundId,
    country_birds: SoundId,
    night: SoundId,
    crackle: SoundId,
    thunder: SoundId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioMode {
    All,
    NoMusic,
    MusicOnly,
    Silent,
}

impl AudioMode {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::NoMusic,
            Self::NoMusic => Self::MusicOnly,
            Self::MusicOnly => Self::Silent,
            Self::Silent => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "SOUND ON",
            Self::NoMusic => "MUSIC OFF",
            Self::MusicOnly => "MUSIC ONLY",
            Self::Silent => "SOUND OFF",
        }
    }

    fn music(self) -> bool {
        matches!(self, Self::All | Self::MusicOnly)
    }

    fn effects(self) -> f32 {
        f32::from(u8::from(matches!(self, Self::All | Self::NoMusic)))
    }
}

pub struct SoundSystem {
    bank: Option<Bank>,
    player: Option<Music>,
    beats: Option<Beats>,
    pending: Vec<(Effect, f32, f32)>,
    voice: Option<Voice>,
    phrases: Vec<(Vec<Word>, usize, bool)>,
    voice_free: f64,
    scheduled: Vec<(u32, Effect, f32, f32)>,
    pub mode: AudioMode,
    master: f32,
    lope: f32,
    punch: f32,
    last_throttle: f32,
}

impl Default for SoundSystem {
    fn default() -> Self {
        Self {
            bank: None,
            player: None,
            beats: None,
            pending: Vec::new(),
            voice: None,
            phrases: Vec::new(),
            voice_free: 0.0,
            scheduled: Vec::new(),
            mode: AudioMode::All,
            master: 0.0,
            lope: 0.0,
            punch: 0.0,
            last_throttle: 0.0,
        }
    }
}

impl SoundSystem {
    pub fn say(&mut self, words: Vec<Word>, tier: usize) {
        self.phrases
            .push((words, tier.min(codriver::TIERS - 1), false));
    }

    pub fn say_always(&mut self, words: Vec<Word>, tier: usize) {
        self.phrases
            .push((words, tier.min(codriver::TIERS - 1), true));
    }

    fn speak(&mut self, audio: &mut Audio, calls: bool, effects: f32) {
        if self.voice.is_none() {
            let clips = codriver::CLIPS
                .iter()
                .map(|tiers| {
                    let mut tier = 0;
                    tiers.map(|bytes| {
                        let drive = VOICE_DRIVE[tier];
                        tier += 1;
                        (load_voice(audio, bytes, drive), clip_length(bytes))
                    })
                })
                .collect();
            self.voice = Some(Voice { clips });
        }
        let voice = self.voice.as_ref().unwrap();
        let now = audio.now();
        for (words, tier, always) in self.phrases.drain(..) {
            if !calls || effects == 0.0 {
                continue;
            }
            let start = self.voice_free.max(now);
            if start - now > VOICE_LAG && !always {
                continue;
            }
            let mut at = start;
            for word in words {
                let (sound, length) = voice.clips[word as usize][tier];
                audio.play_at(sound, at, VOICE_LEVEL * VOICE_TIER_LEVEL[tier], 0.0);
                at += (length - VOICE_OVERLAP).max(0.05);
            }
            self.voice_free = at + VOICE_OVERLAP + VOICE_GAP;
        }
    }

    pub fn trigger_after(&mut self, frames: u32, effect: Effect, volume: f32, rate: f32) {
        if self.scheduled.len() < 16 {
            self.scheduled.push((frames, effect, volume, rate));
        }
    }

    pub fn trigger(&mut self, effect: Effect, volume: f32, rate: f32) {
        if self.pending.len() < 8 {
            self.pending.push((effect, volume, rate));
        }
    }

    fn load(audio: &mut Audio) -> Bank {
        let engines = vec![
            audio.load_wav(asset!("rally_engine_1000")),
            audio.load_wav(asset!("rally_engine_2000")),
            audio.load_wav(asset!("rally_engine_3000")),
            audio.load_wav(asset!("rally_engine_4500")),
            audio.load_wav(asset!("rally_engine_6000")),
            audio.load_wav(asset!("rally_engine_7500")),
        ];
        Bank {
            engines,
            overruns: vec![
                audio.load_wav(asset!("rally_overrun_2000")),
                audio.load_wav(asset!("rally_overrun_4500")),
                audio.load_wav(asset!("rally_overrun_7000")),
            ],
            surfaces: [
                (Surface::Gravel, audio.load_wav(asset!("rally_gravel"))),
                (Surface::Tarmac, audio.load_wav(asset!("rally_tarmac"))),
                (Surface::Sand, audio.load_wav(asset!("rally_sand"))),
                (Surface::Snow, audio.load_wav(asset!("rally_snow"))),
            ],
            skid_loose: audio.load_wav(asset!("rally_skid_loose")),
            skid_tarmac: audio.load_wav(asset!("rally_skid_tarmac")),
            wind: audio.load_wav(asset!("rally_wind")),
            rain: audio.load_wav(asset!("amb_rain")),
            jungle: audio.load_wav(asset!("temple_jungle")),
            birds: audio.load_wav(asset!("temple_birds")),
            stream: audio.load_wav(asset!("temple_stream")),
            thud: audio.load_wav(asset!("rally_thud")),
            pop: audio.load_wav(asset!("rally_pop")),
            call: audio.load_wav(asset!("rally_call")),
            splash: audio.load_wav(asset!("rally_splash")),
            storm: audio.load_wav(asset!("rally_storm")),
            gusts: audio.load_wav(asset!("rally_gusts")),
            country_birds: audio.load_wav(asset!("rally_birds")),
            night: audio.load_wav(asset!("rally_night")),
            crackle: audio.load_wav(asset!("rally_crackle")),
            thunder: audio.load_wav(asset!("rally_thunder")),
        }
    }

    pub fn update(&mut self, audio: &mut Audio, mix: &Mix) {
        if self.bank.is_none() {
            self.bank = Some(Self::load(audio));
        }
        if !audio.ready() {
            self.pending.clear();
            return;
        }
        let target = if self.mode == AudioMode::Silent {
            0.0
        } else {
            0.8
        };
        if (target - self.master).abs() > 0.001 {
            self.master = target;
            audio.set_master(target);
        }
        let bank = self.bank.as_ref().unwrap();
        let car = mix.listener;
        let effects = self.mode.effects();
        let car_loop =
            |audio: &mut Audio, channel: usize, sound: SoundId, volume: f32, rate: f32| {
                let volume = volume * car.gain * effects;
                audio.set_loop_panned(channel, sound, volume, rate * car.rate, car.pan);
            };
        let ambient =
            |audio: &mut Audio, channel: usize, sound: SoundId, volume: f32, rate: f32| {
                audio.set_loop(channel, sound, volume * effects, rate);
            };

        let rpm = mix.rpm.clamp(ENGINE_RPMS[0] * 0.8, ENGINE_RPMS[5] * 1.1);
        let upper = ENGINE_RPMS
            .iter()
            .position(|&r| r >= rpm)
            .unwrap_or(ENGINE_RPMS.len() - 1)
            .max(1);
        let lower = upper - 1;
        let blend = ((rpm - ENGINE_RPMS[lower]) / (ENGINE_RPMS[upper] - ENGINE_RPMS[lower]))
            .clamp(0.0, 1.0);
        let throttle = mix.throttle.max(0.0);
        let stab = ((throttle - self.last_throttle) / PUNCH_STAB).clamp(0.0, 1.0);
        self.punch = self.punch.max(stab) * PUNCH_DECAY;
        self.last_throttle = throttle;
        let load = (ENGINE_IDLE_LOAD + (1.0 - ENGINE_IDLE_LOAD) * throttle)
            * (1.0 + PUNCH_GAIN * self.punch);
        self.lope = (self.lope + LOPE_STEP).rem_euclid(std::f32::consts::TAU * 100.0);
        let high = ((rpm - 6000.0) / 1500.0).clamp(0.0, 1.0);
        let low = 1.0 - ((rpm - ENGINE_RPMS[0]) / 3000.0).clamp(0.0, 1.0);
        let depth = LOPE_DEPTH * (1.0 + 0.4 * high + 0.4 * low * throttle);
        let wobble = LOPE_RATES
            .iter()
            .zip(LOPE_WEIGHTS)
            .map(|(rate, weight)| (self.lope * rate).sin() * weight)
            .sum::<f32>();
        let (pitch, swell) = (1.0 + depth * wobble, 1.0 + depth * LOPE_SWELL * wobble);
        let swell = swell * (1.0 + BLIP_GAIN * mix.blip);
        let off = (1.0 - throttle * 3.0).clamp(0.0, 1.0)
            * ((rpm - OVERRUN_FROM) / 1000.0).clamp(0.0, 1.0)
            * (1.0 - mix.blip);
        let upper_overrun = OVERRUN_RPMS
            .iter()
            .position(|&r| r >= rpm)
            .unwrap_or(OVERRUN_RPMS.len() - 1)
            .max(1);
        let overrun_blend = ((rpm - OVERRUN_RPMS[upper_overrun - 1])
            / (OVERRUN_RPMS[upper_overrun] - OVERRUN_RPMS[upper_overrun - 1]))
            .clamp(0.0, 1.0);
        for (index, &sound) in bank.overruns.iter().enumerate() {
            let weight = if index + 1 == upper_overrun {
                1.0 - overrun_blend
            } else if index == upper_overrun {
                overrun_blend
            } else {
                0.0
            };
            let volume = weight * off * mix.engine_volume * OVERRUN_LEVEL * swell;
            car_loop(
                audio,
                OVERRUN_CHANNEL + index,
                sound,
                volume,
                rpm / OVERRUN_RPMS[index] * pitch,
            );
        }
        let swell = swell * (1.0 - OVERRUN_SHARE * off);
        for (index, &sound) in bank.engines.iter().enumerate() {
            let weight = if index == lower {
                1.0 - blend
            } else if index == upper {
                blend
            } else {
                0.0
            };
            let volume = weight * load * mix.engine_volume * ENGINE_LEVEL * swell;
            car_loop(
                audio,
                ENGINE_CHANNEL + index,
                sound,
                volume,
                rpm / ENGINE_RPMS[index] * pitch,
            );
        }

        let grounded = !mix.airborne;
        let road_surface = match mix.ground {
            Some(Ground::Road) => mix.surface,
            Some(_) => Some(if mix.surface == Some(Surface::Snow) {
                Surface::Snow
            } else {
                Surface::Gravel
            }),
            None => None,
        };
        let speed_level = (mix.speed / 28.0).clamp(0.0, 1.0);
        for (index, (surface, sound)) in bank.surfaces.iter().enumerate() {
            let active = grounded && road_surface == Some(*surface);
            let volume = if active { speed_level * 0.7 } else { 0.0 };
            car_loop(
                audio,
                SURFACE_CHANNEL + index,
                *sound,
                volume,
                0.8 + speed_level * 0.5,
            );
        }

        let slide = if grounded {
            ((mix.slide - 1.5) / 7.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let slide = if mix.handbrake && grounded && mix.speed > 3.0 {
            slide.max(0.6)
        } else {
            slide
        };
        let tarmac = mix.ground == Some(Ground::Road) && mix.surface == Some(Surface::Tarmac);
        car_loop(
            audio,
            SKID_LOOSE_CHANNEL,
            bank.skid_loose,
            if tarmac { 0.0 } else { slide * 0.6 },
            0.9 + speed_level * 0.3,
        );
        car_loop(
            audio,
            SKID_TARMAC_CHANNEL,
            bank.skid_tarmac,
            if tarmac { slide * 0.45 } else { 0.0 },
            0.95 + slide * 0.1,
        );
        car_loop(
            audio,
            WIND_CHANNEL,
            bank.wind,
            speed_level * speed_level * 0.5,
            0.8 + speed_level * 0.6,
        );
        let rain = if matches!(mix.weather, Some(Weather::Rain)) {
            mix.precipitation * (1.0 - mix.storm * 0.6) * RAIN_VOLUME
        } else {
            0.0
        };
        ambient(audio, RAIN_CHANNEL, bank.rain, rain, 1.0);
        let storm = if matches!(mix.weather, Some(Weather::Rain)) {
            mix.storm
        } else {
            0.0
        };
        ambient(audio, STORM_CHANNEL, bank.storm, storm * STORM_VOLUME, 1.0);
        ambient(
            audio,
            GUSTS_CHANNEL,
            bank.gusts,
            mix.gusts * GUSTS_VOLUME,
            0.9 + mix.gusts * 0.2,
        );
        ambient(
            audio,
            COUNTRY_BIRDS_CHANNEL,
            bank.country_birds,
            mix.country_birds * COUNTRY_BIRDS_VOLUME,
            1.0,
        );
        ambient(
            audio,
            NIGHT_CHANNEL,
            bank.night,
            mix.insects * NIGHT_VOLUME,
            1.0,
        );
        ambient(
            audio,
            JUNGLE_CHANNEL,
            bank.jungle,
            mix.jungle * JUNGLE_VOLUME,
            1.0,
        );
        ambient(
            audio,
            BIRDS_CHANNEL,
            bank.birds,
            mix.birds * BIRDS_VOLUME,
            1.0,
        );
        audio.set_loop_panned(
            STREAM_CHANNEL,
            bank.stream,
            mix.stream.0 * STREAM_VOLUME * effects,
            1.0,
            mix.stream.1,
        );
        audio.set_reverb(mix.reverb);
        let player = self.player.get_or_insert_with(|| Music::load(audio));
        let beats = self.beats.get_or_insert_with(|| Beats::load(audio));
        if self.mode.music() && mix.racing {
            let pace = ((mix.speed - BEATS_SPEED_FROM) / BEATS_SPEED_RANGE).clamp(0.0, 1.0);
            let night = 1.0 - daytime::phase(mix.clock).daylight;
            let cue = beats::Cue {
                intensity: pace * BEATS_SPEED_SHARE + mix.rhythm * (1.0 - BEATS_SPEED_SHARE),
                darkness: night.max(mix.precipitation * 0.7).max(mix.storm),
                softness: night.max(f32::from(u8::from(mix.weather == Some(Weather::Snow)))),
                fill: mix.fill,
                moving: mix.speed > BEATS_MOVING,
                countdown: mix.countdown,
                volume: BEATS_VOLUME,
            };
            beats.update(audio, &cue);
        } else if self.mode.music() {
            beats.reset();
            let cue = Cue {
                blend: player.score.blend(mix.biomes, mix.clock),
                rhythm: mix.rhythm,
                volume: MUSIC_VOLUME * (1.0 + MUSIC_SPEED_LIFT * mix.rhythm),
            };
            player.update(audio, &cue);
        } else {
            beats.reset();
        }

        for scheduled in &mut self.scheduled {
            scheduled.0 = scheduled.0.saturating_sub(1);
        }
        let due: Vec<(Effect, f32, f32)> = self
            .scheduled
            .iter()
            .filter(|scheduled| scheduled.0 == 0)
            .map(|&(_, effect, volume, rate)| (effect, volume, rate))
            .collect();
        self.scheduled.retain(|scheduled| scheduled.0 > 0);
        self.pending.extend(due);
        for (effect, volume, rate) in self.pending.drain(..) {
            if effects == 0.0 {
                continue;
            }
            let (volume, rate) = match effect {
                Effect::Call if !car.calls => continue,
                Effect::Call | Effect::Thunder => (volume, rate),
                _ => (volume * car.gain, rate * car.rate),
            };
            let sound = match effect {
                Effect::Thud => bank.thud,
                Effect::Pop => bank.pop,
                Effect::Crackle => bank.crackle,
                Effect::Thunder => bank.thunder,
                Effect::Call => bank.call,
                Effect::Splash => bank.splash,
            };
            audio.play(sound, volume, rate);
        }
        self.speak(audio, car.calls, effects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urgent_calls_are_louder_and_driven() {
        let loudness = |tier: usize| {
            let mut audio = Audio::offline(22050);
            let mut sound = SoundSystem::default();
            sound.say(vec![Word::Hairpin, Word::Left], tier);
            sound.speak(&mut audio, true, 1.0);
            let samples = audio.render(2.0);
            (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
        };
        let brisk = loudness(1);
        let urgent = loudness(2);
        assert!(urgent > brisk * 1.6, "{urgent} {brisk}");
    }

    #[test]
    fn priority_calls_wait_instead_of_dropping() {
        let mut audio = Audio::offline(22050);
        let mut sound = SoundSystem::default();
        sound.speak(&mut audio, true, 1.0);
        sound.voice_free = audio.now() + VOICE_LAG * 4.0;
        let busy = sound.voice_free;
        sound.say(vec![Word::Left], 0);
        sound.speak(&mut audio, true, 1.0);
        assert_eq!(sound.voice_free, busy);
        sound.say_always(vec![Word::Into, Word::Finish], 0);
        sound.speak(&mut audio, true, 1.0);
        assert!(sound.voice_free > busy);
    }

    #[test]
    fn audio_mode_cycles_through_all_four() {
        let mut mode = AudioMode::All;
        let mut seen = Vec::new();
        for _ in 0..4 {
            mode = mode.next();
            seen.push((mode.music(), mode.effects() > 0.0));
        }
        assert_eq!(
            seen,
            [(false, true), (true, false), (false, false), (true, true)]
        );
    }
}
