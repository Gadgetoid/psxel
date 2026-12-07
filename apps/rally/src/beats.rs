use psxel_engine::{audio::decode_wav, Audio, SoundId};

const SONG: &str = include_str!("../../../assets/sounds/music/rally_beats.txt");
const NOTES: &[u8] = include_bytes!("../../../assets/sounds/rally_beats_notes.wav");
const LOOKAHEAD: f64 = 0.35;
const START_DELAY: f64 = 0.1;
const SEND: f32 = 0.35;
const NOTE_SEND: f32 = 0.12;
const BAR: usize = 16;
const PHRASE: usize = 8;
const RISE: f32 = 5.0;
const FALL: f32 = 9.0;
const STOP_DELAY: f32 = 4.0;
const FADE_OUT: f32 = 2.5;
const FADE_IN: f32 = 0.8;
const SILENT: f32 = 0.01;
const LEVELS: [f32; 3] = [0.15, 0.35, 0.65];
const DARK_DUCK: f32 = 0.15;
const KICK_DUCK: f32 = 0.45;
const AFTER_KICK_DUCK: f32 = 0.8;
const DROP_BARS: usize = 4;
const FILL_COOLDOWN: usize = 16;
const FLAT_OUT_FILL: usize = 32;
const SET: usize = 32;
const PATTERN_BARS: usize = 2;
const ROLL_FROM: f32 = 0.3;
const ROLL_KICK: f32 = 0.4;
const TIERS: [&str; 3] = ["dark", "mid", "bright"];
const BASS_FILTERS: [&str; 8] = ["f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"];
const BASS_CENTRES: [f32; 3] = [2.0, 3.5, 4.8];
const DRIFT_DEPTH: f32 = 1.0;
const DEEP_DEPTH: f32 = 3.5;
const DEEP_FROM: f32 = 2.0;
const DEEP_BARS: f32 = 8.0;
const OPENING_BARS: f32 = 10.0;
const SOFT_GLIDE: f32 = 6.0;
const SOFT_BASS: f32 = 1.5;
const SOFT_SNARE: f32 = 0.5;
const SOFT_HATS: f32 = 0.35;
const SOFT_OPEN_HATS: f32 = 0.6;
const SOFT_RIM: f32 = 0.6;
const SOFT_LEAD_GAIN: f32 = 1.4;
const AUDIBLE: f32 = 0.02;
const SOFT_SWITCH: f32 = 0.5;
const SOFT_GROOVE_LEAD: f32 = 0.5;
const DEEP_VARIANTS: [[&str; 3]; 3] = [
    ["e0g0", "e0g1", "e0g2"],
    ["e1g0", "e1g1", "e1g2"],
    ["e2g0", "e2g1", "e2g2"],
];
const DEEP_GAIN: f32 = 1.0;
const ENVELOPE_BARS: f32 = 4.0;
const STACCATO_BARS: f32 = 6.0;
const WOBBLE_BARS: f32 = 2.0;
const WOBBLE_DEPTH: f32 = 1.3;
const SWELL_BARS: f32 = 8.0;
const SWELL_DEPTH: f32 = 0.7;
const SWEEP_DEPTH: f32 = 1.5;
const JITTER: f32 = 0.5;

macro_rules! drum {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../../../assets/sounds/drum_", $name, ".wav")).as_slice(),
        )
    };
}

const DRUMS: [(&str, &[u8]); 10] = [
    drum!("kick"),
    drum!("snare"),
    drum!("clap"),
    drum!("rim"),
    drum!("closed_hat"),
    drum!("open_hat"),
    drum!("ride"),
    drum!("crash"),
    drum!("tom_high"),
    drum!("tom_low"),
];

const DRUM_GAINS: [(&str, f32); 10] = [
    ("kick", 1.0),
    ("snare", 0.7),
    ("clap", 0.5),
    ("rim", 0.45),
    ("closed_hat", 0.26),
    ("open_hat", 0.24),
    ("ride", 0.25),
    ("crash", 0.32),
    ("tom_high", 0.55),
    ("tom_low", 0.6),
];
const BASS_GAIN: f32 = 1.15;
const HOLD_GAIN: f32 = 0.2;
const LEVEL_GAINS: [f32; 4] = [0.55, 0.75, 0.9, 1.0];
const LEVEL_HOLD: usize = 2;
const GAIN_GLIDE: f32 = 1.5;
const GO_INTENSITY: f32 = 0.5;
const LEAD_GAIN: f32 = 0.22;
const SQUELCH_GAIN: f32 = 0.8;
const SQUELCH_SEND: f32 = 0.35;
const CASCADE_FADE: f32 = 0.7;
const UNDER_GAIN: f32 = 0.7;
const FEATURE_GAIN: f32 = 0.45;

struct Clip {
    kind: String,
    tier: String,
    midi: u8,
    start: f64,
    seconds: f64,
}

#[derive(Default)]
pub struct Pattern {
    name: String,
    drums: Vec<(String, Vec<u8>)>,
    bass: Vec<(usize, u8)>,
    lead: Vec<(usize, u8)>,
}

impl Pattern {
    fn drum(&self, name: &str, step: usize) -> u8 {
        self.drums
            .iter()
            .find(|(drum, _)| drum == name)
            .and_then(|(_, row)| row.get(step).copied())
            .unwrap_or(0)
    }

    fn notes(row: &[(usize, u8)], step: usize) -> impl Iterator<Item = u8> + '_ {
        row.iter()
            .filter(move |(at, _)| *at == step)
            .map(|&(_, midi)| midi)
    }
}

struct Cascade {
    patterns: Vec<String>,
    bar: usize,
    transposes: Vec<i8>,
    end: Option<u8>,
}

struct Feature {
    pattern: String,
    bar: usize,
    bars: usize,
}

pub struct Song {
    step: f64,
    swing: f64,
    clips: Vec<Clip>,
    pub patterns: Vec<Pattern>,
    cascade: Option<Cascade>,
    feature: Option<Feature>,
    soft: Option<String>,
}

impl Song {
    pub fn parse(text: &str) -> Self {
        let mut song = Song {
            step: 60.0 / 136.0 / 4.0,
            swing: 0.0,
            clips: Vec::new(),
            patterns: Vec::new(),
            cascade: None,
            feature: None,
            soft: None,
        };
        let mut start = 0.0;
        for line in text.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            match fields.as_slice() {
                ["tempo", tempo] => song.step = 60.0 / tempo.parse::<f64>().unwrap_or(136.0) / 4.0,
                ["swing", swing] => song.swing = swing.parse().unwrap_or(0.0),
                ["note", kind, tier, midi, _, seconds] => {
                    let seconds = seconds.parse().unwrap_or(0.0);
                    song.clips.push(Clip {
                        kind: kind.to_string(),
                        tier: tier.to_string(),
                        midi: midi.parse().unwrap_or(0),
                        start,
                        seconds,
                    });
                    start += seconds;
                }
                ["cascade", name, bar, transposes @ ..] => {
                    song.cascade = Some(Cascade {
                        patterns: name.split(',').map(str::to_string).collect(),
                        bar: bar.parse().unwrap_or(0),
                        transposes: transposes
                            .iter()
                            .filter_map(|value| value.parse().ok())
                            .collect(),
                        end: None,
                    });
                }
                ["cascade_end", midi] => {
                    if let Some(cascade) = song.cascade.as_mut() {
                        cascade.end = midi.parse().ok();
                    }
                }
                ["soft", name] => song.soft = Some(name.to_string()),
                ["feature", name, bar, bars] => {
                    song.feature = Some(Feature {
                        pattern: name.to_string(),
                        bar: bar.parse().unwrap_or(0),
                        bars: bars.parse().unwrap_or(0),
                    });
                }
                ["pattern", name] => song.patterns.push(Pattern {
                    name: name.to_string(),
                    ..Pattern::default()
                }),
                ["drum", name, row] => {
                    if let Some(pattern) = song.patterns.last_mut() {
                        let levels = row
                            .bytes()
                            .map(|digit| digit.saturating_sub(b'0'))
                            .collect();
                        pattern.drums.push((name.to_string(), levels));
                    }
                }
                [kind @ ("bass" | "lead"), notes @ ..] => {
                    let Some(pattern) = song.patterns.last_mut() else {
                        continue;
                    };
                    let parsed = notes.iter().filter_map(|note| {
                        let (step, midi) = note.split_once(':')?;
                        Some((step.parse().ok()?, midi.parse().ok()?))
                    });
                    if *kind == "bass" {
                        pattern.bass.extend(parsed);
                    } else {
                        pattern.lead.extend(parsed);
                    }
                }
                _ => {}
            }
        }
        song
    }

    fn clip(&self, kind: &str, tier: &str, midi: u8) -> Option<usize> {
        self.clips
            .iter()
            .position(|clip| clip.kind == kind && clip.tier == tier && clip.midi == midi)
    }

    fn pattern(&self, name: &str) -> Option<&Pattern> {
        self.patterns.iter().find(|pattern| pattern.name == name)
    }
}

pub struct Cue {
    pub intensity: f32,
    pub darkness: f32,
    pub fill: bool,
    pub moving: bool,
    pub countdown: Option<f32>,
    pub softness: f32,
    pub volume: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Section {
    Groove,
    Accent,
    Fill,
    Cascade {
        pass: usize,
        half: usize,
        variant: usize,
    },
    Feature {
        half: usize,
    },
    Soft {
        half: usize,
    },
}

#[derive(Clone, Copy)]
struct Plan {
    level: usize,
    tier: usize,
    section: Section,
    crash: bool,
    flourish: bool,
}

pub struct Beats {
    song: Song,
    notes: Vec<SoundId>,
    drums: Vec<(&'static str, SoundId, f32)>,
    intensity: f32,
    fade: f32,
    still: f32,
    last_time: Option<f64>,
    next_time: Option<f64>,
    bar: usize,
    step: usize,
    plan: Option<Plan>,
    last_fill: usize,
    crash_next: bool,
    drop: usize,
    level: usize,
    changed: usize,
    gain: f32,
    go_bar: Option<usize>,
    synced: bool,
    soft: f32,
}

impl Beats {
    pub fn load(audio: &mut Audio) -> Self {
        let song = Song::parse(SONG);
        let sound = decode_wav(NOTES).expect("beats notes");
        let notes = song
            .clips
            .iter()
            .map(|clip| {
                let from = (clip.start * sound.rate as f64).round() as usize;
                let to = ((clip.start + clip.seconds) * sound.rate as f64).round() as usize;
                let samples = sound.samples
                    [from.min(sound.samples.len())..to.min(sound.samples.len())]
                    .to_vec();
                audio.load_samples(sound.rate, samples)
            })
            .collect();
        let drums = DRUMS
            .iter()
            .zip(DRUM_GAINS)
            .map(|(&(name, bytes), (_, gain))| (name, audio.load_wav(bytes), gain))
            .collect();
        Self {
            song,
            notes,
            drums,
            intensity: 0.0,
            fade: 1.0,
            still: 0.0,
            last_time: None,
            next_time: None,
            bar: 0,
            step: 0,
            plan: None,
            last_fill: 0,
            crash_next: false,
            drop: 0,
            level: 0,
            changed: 0,
            gain: LEVEL_GAINS[0],
            go_bar: None,
            synced: false,
            soft: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.next_time = None;
        self.last_time = None;
        self.intensity = 0.0;
        self.fade = 1.0;
        self.still = 0.0;
        self.bar = 0;
        self.step = 0;
        self.plan = None;
        self.crash_next = false;
        self.drop = 0;
        self.level = 0;
        self.changed = 0;
        self.gain = LEVEL_GAINS[0];
        self.go_bar = None;
        self.synced = false;
        self.soft = 0.0;
    }

    fn plan(&mut self, cue: &Cue) -> Plan {
        let intro = self.go_bar.map(|go| go.saturating_sub(self.bar));
        if intro == Some(0) {
            self.go_bar = None;
            self.intensity = self.intensity.max(GO_INTENSITY);
        }
        let intensity = (self.intensity - cue.darkness * DARK_DUCK).max(0.0);
        let target = LEVELS
            .iter()
            .filter(|&&threshold| intensity >= threshold)
            .count();
        if target != self.level && self.bar >= self.changed + LEVEL_HOLD {
            self.level = if target > self.level {
                self.level + 1
            } else {
                self.level - 1
            };
            self.changed = self.bar;
        }
        if self.drop > 0 {
            self.drop -= 1;
            if self.level < 2 {
                self.level = 2;
                self.changed = self.bar;
            }
        }
        let level = match intro {
            Some(bars) if bars > 1 => 0,
            Some(1) => 1,
            _ => self.level,
        };
        let tier: usize = match level {
            0 | 1 => 0,
            _ => 2,
        };
        let tier = if cue.darkness > 0.5 {
            tier.saturating_sub(1)
        } else {
            tier
        };
        let in_phrase = self.bar % PHRASE;
        let wanted = cue.fill || (level == 3 && self.bar % FLAT_OUT_FILL == FLAT_OUT_FILL - 1);
        let fill_due = intro == Some(1)
            || (wanted && level >= 1 && self.bar >= self.last_fill + FILL_COOLDOWN);
        let in_set = self.bar % SET;
        let cascade = self.song.cascade.as_ref().and_then(|cascade| {
            in_set
                .checked_sub(cascade.bar)
                .filter(|&bar| level >= 2 && bar < cascade.transposes.len() * PATTERN_BARS)
        });
        let feature = self.song.feature.as_ref().and_then(|feature| {
            in_set
                .checked_sub(feature.bar)
                .filter(|&bar| level >= 1 && bar < feature.bars)
        });
        let section = if fill_due {
            Section::Fill
        } else if let Some(bar) = cascade {
            Section::Cascade {
                pass: bar / PATTERN_BARS,
                half: bar % PATTERN_BARS,
                variant: self.bar / SET,
            }
        } else if let Some(bar) = feature {
            Section::Feature {
                half: bar % PATTERN_BARS,
            }
        } else if self.soft > SOFT_SWITCH && level >= 1 && self.song.soft.is_some() {
            Section::Soft {
                half: self.bar % PATTERN_BARS,
            }
        } else if self.bar % 4 == 3 && level >= 1 {
            Section::Accent
        } else {
            Section::Groove
        };
        if section == Section::Fill {
            self.last_fill = self.bar;
            self.drop = DROP_BARS;
        }
        let crash = std::mem::take(&mut self.crash_next)
            || (level >= 2 && in_phrase == 0)
            || (level == 3 && in_phrase == 4);
        let passes = self
            .song
            .cascade
            .as_ref()
            .map_or(0, |cascade| cascade.transposes.len());
        self.crash_next = match section {
            Section::Fill => true,
            Section::Cascade { pass, half, .. } => pass + 1 == passes && half + 1 == PATTERN_BARS,
            _ => false,
        };
        Plan {
            level,
            tier,
            section,
            crash,
            flourish: level >= 1 && in_phrase == 5 && cascade.is_none() && feature.is_none(),
        }
    }

    fn drum(&self, audio: &mut Audio, name: &str, time: f64, level: u8, volume: f32) {
        let Some(&(_, sound, gain)) = self.drums.iter().find(|(drum, _, _)| *drum == name) else {
            return;
        };
        let velocity = match level {
            0 => return,
            1 => 0.4,
            2 => 0.8,
            _ => 1.0,
        };
        audio.play_at(sound, time, volume * gain * velocity, SEND);
    }

    fn note(&self, audio: &mut Audio, kind: &str, tier: &str, midi: u8, time: f64, volume: f32) {
        if let Some(clip) = self.song.clip(kind, tier, midi) {
            let send = if kind == "squelch" {
                SQUELCH_SEND
            } else {
                NOTE_SEND
            };
            audio.play_at(self.notes[clip], time, volume, send);
        }
    }

    fn bass_filter(&self, plan: Plan, step: usize) -> usize {
        let position = (self.bar * BAR + step) as f32 / BAR as f32;
        let phase = |bars: f32| (position / bars * std::f32::consts::TAU).sin();
        let sweep = match plan.section {
            Section::Accent | Section::Fill => SWEEP_DEPTH * step as f32 / (BAR - 1) as f32,
            _ => 0.0,
        };
        let mut hash = (self.bar * BAR + step) as u32;
        hash ^= hash >> 16;
        hash = hash.wrapping_mul(0x045d_9f3b);
        hash ^= hash >> 16;
        let jitter = ((hash & 0xff) as f32 / 255.0 - 0.5) * 2.0 * JITTER;
        let in_set = position % SET as f32;
        let deep = if (self.bar / SET).is_multiple_of(2) {
            let progress = (in_set - DEEP_FROM) / DEEP_BARS;
            if (0.0..1.0).contains(&progress) {
                -DEEP_DEPTH * (1.0 - (progress * std::f32::consts::TAU).cos()) / 2.0
            } else {
                0.0
            }
        } else {
            -DEEP_DEPTH * (1.0 - in_set / OPENING_BARS).max(0.0)
        };
        let filter = BASS_CENTRES[plan.tier] - SOFT_BASS * self.soft
            + phase(WOBBLE_BARS) * WOBBLE_DEPTH
            + phase(SWELL_BARS) * SWELL_DEPTH
            + phase(SET as f32) * DRIFT_DEPTH
            + deep
            + sweep
            + jitter;
        filter.round().clamp(0.0, (BASS_FILTERS.len() - 1) as f32) as usize
    }

    fn deep_variant(&self, step: usize) -> &'static str {
        let position = (self.bar * BAR + step) as f32 / BAR as f32;
        let wave = |bars: f32| (position / bars * std::f32::consts::TAU).sin() + 1.0;
        let envelope = wave(ENVELOPE_BARS).round() as usize;
        let gate = wave(STACCATO_BARS).round() as usize;
        DEEP_VARIANTS[envelope.min(2)][gate.min(2)]
    }

    fn play_step(&self, audio: &mut Audio, plan: Plan, step: usize, time: f64, volume: f32) {
        let (Some(groove), Some(roll)) = (self.song.pattern("A"), self.song.pattern("B")) else {
            return;
        };
        let cascade = match plan.section {
            Section::Cascade { variant, .. } => self.song.cascade.as_ref().and_then(|cascade| {
                let name = cascade
                    .patterns
                    .get(variant % cascade.patterns.len().max(1))?;
                Some((self.song.pattern(name)?, cascade))
            }),
            _ => None,
        };
        let feature = self
            .song
            .feature
            .as_ref()
            .and_then(|feature| self.song.pattern(&feature.pattern));
        let (pattern, at) = match (plan.section, cascade, feature) {
            (Section::Accent, _, _) => (groove, step + BAR),
            (Section::Fill, _, _) => (roll, step + BAR),
            (Section::Cascade { half, .. }, Some((pattern, _)), _) => (pattern, step + half * BAR),
            (Section::Feature { half }, _, Some(pattern)) => (pattern, step + half * BAR),
            (Section::Soft { half }, _, _) => match self
                .song
                .soft
                .as_deref()
                .and_then(|name| self.song.pattern(name))
            {
                Some(pattern) => (pattern, step + half * BAR),
                None => (groove, step),
            },
            _ => (groove, step),
        };
        let beat = step.is_multiple_of(4);
        let roll = match plan.section {
            Section::Fill => ROLL_FROM + (1.0 - ROLL_FROM) * step as f32 / (BAR - 1) as f32,
            _ => 1.0,
        };
        if plan.crash && step == 0 {
            self.drum(audio, "crash", time, 3, volume);
        }
        let kick = match plan.level {
            0 => u8::from(step.is_multiple_of(8)) * 2,
            _ => pattern.drum("kick", at),
        };
        let roll_kick = if roll < 1.0 { ROLL_KICK } else { 1.0 };
        self.drum(audio, "kick", time, kick, volume * roll * roll_kick);
        let after_kick = step > 0 && pattern.drum("kick", at - 1) > 0;
        let duck = if kick > 0 {
            KICK_DUCK
        } else if after_kick {
            AFTER_KICK_DUCK
        } else {
            1.0
        };
        let soft = self.soft;
        let hats = volume * (1.0 - SOFT_HATS * soft);
        match plan.level {
            0 => self.drum(audio, "closed_hat", time, u8::from(beat), hats),
            1 => self.drum(
                audio,
                "closed_hat",
                time,
                pattern.drum("closed_hat", at).min(2) * u8::from(step.is_multiple_of(2)),
                hats,
            ),
            _ => {
                self.drum(
                    audio,
                    "closed_hat",
                    time,
                    pattern.drum("closed_hat", at),
                    hats,
                );
                self.drum(
                    audio,
                    "open_hat",
                    time,
                    pattern.drum("open_hat", at),
                    volume * (1.0 - SOFT_OPEN_HATS * soft),
                );
            }
        }
        if plan.level >= 2 || plan.section == Section::Fill {
            self.drum(
                audio,
                "snare",
                time,
                pattern.drum("snare", at),
                volume * roll * (1.0 - SOFT_SNARE * soft),
            );
        }
        if plan.level >= 2 {
            let clap = pattern.drum("clap", at);
            self.drum(audio, "clap", time, clap, volume * (1.0 - soft));
            self.drum(audio, "rim", time, clap, volume * SOFT_RIM * soft);
        }
        if plan.flourish {
            self.drum(audio, "rim", time, groove.drum("rim", step), volume);
        }
        if plan.level == 0 {
            if beat {
                for midi in Pattern::notes(&pattern.bass, at) {
                    self.note(audio, "hold", TIERS[0], midi, time, volume * HOLD_GAIN);
                }
            }
            return;
        }
        let eighths = plan.level == 1 && !step.is_multiple_of(2);
        let filter = BASS_FILTERS[self.bass_filter(plan, step)];
        let deep = self.deep_variant(step);
        for midi in Pattern::notes(&pattern.bass, at).filter(|_| !eighths) {
            let gain = volume * BASS_GAIN * duck;
            if 1.0 - soft > AUDIBLE {
                self.note(audio, "bass", filter, midi, time, gain * (1.0 - soft));
            }
            if soft > AUDIBLE {
                self.note(audio, "deep", deep, midi, time, gain * soft * DEEP_GAIN);
            }
        }
        if let (Section::Cascade { pass, half, .. }, Some((_, cascade))) = (plan.section, cascade) {
            let passes = cascade.transposes.len();
            let transpose = cascade.transposes.get(pass).copied().unwrap_or(0);
            let length = (passes * PATTERN_BARS * BAR) as f32;
            let progress = ((pass * PATTERN_BARS + half) * BAR + step) as f32 / length;
            let gain = volume * SQUELCH_GAIN * duck * (1.0 - CASCADE_FADE * progress);
            let last_step = pattern.lead.iter().map(|&(step, _)| step).max();
            let ending = pass + 1 == passes && Some(at) == last_step;
            let top = Pattern::notes(&pattern.lead, at).max();
            match (ending, cascade.end) {
                (true, Some(end)) => self.note(audio, "squelch", "end", end, time, gain),
                _ => {
                    for midi in Pattern::notes(&pattern.lead, at) {
                        let under = if Some(midi) == top { 1.0 } else { UNDER_GAIN };
                        let midi = midi.saturating_add_signed(transpose);
                        let tier = pass.to_string();
                        self.note(audio, "squelch", &tier, midi, time, gain * under);
                    }
                }
            }
        } else if let Section::Soft { .. } = plan.section {
            for midi in Pattern::notes(&pattern.lead, at) {
                self.note(
                    audio,
                    "soft",
                    "lead",
                    midi,
                    time,
                    volume * SOFT_GROOVE_LEAD * duck,
                );
            }
        } else if plan.level >= 2 || matches!(plan.section, Section::Feature { .. }) {
            let gain = match plan.section {
                Section::Feature { .. } => FEATURE_GAIN,
                _ => LEAD_GAIN,
            };
            let gain = volume * gain * duck;
            for midi in Pattern::notes(&pattern.lead, at) {
                if 1.0 - soft > AUDIBLE {
                    self.note(
                        audio,
                        "lead",
                        TIERS[plan.tier],
                        midi,
                        time,
                        gain * (1.0 - soft),
                    );
                }
                if soft > AUDIBLE {
                    self.note(
                        audio,
                        "soft",
                        "lead",
                        midi,
                        time,
                        gain * soft * SOFT_LEAD_GAIN,
                    );
                }
            }
        }
    }

    pub fn update(&mut self, audio: &mut Audio, cue: &Cue) {
        let now = audio.now();
        let elapsed = self.last_time.map_or(0.0, |last| (now - last).max(0.0)) as f32;
        self.last_time = Some(now);
        let target = cue.intensity.clamp(0.0, 1.0);
        let rate = if target > self.intensity { RISE } else { FALL };
        self.intensity += (target - self.intensity) * (elapsed / rate).min(1.0);
        self.still = if cue.moving {
            0.0
        } else {
            self.still + elapsed
        };
        let fade_target = if self.still > STOP_DELAY { 0.0 } else { 1.0 };
        let fade_rate = if fade_target > self.fade {
            FADE_IN
        } else {
            FADE_OUT
        };
        self.fade += (fade_target - self.fade) * (elapsed / fade_rate).min(1.0);
        self.soft += (cue.softness.clamp(0.0, 1.0) - self.soft) * (elapsed / SOFT_GLIDE).min(1.0);
        let tier_cap = (self.fade * TIERS.len() as f32) as usize;
        if let (Some(to_go), false) = (cue.countdown, self.synced) {
            self.synced = true;
            let go = now + to_go as f64;
            let steps = ((go - now - START_DELAY) / self.song.step).floor().max(0.0) as usize;
            let go_bar = SET;
            self.bar = go_bar - steps.div_ceil(BAR);
            self.step = (BAR - steps % BAR) % BAR;
            self.go_bar = Some(go_bar);
            self.plan = None;
            self.next_time = Some(go - steps as f64 * self.song.step);
        }
        let mut time = match self.next_time {
            Some(time) if time > now => time,
            _ => now + START_DELAY,
        };
        while time < now + LOOKAHEAD {
            if self.step == 0 || self.plan.is_none() {
                self.plan = Some(self.plan(cue));
            }
            let mut plan = self.plan.expect("plan");
            plan.tier = plan.tier.min(tier_cap);
            let swing = if self.step % 2 == 1 {
                self.song.swing * self.song.step
            } else {
                0.0
            };
            let glide = (self.song.step as f32 / GAIN_GLIDE).min(1.0);
            self.gain += (LEVEL_GAINS[plan.level] - self.gain) * glide;
            let volume = cue.volume * self.gain * self.fade;
            if self.fade > SILENT {
                self.play_step(audio, plan, self.step, time + swing, volume);
            }
            time += self.song.step;
            self.step += 1;
            if self.step == BAR {
                self.step = 0;
                self.bar += 1;
            }
        }
        self.next_time = Some(time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_parses_and_covers_every_note() {
        let song = Song::parse(SONG);
        let groove = song.pattern("A").expect("groove");
        let roll = song.pattern("B").expect("roll");
        assert!(groove.drum("kick", 0) > 0);
        assert!(roll.drum("kick", 20) > 0);
        let sound = decode_wav(NOTES).expect("notes");
        let total: f64 = song.clips.iter().map(|clip| clip.seconds).sum();
        assert!((total - sound.samples.len() as f64 / sound.rate as f64).abs() < 0.01);
        for pattern in &song.patterns {
            let cascading = song
                .cascade
                .as_ref()
                .is_some_and(|cascade| cascade.patterns.contains(&pattern.name));
            for variant in DEEP_VARIANTS.iter().flatten() {
                for &(_, midi) in &pattern.bass {
                    assert!(
                        song.clip("deep", variant, midi).is_some(),
                        "deep {variant} {midi}"
                    );
                }
            }
            for filter in BASS_FILTERS {
                for &(_, midi) in &pattern.bass {
                    assert!(
                        song.clip("bass", filter, midi).is_some(),
                        "bass {filter} {midi}"
                    );
                }
            }
            let soft_groove = song.soft.as_ref() == Some(&pattern.name);
            for &(_, midi) in pattern.lead.iter().filter(|_| !cascading) {
                assert!(
                    song.clip("soft", "lead", midi).is_some(),
                    "soft lead {midi}"
                );
            }
            for tier in TIERS {
                for &(_, midi) in pattern.lead.iter().filter(|_| !cascading && !soft_groove) {
                    assert!(
                        song.clip("lead", tier, midi).is_some(),
                        "lead {tier} {midi}"
                    );
                }
            }
            if let Some(cascade) = &song.cascade {
                if cascade.patterns.contains(&pattern.name) {
                    for (pass, &transpose) in cascade.transposes.iter().enumerate() {
                        for &(_, midi) in &pattern.lead {
                            let midi = midi.saturating_add_signed(transpose);
                            assert!(
                                song.clip("squelch", &pass.to_string(), midi).is_some(),
                                "squelch {pass} {midi}"
                            );
                        }
                    }
                }
            }
            for &(step, midi) in &pattern.bass {
                if step % 4 == 0 {
                    assert!(song.clip("hold", "dark", midi).is_some(), "hold {midi}");
                }
            }
        }
    }

    fn render(intensity: f32, fill: bool, seconds: f64) -> Vec<f32> {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = intensity;
        let cue = Cue {
            intensity,
            darkness: 0.0,
            fill,
            moving: true,
            countdown: None,
            softness: 0.0,
            volume: 0.7,
        };
        let mut output = Vec::new();
        let frame = 1.0 / 60.0;
        for _ in 0..(seconds / frame) as usize {
            beats.update(&mut audio, &cue);
            output.extend(audio.render(frame));
        }
        output
    }

    #[test]
    fn mellow_is_quieter_than_flat_out() {
        let energy =
            |samples: &[f32]| samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        let mellow = render(0.0, false, 8.0);
        let flat_out = render(1.0, false, 8.0);
        let peak = flat_out.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(energy(&mellow) > 0.0);
        assert!(energy(&flat_out) > 2.0 * energy(&mellow));
        assert!(peak < 1.0, "{peak}");
    }

    #[test]
    fn fills_wait_for_cooldown() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = 0.6;
        let cue = Cue {
            intensity: 0.6,
            darkness: 0.0,
            fill: true,
            moving: true,
            countdown: None,
            softness: 0.0,
            volume: 0.7,
        };
        let mut sections = Vec::new();
        for bar in 0..3 * FILL_COOLDOWN {
            beats.bar = bar + FILL_COOLDOWN;
            sections.push(beats.plan(&cue));
        }
        let fills: Vec<usize> = sections
            .iter()
            .enumerate()
            .filter(|(_, plan)| plan.section == Section::Fill)
            .map(|(bar, _)| bar)
            .collect();
        assert_eq!(fills, vec![0, FILL_COOLDOWN, 2 * FILL_COOLDOWN]);
        assert!(sections[1].crash);
    }

    #[test]
    fn fills_land_on_a_drop() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = 0.2;
        let mut cue = Cue {
            intensity: 0.2,
            darkness: 0.0,
            fill: true,
            moving: true,
            countdown: None,
            softness: 0.0,
            volume: 0.7,
        };
        beats.bar = FILL_COOLDOWN;
        assert_eq!(beats.plan(&cue).section, Section::Fill);
        cue.fill = false;
        let levels: Vec<usize> = (1..=DROP_BARS + 1)
            .map(|offset| {
                beats.bar = FILL_COOLDOWN + offset;
                beats.plan(&cue).level
            })
            .collect();
        assert_eq!(levels, vec![2, 2, 2, 2, 1]);
    }

    #[test]
    fn set_pieces_land_on_their_bars() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = 0.6;
        let cue = Cue {
            intensity: 0.6,
            darkness: 0.0,
            fill: false,
            moving: true,
            countdown: None,
            softness: 0.0,
            volume: 0.7,
        };
        let sections: Vec<Section> = (0..SET)
            .map(|bar| {
                beats.bar = SET + bar;
                beats.plan(&cue).section
            })
            .collect();
        let cascade = beats.song.cascade.as_ref().expect("cascade");
        let feature = beats.song.feature.as_ref().expect("feature");
        let end = cascade.end.expect("cascade end");
        assert!(beats.song.clip("squelch", "end", end).is_some());
        assert_eq!(sections[cascade.bar - 1], Section::Accent);
        for pass in 0..cascade.transposes.len() {
            for half in 0..PATTERN_BARS {
                let bar = cascade.bar + pass * PATTERN_BARS + half;
                let variant = 1;
                assert_eq!(
                    sections[bar],
                    Section::Cascade {
                        pass,
                        half,
                        variant
                    }
                );
            }
        }
        for bar in 0..feature.bars {
            assert_eq!(
                sections[feature.bar + bar],
                Section::Feature {
                    half: bar % PATTERN_BARS
                }
            );
        }
        assert_eq!(sections[SET - 1], Section::Accent);
    }

    #[test]
    fn stopping_fades_out_and_darkens() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = 0.8;
        beats.level = 3;
        beats.gain = LEVEL_GAINS[3];
        let mut cue = Cue {
            intensity: 0.8,
            darkness: 0.0,
            fill: false,
            moving: false,
            countdown: None,
            softness: 0.0,
            volume: 0.7,
        };
        let energy =
            |samples: &[f32]| samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        let second = |beats: &mut Beats, audio: &mut Audio, cue: &Cue| {
            let mut output = Vec::new();
            for _ in 0..60 {
                beats.update(audio, cue);
                output.extend(audio.render(1.0 / 60.0));
            }
            energy(&output)
        };
        let start = second(&mut beats, &mut audio, &cue);
        for _ in 0..(STOP_DELAY as usize + 1) {
            second(&mut beats, &mut audio, &cue);
        }
        let fading = second(&mut beats, &mut audio, &cue);
        assert!(fading < start * 0.5, "{fading} {start}");
        for _ in 0..8 {
            second(&mut beats, &mut audio, &cue);
        }
        assert!(second(&mut beats, &mut audio, &cue) < start * 0.01);
        assert_eq!((beats.fade * TIERS.len() as f32) as usize, 0);
        cue.moving = true;
        second(&mut beats, &mut audio, &cue);
        second(&mut beats, &mut audio, &cue);
        assert!(beats.fade > 0.9);
    }

    #[test]
    fn countdown_drops_on_go() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        let mut cue = Cue {
            intensity: 0.0,
            darkness: 0.0,
            fill: false,
            moving: false,
            countdown: Some(3.0),
            softness: 0.0,
            volume: 0.7,
        };
        beats.update(&mut audio, &cue);
        let remaining = ((SET - beats.bar) * BAR - beats.step) as f64;
        let go = beats.next_time.expect("scheduled") + remaining * beats.song.step;
        assert!((go - 3.0).abs() < 1e-6, "{go}");
        cue.countdown = None;
        let mut plans: Vec<(usize, Plan)> = Vec::new();
        while beats.bar <= SET {
            beats.update(&mut audio, &cue);
            audio.render(1.0 / 60.0);
            if let Some(plan) = beats.plan {
                if beats.step > 0 && plans.last().is_none_or(|(bar, _)| *bar != beats.bar) {
                    plans.push((beats.bar, plan));
                }
            }
        }
        let plan_at = |bar: usize| plans.iter().find(|(at, _)| *at == bar).expect("bar").1;
        assert_eq!(plan_at(SET - 1).section, Section::Fill);
        assert!(plan_at(SET).level >= 2);
        assert!(plan_at(SET).crash);
    }

    #[test]
    fn driving_bass_filter_moves() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        let plan = Plan {
            level: 2,
            tier: 2,
            section: Section::Groove,
            crash: false,
            flourish: false,
        };
        let mut used = [0usize; BASS_FILTERS.len()];
        for bar in 0..8 {
            beats.bar = bar;
            for step in 0..BAR {
                used[beats.bass_filter(plan, step)] += 1;
            }
        }
        assert!(
            used.iter().filter(|&&count| count > 0).count() >= 4,
            "{used:?}"
        );
        let dark = Plan { tier: 0, ..plan };
        let mean = |plan: Plan, beats: &mut Beats| {
            let mut total = 0;
            for bar in 0..8 {
                beats.bar = bar;
                total += (0..BAR)
                    .map(|step| beats.bass_filter(plan, step))
                    .sum::<usize>();
            }
            total as f32 / (8 * BAR) as f32
        };
        assert!(mean(dark, &mut beats) + 1.5 < mean(plan, &mut beats));
    }

    #[test]
    fn deep_sweeps_close_the_bass_filter() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        let plan = Plan {
            level: 2,
            tier: 2,
            section: Section::Groove,
            crash: false,
            flourish: false,
        };
        let mut mean = |bar: usize| {
            beats.bar = bar;
            (0..BAR)
                .map(|step| beats.bass_filter(plan, step))
                .sum::<usize>() as f32
                / BAR as f32
        };
        let middle = (DEEP_FROM + DEEP_BARS / 2.0) as usize;
        assert!(
            mean(middle) + 1.5 < mean(20),
            "{} {}",
            mean(middle),
            mean(20)
        );
        assert!(mean(SET) + 1.5 < mean(SET + 20));
    }

    #[test]
    fn snow_and_night_soften_the_mix() {
        let render = |softness: f32| {
            let mut audio = Audio::offline(22050);
            let mut beats = Beats::load(&mut audio);
            beats.intensity = 0.6;
            beats.level = 2;
            beats.gain = LEVEL_GAINS[2];
            beats.soft = softness;
            let cue = Cue {
                intensity: 0.6,
                darkness: 0.0,
                fill: false,
                moving: true,
                countdown: None,
                softness,
                volume: 0.7,
            };
            let mut output = Vec::new();
            for _ in 0..(8.0 * 60.0) as usize {
                beats.update(&mut audio, &cue);
                output.extend(audio.render(1.0 / 60.0));
            }
            let mut previous = 0.0;
            output
                .iter()
                .map(|&sample| {
                    let edge = sample - previous;
                    previous = sample;
                    edge * edge
                })
                .sum::<f32>()
                / output.len() as f32
        };
        let harsh = render(0.0);
        let soft = render(1.0);
        assert!(soft < harsh * 0.7, "{soft} {harsh}");
    }

    #[test]
    fn soft_groove_replaces_the_main_groove() {
        let mut audio = Audio::offline(22050);
        let mut beats = Beats::load(&mut audio);
        beats.intensity = 0.6;
        beats.level = 2;
        let cue = Cue {
            intensity: 0.6,
            darkness: 0.0,
            fill: false,
            moving: true,
            countdown: None,
            softness: 1.0,
            volume: 0.7,
        };
        beats.soft = 1.0;
        beats.bar = 2;
        assert_eq!(beats.plan(&cue).section, Section::Soft { half: 0 });
        beats.soft = 0.0;
        beats.bar = 4;
        assert_eq!(beats.plan(&cue).section, Section::Groove);
    }
}
