mod art;
mod beats;
mod biome;
mod blend;
mod car;
mod codriver;
mod daytime;
mod dial;
mod font;
mod hud;
mod landscape;
mod livery;
mod marks;
mod music;
mod render;
mod rng;
mod signs;
mod sound;
mod sprites;
mod storage;
mod structure;
mod textures;
mod track;
mod water;
mod weather;
mod world;

use psxel_engine::{Display, Framebuffer, Game, Input, Key};
use psxel_soft::{draw_all, fill_rect, DrawEnv};
use psxel_vram::Vram;

use biome::{scale_rgb, Weather, BIOMES};
use car::{Car, CarMesh, Controls, Ground, DT};
use hud::{Hud, Size, CYAN, GREEN, RED, WHITE, YELLOW};
use render::{Camera, Renderer, SCREEN_HEIGHT, SCREEN_WIDTH};
use rng::Rng;
use textures::Atlas;
use track::{PaceNote, Track, CHECKPOINT_SPACING};
use world::{Lighting, World};

const START_TIME: f32 = 75.0;
const CHECKPOINT_BONUS: f32 = 32.0;
const CALL_AHEAD: f32 = 70.0;
const CALL_SECONDS: f32 = 2.6;
const BLEND_HOLD: f32 = 300.0;
const STREAM_REACH: f32 = 60.0;
const THUNDER_INTERVAL: f32 = 8.0;
const THUNDER_SPREAD: f32 = 14.0;
const THUNDER_DELAY: f32 = 2.4;
const FLASH_DECAY: f32 = 2.5;
const CANYON_FALL: f32 = 4.0;
const RATTLE_SHAKE: f32 = 0.05;
const FLASH_COLOR: [u8; 3] = [225, 230, 255];
const SUSTAIN_SPEED: f32 = 26.0;
const FILL_LEAD: f32 = 3.5;
const SUSTAIN_RISE: f32 = 4.0;
const SUSTAIN_FALL: f32 = 2.0;
const REVERB: f32 = 0.75;
const CANYON_REVERB: f32 = 1.0;
const TUNNEL_REVERB: f32 = 2.5;
const STORM_DIMMING: f32 = 0.55;
const STORM_FOG: f32 = 0.5;
const RAIN_FOG: f32 = 0.15;
const DUST_FOG: f32 = 0.45;
const DUST_HAZE: f32 = 0.72;
const AUTOPILOT_PACE: f32 = 0.9;
const LINE_EASE: f32 = 0.75;
const LINE_NARROW: usize = 3;
const LINE_WIDE: usize = 12;
const LINE_GAIN: f32 = 180.0;
const LINE_MARGIN: f32 = 1.6;
const FLICK_SAMPLES: usize = 4;
const FLICK_TURN: f32 = 1.4;
const FLICK_SPEED: f32 = 12.0;
const CANOPY_AHEAD: usize = 8;
const CANOPY_SUN: f32 = 0.6;
const CANOPY_AMBIENT: f32 = 0.35;
const CANOPY_FOG: f32 = 0.55;
const LOOK_DEAD_ZONE: f32 = 0.18;
const LOOK_SPEED: f32 = 3.0;
const LOOK_RETURN: f32 = 2.5;
const LOOK_LIFT: f32 = 3.0;
const CAMERA_TREELINE: f32 = 1.5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    RaceTheClock,
    Sprint,
    EnjoyTheScenery,
}

const MODES: [(Mode, &str); 3] = [
    (Mode::RaceTheClock, "RACE THE CLOCK"),
    (Mode::Sprint, "SPRINT"),
    (Mode::EnjoyTheScenery, "ENJOY THE SCENERY"),
];
const MENU_ROWS: usize = MODES.len() + 2;
const HELP_LINES: [&str; 6] = [
    "DRAG UP: GAS   DRAG DOWN: BRAKE",
    "DRAG SIDEWAYS: STEER",
    "2ND FINGER / SPACE: HANDBRAKE   R: RESET",
    "PAD: RT GAS  LT BRAKE  B HANDBRAKE  Y RESET",
    "UP / DOWN: CHOOSE   LEFT / RIGHT: ADJUST",
    "M: AUDIO   V: CRT   L: LIGHTS   T: TIME",
];
const SPRINT_LENGTHS: [f32; 3] = [5000.0, 10000.0, 20000.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuRow {
    Mode(usize),
    Car,
    Help,
}

fn menu_row(index: usize) -> MenuRow {
    match index {
        index if index < MODES.len() => MenuRow::Mode(index),
        index if index == MODES.len() => MenuRow::Car,
        _ => MenuRow::Help,
    }
}

fn requested_mode() -> Option<Mode> {
    match url_parameter("mode")?.as_str() {
        "clock" | "race" => Some(Mode::RaceTheClock),
        "sprint" => Some(Mode::Sprint),
        "scenery" | "drive" => Some(Mode::EnjoyTheScenery),
        _ => None,
    }
}
const SPLITS: usize = 4;
const FINISH_HOLD: f32 = 1.0;
const FINISH_THROTTLE: f32 = 0.7;
const TUNNEL_CAMERA_MARGIN: f32 = 0.8;
const TUNNEL_CAMERA_CEILING: f32 = 1.0;
const TUNNEL_CAMERA_EXIT: usize = 2;
const TUNNEL_CAMERA_BLEND: f32 = 3.0;
const TUNNEL_CAMERA_DROP: f32 = 2.0;
const STRANDED_SPEED: f32 = 1.0;
const STRANDED_DISTANCE: f32 = 15.0;
const STRANDED_TIME: f32 = 3.0;
const SPRINT_CLOCK_SALT: u64 = 0x5917;
const MENU_Y: i16 = 104;
const MENU_SPACING: i16 = 22;
const NOTICE: f32 = 1.5;
const COUNTDOWN_TIER: usize = 1;
const SPRAY_COLOR: [u8; 3] = [205, 220, 230];
const MIST_CAP: f32 = 1.2;
const MIST_DEPTH: f32 = 0.05;
const SPRAY_BURST: f32 = 1.2;
const SPRAY_TRAIL: f32 = 0.12;
const SPRAY_CARRY: f32 = 0.6;
const SPRAY_WIDE: f32 = 0.22;
const SPRAY_RISE: f32 = 2.5;
const SPRAY_LIFT: f32 = 0.12;
const PUDDLE_SPLASH: f32 = 0.4;
const GEAR_TOP: f32 = 7.5 / 57.0;
const GEAR_STEP: f32 = 0.75;
const SHIFT_UP: f32 = 7.2;
const SHIFT_DOWN: f32 = 3.8;
const SHIFT_DOWN_BRAKING: f32 = 5.0;
const REV_LIMIT: f32 = 7.7;
const IDLE_RPM: f32 = 0.9;
const CLUTCH_REVS: f32 = 3.2;
const CLUTCH_SPEED: f32 = 3.0;
const RPM_SLEW: f32 = 22.0;
const BLIP_HOLD: f32 = 0.35;
const BLIP_RISE: f32 = 0.05;
const BLIP_SLEW: f32 = 40.0;
const SOLID_REACH: f32 = 4.0;
const UPTURNED_RESET: f32 = 1.5;
const REAR_TAIL: f32 = 0.3;
const REAR_BRAKING: f32 = 1.0;
const CLOD_SOFTNESS: f32 = 0.3;
const CLOD_MUD: [u8; 3] = [74, 56, 40];
const CLOD_SNOW: [u8; 3] = [215, 225, 235];
const CLOD_RATE: f32 = 0.05;
const CLOD_SPIN: f32 = 2.0;
const CLOD_FLING: f32 = 3.0;
const CLOD_CARRY: f32 = 0.45;
const CLOD_RISE: f32 = 3.5;
const NOTICE_Y: (i16, i16) = (165, 112);

#[derive(Clone, Copy, PartialEq)]
enum State {
    Title,
    Countdown(f32),
    Racing,
    TimeUp(f32),
    Finished(f32),
}

const PROGRESS: (i16, i16, i16) = (10, 227, 206);
const PROGRESS_TRACK: [biome::Rgb; 6] = [
    [70, 70, 80],
    [52, 52, 60],
    [44, 44, 52],
    [38, 38, 46],
    [32, 32, 38],
    [26, 26, 32],
];
const PROGRESS_FILL: [biome::Rgb; 6] = [
    [255, 244, 160],
    [255, 222, 70],
    [248, 200, 30],
    [232, 176, 18],
    [206, 146, 12],
    [160, 108, 8],
];
const TICK_FASTER: biome::Rgb = [90, 230, 80];
const TICK_SLOWER: biome::Rgb = [240, 60, 40];
const TICK_PASSED: biome::Rgb = [110, 210, 240];
const TICK_AHEAD: biome::Rgb = [235, 235, 235];
const PROGRESS_CLEARANCE: i16 = 16;
const SPLIT_LIST_Y: i16 = 76;
const ROW: i16 = 11;
const CARD_SHADE: u8 = 70;
const CARD_HEADER_Y: i16 = 122;
const CARD_ROWS_Y: i16 = 142;
const CARD_COLUMNS: (i16, i16) = (24, 172);
const FINISH_PROMPT_Y: i16 = 222;

#[derive(Default)]
struct Sprint {
    start: f32,
    finish: f32,
    start_index: usize,
    finish_index: usize,
    splits: Vec<f32>,
    best: Option<Vec<f32>>,
    finish_called: bool,
    resets: u32,
    top_speed: f32,
    time: f32,
    previous: f32,
    road_time: f32,
    air_time: f32,
    longest_air: f32,
    current_air: f32,
    rolls: u32,
    overturned: bool,
    driven: f32,
}

struct Banner {
    title: String,
    subtitle: String,
    color: [u8; 3],
    timer: f32,
}

struct Rally {
    vram: Vram,
    atlas: Atlas,
    art: art::Art,
    renderer: Renderer,
    track: Track,
    world: World,
    marks: marks::TyreMarks,
    flash: f32,
    thunder_timer: f32,
    thunder_delay: Option<(f32, f32)>,
    sustain: f32,
    car: Car,
    mesh: CarMesh,
    livery: livery::Livery,
    state: State,
    camera: Camera,
    camera_heading: f32,
    shake: f32,
    look: (f32, f32),
    camera_orbit: f32,
    camera_lift: f32,
    time_left: f32,
    elapsed: f32,
    next_checkpoint: usize,
    best: f32,
    banners: Vec<Banner>,
    section: usize,
    called: usize,
    fresh_call: f32,
    controls: Controls,
    drag: Option<((i32, i32), (i32, i32))>,
    frame: u32,
    show_stats: bool,
    frame_ms: f32,
    last_render: Option<web_time::Instant>,
    autopilot: bool,
    listener: sound::Listener,
    mode: Mode,
    clock: f32,
    pad_info: String,
    headlight_override: Option<bool>,
    sound: sound::SoundSystem,
    last_throttle: f32,
    gear: usize,
    rpm: f32,
    blip: f32,
    hide_hud: bool,
    notice: (f32, &'static str),
    crt: bool,
    menu_selection: usize,
    menu_latch: bool,
    livery_index: usize,
    render_ms: f32,
    seed: u64,
    sprint_choice: usize,
    sprint: Sprint,
    help: bool,
    spawn_index: usize,
    stranded: f32,
}

fn url_parameter(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let search = web_sys::window()?.location().search().ok()?;
        search.trim_start_matches('?').split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then(|| value.to_string())
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        match name {
            "seed" => std::env::args().nth(1),
            _ => None,
        }
    }
}

impl Sprint {
    fn record(&mut self, car: &Car) {
        self.top_speed = self.top_speed.max(car.speed());
        self.driven += car.speed().abs() * DT;
        if car.airborne {
            self.air_time += DT;
            self.current_air += DT;
            self.longest_air = self.longest_air.max(self.current_air);
        } else {
            self.current_air = 0.0;
            if car.ground == Ground::Road {
                self.road_time += DT;
            }
        }
        let overturned = car.overturned();
        if overturned && !self.overturned {
            self.rolls += 1;
        }
        self.overturned = overturned;
    }

    fn draw_progress(&self, hud: &mut Hud, distance: f32) {
        let (left, top, width) = PROGRESS;
        let length = (self.finish - self.start).max(1.0);
        let fraction = ((distance - self.start) / length).clamp(0.0, 1.0);
        hud.outlined_pill(left, top, width, &PROGRESS_TRACK);
        let filled = (fraction * width as f32) as i16;
        if filled >= 4 {
            hud.pill(left, top, filled, &PROGRESS_FILL);
        }
        for split in 1..SPLITS {
            let x = left + width * split as i16 / SPLITS as i16;
            let passed = self.splits.get(split - 1);
            let best = self.best.as_ref().and_then(|best| best.get(split).copied());
            let color = match (passed, best) {
                (Some(time), Some(best)) if *time <= best => TICK_FASTER,
                (Some(_), Some(_)) => TICK_SLOWER,
                (Some(_), None) => TICK_PASSED,
                (None, _) => TICK_AHEAD,
            };
            hud.rect(x, top - 2, 2, 11, [8, 8, 12]);
            hud.rect(x - 2, top - 4, 3, 11, [0, 0, 0]);
            hud.rect(x - 1, top - 3, 1, 9, color);
        }
        let flag = left + width - 3;
        hud.rect(flag + 1, top - 5, 5, 13, [8, 8, 12]);
        hud.rect(flag - 1, top - 7, 5, 13, [0, 0, 0]);
        hud.rect(flag, top - 6, 3, 11, TICK_AHEAD);
        for split in 1..=self.splits.len() {
            let (text, color) = self.split_line(split);
            hud.shadowed(6, SPLIT_LIST_Y + (split as i16 - 1) * ROW, &text, color);
        }
    }

    fn split_line(&self, split: usize) -> (String, biome::Rgb) {
        let time = if split <= self.splits.len() {
            self.splits[split - 1]
        } else {
            self.time
        };
        let label = if split < SPLITS {
            format!("S{split}")
        } else {
            "FIN".to_string()
        };
        let best = self.best.as_ref().and_then(|best| {
            if split < SPLITS {
                best.get(split).copied()
            } else {
                best.first().copied()
            }
        });
        match best {
            Some(best) => (
                format!("{label} {}  {}", race_time(time), time_delta(time - best)),
                if time <= best { GREEN } else { RED },
            ),
            None => (format!("{label} {}", race_time(time)), CYAN),
        }
    }

    fn draw_card(&self, hud: &mut Hud, seed: u64) {
        hud.shade(0, 0, SCREEN_WIDTH as u16, SCREEN_HEIGHT as u16, CARD_SHADE);
        hud.centered(6, "FINISH", YELLOW, Size::Huge);
        hud.centered(44, &race_time(self.time), WHITE, Size::Huge);
        let from = self.start_index as f32 * track::SAMPLE / 1000.0;
        let to = self.finish_index as f32 * track::SAMPLE / 1000.0;
        hud.shadowed_centered(
            84,
            &format!(
                "STAGE {seed:05}   {from:.2} - {to:.2} KM   ({:.2} KM)",
                to - from
            ),
            CYAN,
        );
        let best = self.best.as_ref().and_then(|best| best.first().copied());
        let (verdict, color) = match best {
            Some(best) if self.time < best => {
                (format!("NEW BEST  {}", time_delta(self.time - best)), GREEN)
            }
            Some(best) => (format!("BEST {}", race_time(best)), RED),
            None => ("FIRST RUN".to_string(), GREEN),
        };
        hud.centered(98, &verdict, color, Size::Large);
        let (left, right) = CARD_COLUMNS;
        hud.large(left, CARD_HEADER_Y, "SPLITS", YELLOW);
        hud.large(right, CARD_HEADER_Y, "STATS", YELLOW);
        for split in 1..=SPLITS {
            let (text, color) = self.split_line(split);
            hud.shadowed(left, CARD_ROWS_Y + (split as i16 - 1) * ROW, &text, color);
        }
        let average = (self.finish - self.start) / self.time.max(0.01) * 3.6;
        let on_road = (self.road_time / self.time.max(0.01) * 100.0).min(100.0);
        let stats = [
            format!("AVG {average:.0} KM/H"),
            format!("TOP {:.0} KM/H", self.top_speed * 3.6),
            format!("ON ROAD {on_road:.0}%"),
            format!("AIR {:.1}S  MAX {:.1}S", self.air_time, self.longest_air),
            format!("ROLLS {}  RESETS {}", self.rolls, self.resets),
            format!("DRIVEN {:.2} KM", self.driven / 1000.0),
        ];
        for (index, line) in stats.iter().enumerate() {
            hud.shadowed(right, CARD_ROWS_Y + index as i16 * ROW, line, WHITE);
        }
    }
}

fn requested_seed() -> Option<u64> {
    url_parameter("seed")?.parse().ok()
}

fn requested_finish() -> Option<usize> {
    url_parameter("to")?.parse().ok()
}

fn race_time(seconds: f32) -> String {
    let hundredths = (seconds.max(0.0) * 100.0).round() as u32;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

fn time_delta(seconds: f32) -> String {
    let sign = if seconds < 0.0 { '-' } else { '+' };
    format!("{sign}{:.2}", seconds.abs())
}

fn stage_seed() -> u64 {
    requested_seed().unwrap_or_else(new_seed)
}

fn new_seed() -> u64 {
    let now = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1);
    rng::hash(now, 0x5eed, 1) % 100_000
}

impl Rally {
    fn new(seed: u64) -> Self {
        let mut vram = Vram::new();
        let atlas = Atlas::build(&mut vram, seed);
        let art = art::Art::load(&mut vram);
        let livery_index = storage::load_livery().unwrap_or(seed as usize) % livery::LIVERIES.len();
        let livery = livery::LIVERIES[livery_index];
        let car_atlas = livery::build(&mut vram, (seed % 98) as u32 + 1);
        livery::write_clut(&mut vram, &livery, false);
        let mut track = Track::new(seed);
        let mut car = Car::new(&track);
        if let Some(start) = url_parameter("at").and_then(|value| value.parse::<usize>().ok()) {
            track.ensure(start + 200);
            let sample = track.sample(start);
            car.x = sample.x;
            car.z = sample.z;
            car.reset_to_track(&track);
        }
        let camera_heading = car.heading;
        let spawn_index = car.index;
        let mut rally = Self {
            vram,
            atlas,
            art,
            renderer: Renderer::new(),
            world: World::new(seed),
            marks: marks::TyreMarks::default(),
            flash: 0.0,
            thunder_timer: THUNDER_INTERVAL,
            thunder_delay: None,
            sustain: 0.0,
            car,
            mesh: CarMesh::build(&car_atlas),
            livery,
            state: State::Title,
            camera: Camera {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
            },
            camera_heading,
            shake: 0.0,
            look: (0.0, 0.0),
            camera_orbit: 0.0,
            camera_lift: 0.0,
            time_left: START_TIME,
            elapsed: 0.0,
            next_checkpoint: CHECKPOINT_SPACING,
            best: storage::load_best(),
            banners: Vec::new(),
            section: 0,
            called: 0,
            fresh_call: 0.0,
            controls: Controls::default(),
            drag: None,
            frame: 0,
            show_stats: url_parameter("stats").is_some(),
            frame_ms: 16.7,
            last_render: None,
            autopilot: false,
            listener: sound::Listener::default(),
            mode: Mode::RaceTheClock,
            clock: 0.12,
            pad_info: String::new(),
            headlight_override: None,
            sound: sound::SoundSystem::default(),
            last_throttle: 0.0,
            gear: 0,
            rpm: IDLE_RPM,
            blip: 0.0,
            hide_hud: false,
            notice: (0.0, ""),
            crt: matches!(psxel_engine::option("crt").as_deref(), Some("1" | "on")),
            menu_selection: 0,
            menu_latch: false,
            livery_index,
            render_ms: 0.0,
            seed,
            track,
            sprint_choice: 0,
            sprint: Sprint::default(),
            help: false,
            spawn_index,
            stranded: 0.0,
        };
        let default = requested_mode().or(requested_finish().map(|_| Mode::Sprint));
        if let Some(mode) = default {
            rally.mode = mode;
            rally.menu_selection = MODES
                .iter()
                .position(|(candidate, _)| *candidate == mode)
                .unwrap_or(0);
        }
        rally
            .atlas
            .update_biome_cluts(&mut rally.vram, &rally.track.biomes, 0.0);
        rally
    }

    fn restart(&mut self, seed: u64) {
        let best = self.best;
        let show_stats = self.show_stats;
        let autopilot = self.autopilot;
        let mode = self.mode;
        let menu_selection = self.menu_selection;
        let sprint_choice = self.sprint_choice;
        let sound = std::mem::take(&mut self.sound);
        let clock = self.clock;
        *self = Self::new(seed);
        self.sound = sound;
        self.clock = clock;
        self.best = best;
        self.show_stats = show_stats;
        self.autopilot = autopilot;
        self.mode = mode;
        self.menu_selection = menu_selection;
        self.sprint_choice = sprint_choice;
    }

    fn sprint_finish_index(&self) -> usize {
        let start = self.spawn_index;
        requested_finish()
            .filter(|&finish| finish > start)
            .unwrap_or(start + (SPRINT_LENGTHS[self.sprint_choice] / track::SAMPLE) as usize)
    }

    fn mode_label(&self, mode: Mode, label: &str) -> String {
        match mode {
            Mode::Sprint => {
                let metres =
                    Track::distance(self.sprint_finish_index()) - Track::distance(self.spawn_index);
                format!("{label} {:.0} KM", metres / 1000.0)
            }
            _ => label.to_string(),
        }
    }

    fn begin_sprint(&mut self) {
        let start_index = self.car.index;
        let finish_index = self.sprint_finish_index();
        let stage = format!("{}-{start_index}-{finish_index}", self.seed);
        let start = self.car.distance();
        if self.mode == Mode::Sprint {
            self.clock = rng::hash_float(self.seed ^ SPRINT_CLOCK_SALT, start_index as u64, 0);
        }
        self.world.sprint = (self.mode == Mode::Sprint).then_some((start_index, finish_index));
        self.world.splits = match self.mode {
            Mode::Sprint => (1..SPLITS)
                .map(|split| start_index + (finish_index - start_index) * split / SPLITS)
                .collect(),
            _ => Vec::new(),
        };
        self.sprint = Sprint {
            start,
            finish: Track::distance(finish_index),
            start_index,
            finish_index,
            best: storage::load_sprint(&stage),
            previous: start,
            ..Sprint::default()
        };
    }

    fn sprint_progress(&mut self, distance: f32) {
        let start = self.sprint.start;
        let length = (self.sprint.finish - start).max(1.0);
        while self.sprint.splits.len() < SPLITS - 1
            && distance >= start + length * (self.sprint.splits.len() + 1) as f32 / SPLITS as f32
        {
            self.sprint.splits.push(self.elapsed);
        }
        if distance >= self.sprint.finish {
            let moved = (distance - self.sprint.previous).max(0.001);
            let over = (distance - self.sprint.finish) / moved;
            self.sprint.time = self.elapsed - DT * over.clamp(0.0, 1.0);
            let improved = self
                .sprint
                .best
                .as_ref()
                .and_then(|best| best.first())
                .is_none_or(|&best| self.sprint.time < best);
            if improved {
                let mut record = vec![self.sprint.time];
                record.extend(&self.sprint.splits);
                let stage = format!(
                    "{}-{}-{}",
                    self.seed, self.sprint.start_index, self.sprint.finish_index
                );
                storage::save_sprint(&stage, &record);
            }
            self.state = State::Finished(0.0);
        }
        self.sprint.previous = distance;
    }

    fn menu_label(&self, row: usize) -> String {
        match menu_row(row) {
            MenuRow::Mode(index) => self.mode_label(MODES[index].0, MODES[index].1),
            MenuRow::Car => format!("< {} >", self.livery.name),
            MenuRow::Help => "HELP".to_string(),
        }
    }

    fn adjust_menu(&mut self, row: usize, step: i32) {
        match menu_row(row) {
            MenuRow::Mode(index)
                if MODES[index].0 == Mode::Sprint && requested_finish().is_none() =>
            {
                self.cycle_sprint(step)
            }
            MenuRow::Car => self.select_livery(step),
            _ => {}
        }
    }

    fn recover_autopilot(&mut self) {
        let off_road = self.car.lateral.abs() > STRANDED_DISTANCE;
        let stranded = self.car.speed().abs() < STRANDED_SPEED || off_road;
        self.stranded = if stranded { self.stranded + DT } else { 0.0 };
        if self.stranded > STRANDED_TIME || self.car.upturned > UPTURNED_RESET {
            self.car.reset_to_track(&self.track);
            self.camera_heading = self.car.heading;
            self.stranded = 0.0;
        }
    }

    fn cycle_sprint(&mut self, step: i32) {
        let count = SPRINT_LENGTHS.len() as i32;
        self.sprint_choice = (self.sprint_choice as i32 + step).rem_euclid(count) as usize;
        self.sound.trigger(sound::Effect::Call, 0.3, 1.3);
    }

    fn select_livery(&mut self, step: i32) {
        let count = livery::LIVERIES.len() as i32;
        self.livery_index = (self.livery_index as i32 + step).rem_euclid(count) as usize;
        self.livery = livery::LIVERIES[self.livery_index];
        storage::save_livery(self.livery_index);
        self.sound.trigger(sound::Effect::Call, 0.3, 1.2);
    }

    fn autopilot_controls(&self) -> Controls {
        let car = &self.car;
        let speed = car.speed();
        let look = (8.0 + speed.max(0.0) * 0.5) / track::SAMPLE;
        let anchor = self
            .track
            .surface(car.x, car.z, car.y)
            .1
            .map(|road| road.index)
            .unwrap_or(car.index);
        let ahead = anchor + look as usize + 1;
        let target = self.track.sample(ahead);
        let (tx, tz) = target.offset(self.racing_line(ahead));
        let (dx, dz) = (tx - car.x, tz - car.z);
        let mut error = dx.atan2(dz) - car.heading;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        let grip = self.track.biomes.scalar(car.distance(), |b| b.grip);
        let horizon = anchor + 1..anchor + 2 + (speed.max(10.0) * 2.6 / track::SAMPLE) as usize;
        let curvature = horizon
            .map(|index| self.track.sample(index).curvature.abs())
            .fold(0.004, f32::max);
        let safe_speed = ((grip * 28.0 + 3.0) / (curvature * LINE_EASE)).sqrt() * AUTOPILOT_PACE;
        let notes: Vec<&PaceNote> = self.track.upcoming_notes(anchor, 5).collect();
        let crest_ahead = notes.windows(2).any(|pair| {
            let (crest, after) = (pair[0], pair[1]);
            matches!(crest.kind, track::NoteKind::Crest | track::NoteKind::Jump)
                && crest.start < anchor + (speed.max(10.0) * 2.5 / track::SAMPLE) as usize
                && matches!(
                    after.kind,
                    track::NoteKind::Turn {
                        severity: 0..=3,
                        ..
                    }
                )
                && after.start < crest.end + 20
        });
        let safe_speed = if crest_ahead {
            safe_speed.min(21.0)
        } else {
            safe_speed
        };
        let yumps_ahead = notes
            .iter()
            .any(|note| matches!(note.kind, track::NoteKind::Yumps(_)) && note.start < anchor + 10);
        let safe_speed = if yumps_ahead {
            safe_speed.min(track::YUMP_SPEED)
        } else {
            safe_speed
        };
        let gap_ahead = notes
            .iter()
            .any(|note| note.kind == track::NoteKind::Gap && note.start < anchor + 20);
        let safe_speed = if gap_ahead {
            safe_speed.max(track::GAP_SPEED)
        } else {
            safe_speed
        };
        let throttle = ((safe_speed - speed) * 0.4).clamp(-1.0, 1.0);
        let hairpin = notes.iter().find_map(|note| match note.kind {
            track::NoteKind::Turn {
                direction,
                severity: 0,
            } if (note.start..note.start + FLICK_SAMPLES).contains(&anchor) => {
                Some((direction, note.end))
            }
            _ => None,
        });
        let flick = hairpin
            .filter(|&(_, end)| {
                let mut turn = self.track.sample(end).heading - car.heading;
                while turn > std::f32::consts::PI {
                    turn -= std::f32::consts::TAU;
                }
                while turn < -std::f32::consts::PI {
                    turn += std::f32::consts::TAU;
                }
                turn.abs() > FLICK_TURN && speed > FLICK_SPEED && !car.airborne
            })
            .map(|(direction, _)| direction);
        let steer = match flick {
            Some(direction) => direction.sign(),
            None => (error * 3.0 - car.yaw_rate * 0.15).clamp(-1.0, 1.0),
        };
        Controls {
            throttle: if flick.is_some() { 0.3 } else { throttle },
            steer,
            handbrake: flick.is_some(),
        }
    }

    fn racing_line(&self, index: usize) -> f32 {
        let window = |reach: usize| {
            let first = index.saturating_sub(reach);
            let count = (index + reach + 1 - first) as f32;
            (first..=index + reach)
                .map(|near| self.track.sample(near).curvature)
                .sum::<f32>()
                / count
        };
        let limit = (self.track.half_width(index) - LINE_MARGIN).max(0.0);
        ((window(LINE_NARROW) - window(LINE_WIDE)) * LINE_GAIN).clamp(-limit, limit)
    }

    fn read_controls(&mut self, input: &Input) {
        let axis = |negative: &[Key], positive: &[Key]| {
            let held = |keys: &[Key]| keys.iter().any(|key| input.held(*key));
            (held(positive) as i32 - held(negative) as i32) as f32
        };
        let mut throttle = axis(&[Key::ArrowDown, Key::KeyS], &[Key::ArrowUp, Key::KeyW]);
        let mut steer = axis(&[Key::ArrowLeft, Key::KeyA], &[Key::ArrowRight, Key::KeyD]);
        let mut handbrake = input.held(Key::Space);
        self.drag = None;
        self.look = input
            .gamepad
            .map(|pad| (pad.stick(2, LOOK_DEAD_ZONE), pad.stick(3, LOOK_DEAD_ZONE)))
            .unwrap_or((0.0, 0.0));
        if let (Some(delta), Some(drag)) = (input.drag_delta(), input.drag) {
            let dead = |value: f32, zone: f32| {
                if value.abs() < zone {
                    0.0
                } else {
                    value - zone * value.signum()
                }
            };
            steer = (dead(delta.0, 0.015) / 0.13).clamp(-1.0, 1.0);
            throttle = (-dead(delta.1, 0.015) / 0.10).clamp(-1.0, 1.0);
            handbrake |= input.touches.len() >= 2;
            let width = SCREEN_WIDTH as u32;
            self.drag = Some((
                input.to_frame(drag.start, width),
                input.to_frame(drag.current, width),
            ));
        }
        if let Some(pad) = input.gamepad {
            use psxel_engine::Gamepad as Pad;
            let stick = pad.stick(0, 0.12);
            let pad_steer = stick.signum() * stick.abs().powf(1.5) + pad.value(Pad::RIGHT)
                - pad.value(Pad::LEFT);
            let gas = pad.value(Pad::RT).max(pad.value(Pad::A));
            let brake = pad.value(Pad::LT).max(pad.value(Pad::X));
            if pad_steer != 0.0 {
                steer = pad_steer.clamp(-1.0, 1.0);
            }
            if gas > 0.05 || brake > 0.05 {
                throttle = (gas - brake).clamp(-1.0, 1.0);
            }
            handbrake |=
                pad.held(Pad::B) || pad.held(Pad::Y) || pad.held(Pad::RB) || pad.held(Pad::LB);
        }
        self.controls = Controls {
            throttle,
            steer,
            handbrake,
        };
        if self.autopilot && self.drag.is_none() && throttle == 0.0 && steer == 0.0 {
            self.controls = self.autopilot_controls();
        }
    }

    fn race_update(&mut self) {
        let mut events = self.car.update(self.controls, &mut self.track);
        let mut solids =
            self.world
                .landscape
                .solid_near(&self.track, self.car.x, self.car.z, SOLID_REACH);
        solids.extend(self.world.sprint_fences(
            &self.track,
            (self.car.x, self.car.z),
            self.car.index,
            SOLID_REACH,
        ));
        events.impact = events.impact.max(self.car.collide_with_solids(&solids));
        let road_y = self.track.sample(self.car.index).y;
        if self.track.near_gap(self.car.index, 3)
            && (self.car.y < road_y - CANYON_FALL && !self.car.airborne
                || self.car.y < road_y - CANYON_FALL * 6.0)
        {
            self.car.reset_to_track(&self.track);
            self.camera_heading = self.car.heading;
            self.sprint.resets += 1;
        }
        let distance = self.car.distance();
        let speed = self.car.speed();
        self.sprint.record(&self.car);

        if events.impact > 1.0 {
            self.sound
                .trigger(sound::Effect::Thud, (events.impact / 10.0).min(1.0), 1.0);
        }
        if events.landed > 3.0 {
            self.sound
                .trigger(sound::Effect::Thud, (events.landed / 12.0).min(0.9), 0.8);
        }
        if self.last_throttle > 0.7 && self.controls.throttle < 0.1 && self.engine_rpm() > 5.0 {
            let random = |salt: u64| rng::hash_float(self.seed ^ 0x9095, self.frame as u64, salt);
            self.sound
                .trigger(sound::Effect::Pop, 0.6, 0.9 + random(0) * 0.25);
            let pops = 1 + (random(1) * 4.0) as u32;
            for pop in 0..pops {
                let frames = 3 + pop * 4 + (random(2 + pop as u64) * 4.0) as u32;
                let effect = if random(10 + pop as u64) < 0.3 {
                    sound::Effect::Crackle
                } else {
                    sound::Effect::Pop
                };
                self.sound.trigger_after(
                    frames,
                    effect,
                    0.25 + random(20 + pop as u64) * 0.3,
                    0.85 + random(30 + pop as u64) * 0.35,
                );
            }
        }
        self.last_throttle = self.controls.throttle;
        if events.impact > 2.0 {
            self.shake = (self.shake + events.impact * 0.04).min(0.6);
        }
        if events.landed > 4.0 {
            self.shake = (self.shake + events.landed * 0.02).min(0.5);
        }
        let dust = self.track.biomes.color(distance, |b| b.dust);
        let rough = self.car.ground != Ground::Road;
        self.shake = self.shake.max(self.car.rattle * RATTLE_SHAKE);
        let kick = events.sliding * 0.35
            + if rough { speed.abs() * 0.05 } else { 0.0 }
            + self.car.softness * speed.abs() * 0.04
            + if self.controls.throttle > 0.5 && speed < 10.0 {
                0.6
            } else {
                0.0
            };
        if kick > 0.3 && !self.car.airborne && speed.abs() > 2.0 {
            let (fx, fz) = self.car.forward();
            for side in [-0.8f32, 0.8] {
                let (rx, rz) = self.car.right();
                let position = [
                    self.car.x - fx * 1.8 + rx * side,
                    self.car.y,
                    self.car.z - fz * 1.8 + rz * side,
                ];
                self.world.spawn_dust(
                    position,
                    (-self.car.velocity.0, -self.car.velocity.1),
                    dust,
                    kick * 0.25,
                );
            }
        }

        let ground = self.track.ground_at(self.car.index);
        let churned = rough || self.car.softness > CLOD_SOFTNESS;
        if churned && !self.car.airborne && speed.abs() > 3.0 {
            let color = match ground {
                art::Ground::Snow => CLOD_SNOW,
                art::Ground::Earth => scale_rgb(dust, 0.8),
                _ if self.car.wet => scale_rgb(CLOD_MUD, 0.75),
                _ => CLOD_MUD,
            };
            let spin = (self.controls.throttle - 0.4).max(0.0) * CLOD_SPIN;
            let amount = speed.abs() * CLOD_RATE + spin + events.sliding * 0.3;
            let (fx, fz) = self.car.forward();
            let (rx, rz) = self.car.right();
            let fling = CLOD_FLING + spin;
            let thrown = [
                self.car.velocity.0 * CLOD_CARRY - fx * fling,
                CLOD_RISE,
                self.car.velocity.1 * CLOD_CARRY - fz * fling,
            ];
            for side in [-0.7f32, 0.7] {
                let position = [
                    self.car.x - fx * 1.3 + rx * side,
                    self.car.y,
                    self.car.z - fz * 1.3 + rz * side,
                ];
                self.world
                    .spawn_clods(position, thrown, color, amount * 0.5);
            }
        }

        let spray = biome::lerp_rgb(
            self.track.biomes.color(distance, |b| b.sky_horizon),
            [235, 240, 245],
            0.5,
        );
        let ploughing = self.car.water_depth > 0.05 && speed.abs() > 4.0;
        if (events.splash > 2.0 || ploughing) && !self.car.airborne {
            let burst = if events.splash > 2.0 {
                events.splash * SPRAY_BURST
            } else {
                speed.abs() * SPRAY_TRAIL * (1.0 + self.car.water_depth * 4.0)
            };
            let (fx, fz) = self.car.forward();
            let (rx, rz) = self.car.right();
            let pace = speed.abs();
            for side in [-1.0f32, 1.0] {
                let position = [
                    self.car.x + fx * 1.0 + rx * side * 0.9,
                    self.car.y,
                    self.car.z + fz * 1.0 + rz * side * 0.9,
                ];
                let thrown = [
                    self.car.velocity.0 * SPRAY_CARRY + rx * side * pace * SPRAY_WIDE,
                    SPRAY_RISE + pace * SPRAY_LIFT,
                    self.car.velocity.1 * SPRAY_CARRY + rz * side * pace * SPRAY_WIDE,
                ];
                self.world
                    .spawn_clods(position, thrown, SPRAY_COLOR, burst * 0.5);
            }
        }
        if events.splash > 2.0 {
            self.sound.trigger(
                sound::Effect::Splash,
                (events.splash / 18.0).min(1.0)
                    * if self.car.water_depth > 0.05 {
                        1.0
                    } else {
                        PUDDLE_SPLASH
                    },
                0.9 + (self.frame % 5) as f32 * 0.05,
            );
        }
        if self.car.water_depth > 0.1 && speed.abs() > 4.0 && self.frame.is_multiple_of(20) {
            self.sound
                .trigger(sound::Effect::Splash, (speed.abs() / 40.0).min(0.6), 1.1);
        }
        if self.car.wet && speed.abs() > 3.0 && self.car.water_depth <= MIST_DEPTH {
            let (fx, fz) = self.car.forward();
            let (rx, rz) = self.car.right();
            let amount = (speed.abs() * 0.05 * (1.0 + self.car.water_depth * 2.0)
                + events.splash * 0.08)
                .min(MIST_CAP);
            for side in [-0.8f32, 0.8] {
                let position = [
                    self.car.x + fx * 1.2 + rx * side,
                    self.car.y,
                    self.car.z + fz * 1.2 + rz * side,
                ];
                self.world.spawn_dust(
                    position,
                    (self.car.velocity.0 * 0.5, self.car.velocity.1 * 0.5),
                    spray,
                    amount,
                );
            }
        }

        if self.car.index >= self.next_checkpoint && self.mode != Mode::Sprint {
            self.next_checkpoint += CHECKPOINT_SPACING;
            let bonus =
                CHECKPOINT_BONUS + (self.track.biomes.section(distance) as f32 * -1.5).max(-14.0);
            let subtitle = match self.mode {
                Mode::RaceTheClock => {
                    self.time_left += bonus;
                    format!("+{bonus:.1} SEC")
                }
                Mode::Sprint => String::new(),
                Mode::EnjoyTheScenery => format!("{:.1} KM", self.car.distance() / 1000.0),
            };
            self.banners.push(Banner {
                title: "CHECKPOINT".into(),
                subtitle,
                color: GREEN,
                timer: 2.5,
            });
        }

        let section = self.track.biomes.section(distance + biome::BLEND_LENGTH);
        if section != self.section {
            self.section = section;
            let next = &BIOMES[self.track.biomes.biome_index(section)];
            self.banners.push(Banner {
                title: next.name.into(),
                subtitle: next.surface.to_string(),
                color: CYAN,
                timer: 3.5,
            });
        }

        let call_distance = CALL_AHEAD + speed.max(0.0) * CALL_SECONDS;
        while let Some(note) = self.track.notes.get(self.called) {
            let past_finish =
                self.mode == Mode::Sprint && Track::distance(note.start) >= self.sprint.finish;
            if note.start <= self.car.index || past_finish {
                self.called += 1;
            } else if Track::distance(note.start) - distance < call_distance {
                let tier = codriver::tier(speed.abs(), note);
                let limit = match self.mode {
                    Mode::Sprint => self.sprint.finish_index,
                    _ => usize::MAX,
                };
                let (words, used) = codriver::chained(&self.track, self.called, limit);
                self.called += used;
                self.fresh_call = 0.6;
                self.sound.say(words, tier);
            } else {
                break;
            }
        }
        if self.mode == Mode::Sprint
            && !self.sprint.finish_called
            && self.sprint.finish - distance < call_distance
        {
            self.sprint.finish_called = true;
            self.fresh_call = 0.6;
            let tier = codriver::speed_tier(speed.abs());
            self.sound
                .say_always(vec![codriver::Word::Into, codriver::Word::Finish], tier);
        }
        self.fresh_call = (self.fresh_call - DT).max(0.0);

        self.elapsed += DT;
        if self.mode == Mode::Sprint {
            self.sprint_progress(distance);
            return;
        }
        if self.mode == Mode::EnjoyTheScenery {
            return;
        }
        self.time_left -= DT;
        if self.time_left <= 0.0 {
            self.time_left = 0.0;
            self.best = self.best.max(distance);
            storage::save_best(self.best);
            self.state = State::TimeUp(0.0);
        }
    }

    fn update_camera(&mut self) {
        let car = &self.car;
        let title = matches!(self.state, State::Title);
        if title {
            let orbit = self.frame as f32 * 0.006;
            let target = car.heading + orbit.sin() * 2.4 + std::f32::consts::PI * 0.15;
            self.camera_heading = target;
        } else {
            let lag = if car.airborne { 0.04 } else { 0.09 };
            let mut difference = car.heading - self.camera_heading;
            while difference > std::f32::consts::PI {
                difference -= std::f32::consts::TAU;
            }
            while difference < -std::f32::consts::PI {
                difference += std::f32::consts::TAU;
            }
            self.camera_heading += difference * lag;
        }
        let return_rate = (LOOK_RETURN * DT).min(1.0);
        if self.look.0 == 0.0 {
            self.camera_orbit -= self.camera_orbit * return_rate;
        } else {
            self.camera_orbit = (self.camera_orbit + self.look.0 * LOOK_SPEED * DT)
                .clamp(-std::f32::consts::PI, std::f32::consts::PI);
        }
        let lift_target = -self.look.1 * LOOK_LIFT;
        self.camera_lift += (lift_target - self.camera_lift) * return_rate;
        let view_heading = self.camera_heading + self.camera_orbit;
        let (fx, fz) = (view_heading.sin(), view_heading.cos());
        let back = if title { 8.5 } else { 7.2 };
        let height = if title { 2.6 } else { 2.7 } + self.camera_lift;
        let mut x = car.x - fx * back;
        let mut z = car.z - fz * back;
        let (index, _, lateral) = self.track.locate(x, z, car.index);
        let side = lateral.signum();
        if let Some(wall) = self.track.treeline(index, side) {
            let over = lateral.abs() - (wall.abs() - CAMERA_TREELINE);
            if over > 0.0 && car.lateral * side < wall.abs() {
                let (rx, rz) = self.track.sample(index).right();
                x -= rx * side * over;
                z -= rz * side * over;
            }
        }
        let ground = self.track.surface(x, z, car.y + 1.0).0;
        let mut y = (car.y + height).max(ground + 1.2);
        if let Some(hit) = self.track.structure_at(x, z, 1.0) {
            if hit.tunnel && car.y < hit.height + track::TUNNEL_HEIGHT {
                y = y.min(hit.height + track::TUNNEL_HEIGHT - 0.6);
            }
        }
        let position = car.index as f32 + car.along;
        let span = self
            .track
            .tunnels
            .iter()
            .map(|tunnel| {
                let entry =
                    (position - (tunnel.start as f32 - TUNNEL_CAMERA_BLEND)) / TUNNEL_CAMERA_BLEND;
                let exit = ((tunnel.end + TUNNEL_CAMERA_EXIT) as f32 + TUNNEL_CAMERA_BLEND
                    - position)
                    / TUNNEL_CAMERA_BLEND;
                entry.min(exit).clamp(0.0, 1.0)
            })
            .fold(0.0f32, f32::max);
        let car_road = self.track.sample(car.index);
        let car_road_y = car_road.y + (self.track.sample(car.index + 1).y - car_road.y) * car.along;
        let beside =
            (track::STRUCTURE_KERB + TUNNEL_CAMERA_MARGIN + self.track.half_width(car.index)
                - car.lateral.abs())
                / TUNNEL_CAMERA_MARGIN;
        let below = (car.y - car_road_y + TUNNEL_CAMERA_DROP) / TUNNEL_CAMERA_DROP;
        let blend = span * beside.min(below).clamp(0.0, 1.0);
        if blend > 0.0 && !title {
            let (index, t, _) = self.track.locate(x, z, car.index);
            let (a, b) = (self.track.sample(index), self.track.sample(index + 1));
            let lerp = |from: f32, to: f32| from + (to - from) * t;
            let (ar, br) = (a.right(), b.right());
            let (rx, rz) = (lerp(ar.0, br.0), lerp(ar.1, br.1));
            let length = rx.hypot(rz);
            let (rx, rz) = (rx / length, rz / length);
            let (road_x, road_z) = (lerp(a.x, b.x), lerp(a.z, b.z));
            let road_y = lerp(a.y, b.y);
            let lateral = (x - road_x) * rx + (z - road_z) * rz;
            let limit = (self.track.half_width(index) - TUNNEL_CAMERA_MARGIN).max(0.0);
            let correction = lateral.clamp(-limit, limit) - lateral;
            let bore_y = y
                .min(road_y + track::TUNNEL_HEIGHT - TUNNEL_CAMERA_CEILING)
                .max(road_y + 1.2);
            x += rx * correction * blend;
            z += rz * correction * blend;
            y += (bore_y - y) * blend;
        }
        let mut rng = Rng::new(self.frame as u64);
        if self.shake > 0.0 {
            x += rng.range(-1.0, 1.0) * self.shake;
            y += rng.range(-1.0, 1.0) * self.shake;
            z += rng.range(-1.0, 1.0) * self.shake;
            self.shake = (self.shake - DT * 1.5).max(0.0);
        }
        let lead = 4.0 * self.camera_orbit.cos().max(0.0);
        let target = (
            car.x + car.forward().0 * lead,
            car.y + 1.0,
            car.z + car.forward().1 * lead,
        );
        let (dx, dy, dz) = (target.0 - x, target.1 - y, target.2 - z);
        self.camera = Camera {
            x,
            y,
            z,
            yaw: dx.atan2(dz),
            pitch: (-dy).atan2((dx * dx + dz * dz).sqrt()),
            roll: if title { 0.0 } else { -car.roll * 0.3 },
        };
    }

    fn engine_rpm(&self) -> f32 {
        self.rpm
    }

    fn update_gearbox(&mut self) {
        let speed = self.car.speed().abs();
        let throttle = self.controls.throttle;
        let at = |gear: usize| speed * GEAR_TOP / GEAR_STEP.powi(4 - gear as i32);
        if self.gear < 4
            && at(self.gear) > SHIFT_UP
            && (throttle > 0.2 || at(self.gear) > REV_LIMIT)
        {
            self.gear += 1;
        } else if self.gear > 0 {
            let floor = if throttle < -0.1 {
                SHIFT_DOWN_BRAKING
            } else {
                SHIFT_DOWN
            };
            if at(self.gear) < floor {
                self.gear -= 1;
                if throttle < 0.2 {
                    self.blip = BLIP_HOLD;
                }
            }
        }
        self.blip = (self.blip - DT).max(0.0);
        let clutch = IDLE_RPM + throttle.max(0.0) * CLUTCH_REVS;
        let mut target = at(self.gear).max(if speed < CLUTCH_SPEED {
            clutch
        } else {
            IDLE_RPM
        });
        if self.car.airborne || self.car.overturned() {
            target = target.max(IDLE_RPM + throttle.max(0.0) * (REV_LIMIT - IDLE_RPM));
        }
        let lift = if self.blip > 0.0 {
            1.0 + BLIP_RISE
        } else {
            1.0
        };
        let target = (target * lift).min(REV_LIMIT);
        let slew = if self.blip > 0.0 { BLIP_SLEW } else { RPM_SLEW };
        self.rpm += (target - self.rpm).clamp(-slew * DT, slew * DT);
    }

    fn landmark_ahead(&self) -> bool {
        let reach = self.car.speed().abs() * FILL_LEAD / track::SAMPLE;
        let horizon = self.car.index + reach as usize;
        self.track.upcoming_notes(self.car.index, 4).any(|note| {
            matches!(note.kind, track::NoteKind::Jump | track::NoteKind::Gap)
                && note.start > self.car.index
                && note.start < horizon
        })
    }

    fn reverb(&self, biome: &biome::Biome) -> f32 {
        let tunnel = self
            .track
            .structure_at(self.car.x, self.car.z, 1.0)
            .is_some_and(|hit| hit.tunnel && self.car.y < hit.height + track::TUNNEL_HEIGHT);
        if tunnel {
            TUNNEL_REVERB
        } else if biome.ground == art::Ground::Earth {
            CANYON_REVERB
        } else {
            REVERB
        }
    }

    fn conditions(&self, distance: f32) -> weather::Conditions {
        weather::conditions(&self.track, distance, daytime::phase(self.clock).daylight)
    }

    fn update_storm(&mut self, storm: f32) {
        self.flash = (self.flash - DT * FLASH_DECAY).max(0.0);
        let random = |salt: u64| rng::hash_float(self.seed ^ 0x7d0e, self.frame as u64, salt);
        if let Some((delay, volume)) = self.thunder_delay {
            let delay = delay - DT;
            if delay <= 0.0 {
                self.sound
                    .trigger(sound::Effect::Thunder, volume, 0.85 + random(1) * 0.25);
                self.thunder_delay = None;
            } else {
                self.thunder_delay = Some((delay, volume));
            }
        }
        if storm <= 0.05 || self.state == State::Title {
            return;
        }
        self.thunder_timer -= DT * storm;
        if self.thunder_timer <= 0.0 {
            let distance = random(2);
            self.flash = 1.0 - distance * 0.6;
            self.thunder_delay = Some((
                0.2 + distance * THUNDER_DELAY,
                (1.0 - distance * 0.6) * storm.max(0.5),
            ));
            self.thunder_timer = THUNDER_INTERVAL + random(3) * THUNDER_SPREAD;
        }
    }

    fn headlights_on(&self) -> bool {
        self.headlight_override
            .unwrap_or(daytime::phase(self.clock).daylight < 0.55)
    }

    fn lighting(&self, distance: f32) -> Lighting {
        let biomes = &self.track.biomes;
        let phase = daytime::phase(self.clock);
        let sky = daytime::apply(
            phase,
            daytime::Sky {
                top: biomes.color(distance, |b| b.sky_top),
                horizon: biomes.color(distance, |b| b.sky_horizon),
                fog: biomes.color(distance, |b| b.fog),
                sun: biomes.color(distance, |b| b.sun),
                ambient: biomes.color(distance, |b| b.ambient),
            },
        );
        let headlight = self.headlights_on().then(|| world::Headlight {
            x: self.car.x,
            z: self.car.z,
            forward: self.car.forward(),
            strength: 1.0 - phase.daylight * 0.7,
            rear: if self.controls.throttle < -0.1 || self.controls.handbrake {
                REAR_BRAKING
            } else {
                REAR_TAIL
            },
        });
        let conditions = self.conditions(distance);
        let cloud = conditions.overcast;
        let grey = |color: biome::Rgb| {
            let level = (color[0] as u32 + color[1] as u32 + color[2] as u32) / 3;
            scale_rgb([level as u8; 3], STORM_DIMMING)
        };
        let overcast =
            |color: biome::Rgb, amount: f32| biome::lerp_rgb(color, grey(color), cloud * amount);
        let sky = daytime::Sky {
            top: overcast(sky.top, 0.95),
            horizon: overcast(sky.horizon, 0.8),
            fog: overcast(sky.fog, 0.6),
            sun: biome::lerp_rgb(sky.sun, scale_rgb(sky.sun, STORM_DIMMING), cloud),
            ambient: overcast(sky.ambient, 0.4),
        };
        let dust = biomes.color(distance, |b| b.dust);
        let dusted = |color: biome::Rgb, amount: f32| {
            biome::lerp_rgb(color, dust, conditions.dust_storm * amount)
        };
        let sky = daytime::Sky {
            top: dusted(sky.top, 0.85),
            horizon: dusted(sky.horizon, 0.9),
            fog: biome::lerp_rgb(
                sky.fog,
                scale_rgb(dust, DUST_HAZE),
                conditions.dust_storm * 0.85,
            ),
            sun: dusted(sky.sun, 0.4),
            ambient: dusted(sky.ambient, 0.3),
        };
        let enclosed = (self.car.index.saturating_sub(2)..self.car.index + CANOPY_AHEAD)
            .map(|index| {
                [-1.0f32, 1.0]
                    .iter()
                    .filter(|&&side| self.track.treeline(index, side).is_some())
                    .count() as f32
                    * 0.5
            })
            .sum::<f32>()
            / (CANOPY_AHEAD + 2) as f32;
        let sky = daytime::Sky {
            sun: scale_rgb(sky.sun, 1.0 - CANOPY_SUN * enclosed),
            ambient: scale_rgb(sky.ambient, 1.0 - CANOPY_AMBIENT * enclosed),
            fog: biome::lerp_rgb(sky.fog, scale_rgb(sky.fog, CANOPY_FOG), enclosed),
            ..sky
        };
        let flicker = if self.frame % 6 < 3 { 1.0 } else { 0.55 };
        let flash = |color: biome::Rgb, amount: f32| {
            biome::lerp_rgb(color, FLASH_COLOR, (self.flash * flicker * amount).min(1.0))
        };
        Lighting {
            sun: flash(sky.sun, 0.5),
            ambient: flash(sky.ambient, 0.6),
            fog: flash(sky.fog, 0.45),
            sun_direction: world::sun_direction_at(0.9, phase.elevation),
            sky_top: flash(sky.top, 0.6),
            sky_horizon: flash(sky.horizon, 0.6),
            daylight: phase.daylight,
            warmth: phase.warmth * (1.0 - cloud * 0.8),
            headlight,
        }
    }

    fn draw_hud(&mut self, distance: f32) {
        let rpm_for_hud = self.engine_rpm();
        if self.hide_hud {
            return;
        }
        let upcoming: Vec<PaceNote> = self
            .track
            .upcoming_notes(self.car.index, 6)
            .filter(|note| note.start > self.car.index)
            .filter(|note| {
                self.track
                    .notes
                    .iter()
                    .position(|n| n == *note)
                    .is_some_and(|position| position < self.called)
            })
            .copied()
            .collect();
        let labels: Vec<String> = (0..MENU_ROWS).map(|row| self.menu_label(row)).collect();
        let mut hud = Hud {
            overlay: &mut self.renderer.overlay,
            atlas: &self.atlas,
        };
        if self.notice.0 > 0.0 {
            let label = self.notice.1;
            if self.state == State::Title {
                hud.centered(NOTICE_Y.0, label, WHITE, Size::Small);
            } else {
                hud.centered(NOTICE_Y.1, label, WHITE, Size::Large);
            }
        }
        match self.state {
            State::Title => {
                hud.centered(28, "PSX RALLY", YELLOW, Size::Huge);
                hud.centered(68, &format!("STAGE {:05}", self.seed), WHITE, Size::Large);
                if self.best > 0.0 {
                    hud.centered(
                        88,
                        &format!("BEST {:.2} KM", self.best / 1000.0),
                        CYAN,
                        Size::Small,
                    );
                }
                if self.help {
                    hud.rect(24, 100, 272, 118, [16, 16, 24]);
                    hud.centered(106, "HELP", YELLOW, Size::Large);
                    for (index, line) in HELP_LINES.iter().enumerate() {
                        hud.centered(128 + index as i16 * 11, line, WHITE, Size::Small);
                    }
                    if (self.frame / 30).is_multiple_of(2) {
                        hud.centered(204, "PRESS START TO RETURN", CYAN, Size::Small);
                    }
                    return;
                }
                for (index, label) in labels.iter().enumerate() {
                    let y = MENU_Y + index as i16 * MENU_SPACING;
                    if index == self.menu_selection {
                        let blink = (self.frame / 20).is_multiple_of(2);
                        let text = if blink {
                            format!("> {label} <")
                        } else {
                            format!("  {label}  ")
                        };
                        hud.centered(y, &text, YELLOW, Size::Large);
                    } else if menu_row(index) == MenuRow::Car {
                        hud.centered(y, label, CYAN, Size::Large);
                    } else {
                        hud.centered(y, label, [90, 90, 90], Size::Large);
                    }
                }
                return;
            }
            State::Countdown(remaining) => {
                let number = remaining.ceil() as i32;
                let text = if number > 0 {
                    number.to_string()
                } else {
                    "GO!".to_string()
                };
                hud.centered(90, &text, YELLOW, Size::Huge);
            }
            State::TimeUp(_) => {
                hud.centered(62, "TIME UP", RED, Size::Huge);
                hud.centered(
                    104,
                    &format!("DISTANCE {:.2} KM", distance / 1000.0),
                    WHITE,
                    Size::Large,
                );
                hud.centered(
                    122,
                    &format!("BEST {:.2} KM", self.best / 1000.0),
                    CYAN,
                    Size::Large,
                );
                if (self.frame / 30).is_multiple_of(2) {
                    hud.centered(150, "PRESS START", WHITE, Size::Large);
                }
            }
            State::Finished(_) => {
                self.sprint.draw_card(&mut hud, self.seed);
                if (self.frame / 30).is_multiple_of(2) {
                    hud.shadowed_centered(FINISH_PROMPT_Y, "PRESS START", CYAN);
                }
                return;
            }
            State::Racing => {}
        }

        let low_time = self.time_left < 10.0 && (self.frame / 15).is_multiple_of(2);
        match self.mode {
            Mode::RaceTheClock => {
                hud.large(6, 3, "TIME", YELLOW);
                hud.large(
                    6,
                    19,
                    &format!("{:.1}", self.time_left),
                    if low_time { RED } else { WHITE },
                );
            }
            Mode::Sprint => {
                let time = if matches!(self.state, State::Finished(_)) {
                    self.sprint.time
                } else {
                    self.elapsed
                };
                hud.large(6, 3, "TIME", YELLOW);
                hud.large(6, 19, &race_time(time), WHITE);
            }
            Mode::EnjoyTheScenery => {
                let seconds = self.elapsed as u32;
                hud.large(6, 3, "DRIVE", YELLOW);
                hud.large(
                    6,
                    19,
                    &format!("{}:{:02}", seconds / 60, seconds % 60),
                    WHITE,
                );
            }
        }
        let right = SCREEN_WIDTH as i16 - 4;
        let (label, shown) = if self.mode == Mode::Sprint {
            ("TO GO", (self.sprint.finish - distance).max(0.0))
        } else {
            ("STAGE", distance)
        };
        hud.right_aligned(right, 3, label, YELLOW, Size::Large);
        hud.text(right - 14, 27, "KM", WHITE);
        hud.right_aligned(
            right - 15,
            19,
            &format!("{:.2}", shown / 1000.0),
            WHITE,
            Size::Large,
        );
        if self.mode == Mode::Sprint {
            self.sprint.draw_progress(&mut hud, distance);
        }

        let speed = self.car.speed();
        let gear = if speed < -0.5 {
            "R".to_string()
        } else {
            (self.gear + 1).to_string()
        };
        let rpm = rpm_for_hud;
        hud.tachometer(
            (SCREEN_WIDTH as i16 - 48, SCREEN_HEIGHT as i16 - 46),
            rpm,
            &gear,
            (speed.abs() * 3.6) as i32,
        );

        if let Some(note) = upcoming.first() {
            let to_go = Track::distance(note.start) - distance;
            hud.note(
                88,
                5,
                note,
                to_go,
                self.fresh_call > 0.0 && (self.frame / 4).is_multiple_of(2),
                false,
            );
            if let Some(next) = upcoming.get(1) {
                hud.note(94, 40, next, 0.0, false, true);
            }
        }

        let mut banner_y = SCREEN_HEIGHT as i16 - 34;
        if self.mode == Mode::Sprint {
            banner_y -= PROGRESS_CLEARANCE;
        }
        for banner in self.banners.iter().take(2) {
            hud.large(6, banner_y, &banner.title, banner.color);
            hud.text(8, banner_y + 18, &banner.subtitle, WHITE);
            banner_y -= 32;
        }

        if let Some((start, current)) = self.drag {
            hud.drag_indicator(start, current);
        }
        if self.show_stats {
            let text = format!(
                "{:2.0}FPS {:3.1}MS T{:.2} I{} D{:.0} V{:.0}",
                1000.0 / self.frame_ms.max(1.0),
                self.render_ms,
                self.clock,
                self.car.index,
                self.track
                    .terrain(self.car.x, self.car.z)
                    .road
                    .map(|road| road.distance)
                    .unwrap_or(-1.0),
                self.car.speed()
            );
            hud.text(6, 38, &text, GREEN);
            hud.text(6, 48, &self.pad_info, GREEN);
            let location = format!(
                "SEED {} AT {} X{:.0} Z{:.0} Y{:.0}",
                self.seed, self.car.index, self.car.x, self.car.z, self.car.y
            );
            hud.text(6, 228, &location, GREEN);
        }
    }
}

impl Game for Rally {
    fn display(&self) -> Display {
        Display {
            crt: self.crt,
            frame_limit: None,
        }
    }

    fn audio(&mut self, audio: &mut psxel_engine::Audio) {
        let distance = self.car.distance();
        let (a, b, t) = self.track.biomes.at(distance);
        let biome = if t < 0.5 { &BIOMES[a] } else { &BIOMES[b] };
        let conditions = self.conditions(distance);
        let racing = matches!(
            self.state,
            State::Racing | State::Countdown(_) | State::TimeUp(_) | State::Finished(_)
        );
        let jungle_weight = |biome: usize| f32::from(BIOMES[biome].ground == art::Ground::Jungle);
        let jungle = jungle_weight(a) * (1.0 - t) + jungle_weight(b) * t;
        let stream = self
            .track
            .nearest_water(self.car.x, self.car.z, STREAM_REACH)
            .map_or((0.0, 0.0), |(distance, x, z)| {
                let closeness = 1.0 - distance / STREAM_REACH;
                let (rx, rz) = self.car.right();
                let pan = ((x - self.car.x) * rx + (z - self.car.z) * rz) / distance.max(1.0);
                (closeness * closeness, pan.clamp(-1.0, 1.0) * 0.8)
            });
        let mix = sound::Mix {
            rpm: self.engine_rpm() * 1000.0,
            throttle: self.controls.throttle,
            speed: self.car.speed().abs(),
            slide: self.car.slide,
            handbrake: self.controls.handbrake,
            airborne: self.car.airborne,
            ground: Some(self.car.ground),
            surface: Some(sound::Surface::from_name(biome.surface)),
            weather: Some(biome.weather),
            precipitation: conditions.precipitation,
            storm: conditions.storm,
            gusts: conditions.wind,
            country_birds: conditions.birds,
            insects: conditions.insects,
            biomes: (a, b, t),
            clock: self.clock,
            rhythm: self.sustain,
            reverb: self.reverb(biome),
            engine_volume: if racing { 1.0 } else { 0.5 },
            blip: (self.blip / BLIP_HOLD).min(1.0),
            jungle,
            birds: jungle * daytime::phase(self.clock).daylight,
            stream,
            listener: self.listener,
            racing,
            countdown: match self.state {
                State::Countdown(remaining) if remaining > 0.0 => Some(remaining),
                _ => None,
            },
            fill: racing && self.landmark_ahead(),
        };
        self.sound.update(audio, &mix);
    }

    fn update(&mut self, input: &Input) {
        self.frame = self.frame.wrapping_add(1);
        self.update_gearbox();
        self.marks.record(
            &self.car,
            &self.track,
            self.car.marking(self.controls.handbrake),
        );
        if input.just_pressed(Key::F1) {
            self.show_stats = !self.show_stats;
        }
        if input.just_pressed(Key::F2) {
            self.renderer.fog_enabled = !self.renderer.fog_enabled;
        }
        if input.just_pressed(Key::Escape) && self.state != State::Title {
            self.restart(stage_seed());
            self.state = State::Title;
            return;
        }
        if input.just_pressed(Key::F5) || input.pad_pressed(psxel_engine::Gamepad::SELECT) {
            self.hide_hud = !self.hide_hud;
        }
        self.notice.0 = (self.notice.0 - DT).max(0.0);
        if input.just_pressed(Key::KeyM) {
            self.sound.mode = self.sound.mode.next();
            self.notice = (NOTICE, self.sound.mode.label());
        }
        if input.just_pressed(Key::KeyV) {
            self.crt = !self.crt;
            self.notice = (NOTICE, if self.crt { "CRT ON" } else { "CRT OFF" });
        }
        self.pad_info = input
            .gamepad
            .map(|pad| {
                format!(
                    "PAD {} {:+.1} {:+.1}",
                    if pad.standard { "STD" } else { "RAW" },
                    pad.axes[0],
                    pad.axes[1]
                )
            })
            .unwrap_or_default();
        if input.just_pressed(Key::KeyL) {
            self.headlight_override = Some(!self.headlights_on());
        }
        let clock_locked = self.mode == Mode::Sprint && self.state != State::Title;
        if input.just_pressed(Key::KeyT) && !clock_locked {
            self.clock = (self.clock + 0.125).rem_euclid(1.0);
        }
        if input.just_pressed(Key::F4) {
            self.autopilot = !self.autopilot;
        }
        if input.just_pressed(Key::F3) {
            let shift = (self.renderer.ot.shift() + 2) % 8;
            self.renderer.ot.set_shift(shift);
        }
        self.read_controls(input);
        let confirm = input.just_pressed(Key::Enter)
            || input.tapped
            || input.pad_pressed(psxel_engine::Gamepad::START)
            || input.pad_pressed(psxel_engine::Gamepad::A);
        match self.state {
            State::Title => {
                self.controls = self.autopilot_controls();
                self.controls.throttle = self.controls.throttle.min(0.55);
                self.car.update(self.controls, &mut self.track);
                self.recover_autopilot();
                let vertical = input.gamepad.map(|pad| pad.stick(1, 0.5)).unwrap_or(0.0);
                let up = input.just_pressed(Key::ArrowUp)
                    || input.just_pressed(Key::KeyW)
                    || input.pad_pressed(psxel_engine::Gamepad::UP)
                    || (vertical < 0.0 && !self.menu_latch);
                let down = input.just_pressed(Key::ArrowDown)
                    || input.just_pressed(Key::KeyS)
                    || input.pad_pressed(psxel_engine::Gamepad::DOWN)
                    || (vertical > 0.0 && !self.menu_latch);
                let horizontal = input.gamepad.map(|pad| pad.stick(0, 0.5)).unwrap_or(0.0);
                let mut cycle = 0i32;
                if input.just_pressed(Key::ArrowLeft)
                    || input.pad_pressed(psxel_engine::Gamepad::LEFT)
                    || (horizontal < 0.0 && !self.menu_latch)
                {
                    cycle = -1;
                }
                if input.just_pressed(Key::ArrowRight)
                    || input.pad_pressed(psxel_engine::Gamepad::RIGHT)
                    || (horizontal > 0.0 && !self.menu_latch)
                {
                    cycle = 1;
                }
                self.menu_latch = vertical != 0.0 || horizontal != 0.0;
                let mut start = false;
                if self.help {
                    if confirm {
                        self.help = false;
                        self.sound.trigger(sound::Effect::Call, 0.3, 1.5);
                    }
                } else {
                    if up || down {
                        let step = if up { MENU_ROWS - 1 } else { 1 };
                        self.menu_selection = (self.menu_selection + step) % MENU_ROWS;
                        self.sound.trigger(sound::Effect::Call, 0.3, 1.5);
                    }
                    let tapped = input.drag.filter(|_| input.tapped).map(|drag| {
                        let (x, y) = input.to_frame(drag.start, SCREEN_WIDTH as u32);
                        (x as i16, (y as i16 - MENU_Y + 4).div_euclid(MENU_SPACING))
                    });
                    if let Some((x, row)) = tapped {
                        if let Some(row) = usize::try_from(row).ok().filter(|&row| row < MENU_ROWS)
                        {
                            self.menu_selection = row;
                            let label = self.menu_label(row);
                            let half = hud::text_width(&format!("> {label} <"), Size::Large) / 2;
                            let centre = SCREEN_WIDTH as i16 / 2;
                            let inside = (x - centre).abs() <= half;
                            match menu_row(row) {
                                MenuRow::Mode(_) if inside => start = true,
                                MenuRow::Help => self.help = true,
                                _ if !inside => {
                                    self.adjust_menu(row, if x < centre { -1 } else { 1 })
                                }
                                _ => {}
                            }
                        }
                    } else {
                        if cycle != 0 {
                            self.adjust_menu(self.menu_selection, cycle);
                        }
                        if confirm {
                            match menu_row(self.menu_selection) {
                                MenuRow::Mode(_) => start = true,
                                MenuRow::Help => self.help = true,
                                MenuRow::Car => {}
                            }
                        }
                    }
                }
                if let (true, MenuRow::Mode(index)) = (start, menu_row(self.menu_selection)) {
                    self.mode = MODES[index].0;
                    self.restart(self.seed);
                    self.state = State::Countdown(3.0);
                    self.begin_sprint();
                    return;
                }
            }
            State::Countdown(before) => {
                let remaining = before - DT;
                for mark in [3, 2, 1, 0] {
                    if before >= mark as f32 && remaining < mark as f32 {
                        self.sound
                            .say(vec![codriver::countdown(mark)], COUNTDOWN_TIER);
                    }
                }
                self.controls.steer = 0.0;
                self.controls.throttle = 0.0;
                self.controls.handbrake = true;
                self.car.update(self.controls, &mut self.track);
                self.state = if remaining <= -0.4 {
                    State::Racing
                } else {
                    State::Countdown(remaining)
                };
            }
            State::Racing => {
                let tapped_reset = input.tapped
                    && input.drag.is_some_and(|drag| {
                        let (x, y) = input.to_frame(drag.start, SCREEN_WIDTH as u32);
                        x > SCREEN_WIDTH - 90 && y < 44
                    });
                if input.just_pressed(Key::KeyR)
                    || input.pad_pressed(psxel_engine::Gamepad::Y)
                    || tapped_reset
                    || self.car.upturned > UPTURNED_RESET
                {
                    self.car.reset_to_track(&self.track);
                    self.camera_heading = self.car.heading;
                    self.sprint.resets += 1;
                }
                self.race_update();
            }
            State::TimeUp(elapsed) => {
                self.controls = Controls {
                    throttle: if self.car.speed() > 0.5 { -1.0 } else { 0.0 },
                    steer: 0.0,
                    handbrake: false,
                };
                self.car.update(self.controls, &mut self.track);
                let elapsed = elapsed + DT;
                self.state = State::TimeUp(elapsed);
                if confirm && elapsed > 1.0 {
                    self.restart(stage_seed());
                    self.state = State::Title;
                    return;
                }
            }
            State::Finished(elapsed) => {
                self.controls = self.autopilot_controls();
                self.controls.throttle = self.controls.throttle.min(FINISH_THROTTLE);
                self.car.update(self.controls, &mut self.track);
                self.recover_autopilot();
                let elapsed = elapsed + DT;
                self.state = State::Finished(elapsed);
                if confirm && elapsed > FINISH_HOLD {
                    self.restart(self.seed);
                    self.state = State::Title;
                    return;
                }
            }
        }
        for banner in &mut self.banners {
            banner.timer -= DT;
        }
        self.banners.retain(|banner| banner.timer > 0.0);
        let distance = self.car.distance();
        let (a, b, t) = self.track.biomes.at(distance);
        let weather = if t < 0.5 {
            BIOMES[a].weather
        } else {
            BIOMES[b].weather
        };
        self.update_camera();
        self.world.update(DT);
        let conditions = self.conditions(distance);
        let intensity = conditions.precipitation;
        self.update_storm(conditions.thunder);
        let fast = self.state == State::Racing && self.car.speed() > SUSTAIN_SPEED;
        self.sustain = if fast {
            (self.sustain + DT / SUSTAIN_RISE).min(1.0)
        } else {
            (self.sustain - DT / SUSTAIN_FALL).max(0.0)
        };
        let shown = if self.state == State::Title && weather == Weather::Rain {
            Weather::Clear
        } else {
            weather
        };
        self.world.update_precipitation(
            DT,
            shown,
            intensity,
            conditions.storm,
            &self.camera,
            self.track.biomes.color(distance, |b| b.dust),
        );
        render::set_fog_scale(
            1.0 - STORM_FOG * conditions.storm
                - RAIN_FOG * conditions.precipitation
                - DUST_FOG * conditions.dust_storm,
        );
        livery::write_clut(
            &mut self.vram,
            &self.livery,
            self.controls.throttle < -0.1 || self.controls.handbrake,
        );
        if self.frame.is_multiple_of(2) {
            self.atlas
                .update_biome_cluts(&mut self.vram, &self.track.biomes, distance);
        }
        self.clock = (self.clock + DT / daytime::CYCLE_SECONDS).rem_euclid(1.0);
        let fog = self.lighting(distance).fog;
        self.atlas.update_fog_cluts(&mut self.vram, fog);
        self.art.sheet.update_fog(&mut self.vram, fog);
    }

    fn render(&mut self, framebuffer: &mut Framebuffer) {
        let started = web_time::Instant::now();
        if let Some(last) = self.last_render {
            let interval = (started - last).as_secs_f32() * 1000.0;
            self.frame_ms = self.frame_ms * 0.9 + interval * 0.1;
        }
        self.last_render = Some(started);
        let distance = self.car.distance();
        let section = self.track.biomes.section(distance);
        let into = distance - section as f32 * biome::SECTION_LENGTH;
        let first = if into < BLEND_HOLD && section > 0 {
            section - 1
        } else {
            section
        };
        self.art.blends.prepare(
            &mut self.vram,
            (
                self.track.biomes.biome_index(first),
                self.track.biomes.biome_index(first + 1),
            ),
        );
        let lighting = self.lighting(distance);
        self.renderer.begin(&self.camera, lighting.fog);
        let draw_index = self
            .track
            .locate(
                self.camera.x,
                self.camera.z,
                self.car.index.saturating_sub(3),
            )
            .0;
        self.world.draw(
            &mut self.renderer,
            &self.vram,
            &self.atlas,
            &self.art,
            &self.track,
            &self.camera,
            draw_index,
            lighting,
        );
        self.marks
            .draw(&mut self.renderer, &self.camera, lighting.fog);
        if let Some(beam) = lighting.headlight {
            let braking = self.controls.throttle < -0.1 || self.controls.handbrake;
            draw_lamps(
                &mut self.renderer,
                &self.atlas,
                &self.car,
                &self.camera,
                beam.strength,
                braking,
            );
        }
        self.mesh.draw(
            &mut self.renderer,
            &self.car,
            lighting.sun_direction,
            lighting.sun,
            lighting.ambient,
            world::fog_tint_from(self.livery.paint, lighting.fog),
        );
        let shadow_color = scale_rgb([255, 255, 255], 0.22);
        draw_shadow(
            &mut self.renderer,
            &self.car,
            &self.world,
            &self.track,
            shadow_color,
        );

        let (a, b, t) = self.track.biomes.at(distance);
        let weather = if t < 0.5 {
            BIOMES[a].weather
        } else {
            BIOMES[b].weather
        };
        let conditions = self.conditions(distance);
        let intensity = if weather == Weather::Dust {
            conditions.dust
        } else {
            conditions.precipitation
        };
        let sheltered = self
            .track
            .structure_at(self.camera.x, self.camera.z, 1.0)
            .is_some_and(|hit| hit.tunnel && self.camera.y < hit.height + track::TUNNEL_HEIGHT);
        let weather = if (self.state == State::Title && weather == Weather::Rain) || sheltered {
            Weather::Clear
        } else {
            weather
        };
        self.world
            .draw_precipitation(&mut self.renderer, weather, self.car.velocity, lighting.fog);
        self.world
            .draw_weather(&mut self.renderer.overlay, weather, intensity);
        self.draw_hud(distance);

        let buffer_y = (self.frame % 2) as i32 * SCREEN_HEIGHT;
        let env = DrawEnv::new(0, buffer_y, SCREEN_WIDTH, SCREEN_HEIGHT);
        let fog = lighting.fog;
        fill_rect(
            &mut self.vram,
            0,
            buffer_y as usize,
            SCREEN_WIDTH as usize,
            SCREEN_HEIGHT as usize,
            psxel_vram::bgr555(fog[0], fog[1], fog[2]),
        );
        draw_all(&mut self.vram, &env, self.renderer.ot.draw_order());
        draw_all(&mut self.vram, &env, &self.renderer.overlay);

        self.render_ms = self.render_ms * 0.9 + started.elapsed().as_secs_f32() * 100.0;
        let width = framebuffer.width.min(SCREEN_WIDTH as usize);
        for row in 0..framebuffer.height {
            let source = (buffer_y as usize + row) * psxel_vram::VRAM_WIDTH;
            framebuffer.pixels[row * framebuffer.width..row * framebuffer.width + width]
                .copy_from_slice(&self.vram.pixels[source..source + width]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lamps(
    renderer: &mut Renderer,
    atlas: &Atlas,
    car: &Car,
    camera: &render::Camera,
    strength: f32,
    braking: bool,
) {
    use psxel_math::{Mat3Fx12, Vec3i16, Vec3i32};
    use render::{units, Point, Surface};
    let puff = atlas.puff;
    let (fx, fz) = car.forward();
    let right = (camera.yaw.cos(), -camera.yaw.sin());
    let view = (camera.yaw.sin(), camera.yaw.cos());
    let rotation = car.rotation();
    let origin = car.origin();
    let fog_enabled = renderer.fog_enabled;
    renderer.fog_enabled = false;
    let glow = |renderer: &mut Renderer,
                forward: f32,
                side: f32,
                up: f32,
                size: f32,
                color: [u8; 3],
                bias: i32| {
        let facing = (fx * view.0 + fz * view.1) * forward.signum();
        if facing > 0.2 {
            return;
        }
        let offset = rotation.apply(Vec3i32::new(units(side), -units(up), units(forward)));
        renderer.set_object(
            Vec3i32::new(
                origin.x + offset.x,
                origin.y + offset.y,
                origin.z + offset.z,
            ),
            Mat3Fx12::IDENTITY,
        );
        let half = size * 0.5;
        let (dx, dz) = (units(right.0 * half) as i16, units(right.1 * half) as i16);
        let h = units(half) as i16;
        let (u0, v0, u1, v1) = (puff.u, puff.v, puff.u + 15, puff.v + 15);
        let points = [
            Point::new(Vec3i16::new(-dx, -h, -dz), color, (u0, v0)),
            Point::new(Vec3i16::new(dx, -h, dz), color, (u1, v0)),
            Point::new(Vec3i16::new(-dx, h, -dz), color, (u0, v1)),
            Point::new(Vec3i16::new(dx, h, dz), color, (u1, v1)),
        ];
        renderer.polygon(
            &points,
            Surface::textured(puff.texture).blended(psxel_prim::BlendMode::Add),
            bias,
            0,
        );
    };
    let white = render_scale([255, 240, 200], strength);
    for side in [-0.27f32, 0.27] {
        glow(renderer, 1.92, side, 0.48, 0.5, white, -430);
    }
    for side in [-0.31f32, 0.31] {
        glow(renderer, 1.97, side, 0.22, 0.5, white, -430);
    }
    for side in [-0.48f32, 0.48] {
        glow(renderer, 1.8, side, 0.53, 0.45, white, -430);
    }
    let tail = if braking {
        [255, 40, 30]
    } else {
        [150, 20, 15]
    };
    for side in [-0.51f32, 0.51] {
        glow(
            renderer,
            -2.2,
            side,
            0.55,
            if braking { 0.45 } else { 0.28 },
            render_scale(tail, strength.max(0.4)),
            -470,
        );
    }
    renderer.fog_enabled = fog_enabled;
}

fn render_scale(color: [u8; 3], amount: f32) -> [u8; 3] {
    color.map(|c| (c as f32 * amount.clamp(0.0, 1.0)) as u8)
}

fn draw_shadow(renderer: &mut Renderer, car: &Car, world: &World, track: &Track, color: [u8; 3]) {
    use psxel_math::{Mat3Fx12, Vec3i16};
    use render::{world_to_psx, Point, Surface};
    let (fx, fz) = car.forward();
    let (rx, rz) = car.right();
    let corner = |forward: f32, side: f32| {
        let x = car.x + fx * forward + rx * side;
        let z = car.z + fz * forward + rz * side;
        (
            x,
            match track.structure_at(x, z, 0.5) {
                Some(_) => track.surface(x, z, car.y + 0.5).0,
                None => world
                    .landscape
                    .height_at(track, x, z)
                    .max(track.terrain(x, z).height),
            } + 0.06,
            z,
        )
    };
    let origin = world_to_psx(car.x, car.y, car.z);
    renderer.set_object(origin, Mat3Fx12::IDENTITY);
    let corners = [
        corner(2.3, -1.05),
        corner(2.3, 1.05),
        corner(-2.3, -1.05),
        corner(-2.3, 1.05),
    ];
    let points: Vec<Point> = corners
        .iter()
        .map(|&(x, y, z)| {
            let position = world_to_psx(x, y, z);
            Point::new(
                Vec3i16::new(
                    (position.x - origin.x) as i16,
                    (position.y - origin.y) as i16,
                    (position.z - origin.z) as i16,
                ),
                color,
                (0, 0),
            )
        })
        .collect();
    let fog_enabled = renderer.fog_enabled;
    renderer.fog_enabled = false;
    renderer.polygon(
        &points,
        Surface::flat().blended(psxel_prim::BlendMode::Subtract),
        -360,
        1,
    );
    renderer.fog_enabled = fog_enabled;
}

fn main() {
    psxel_engine::run("PSX Rally", Rally::new(stage_seed()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_camera_moves_smoothly() {
        let input = Input::default();
        let mut rally = Rally::new(89022);
        rally.track.ensure(700);
        let tunnel = rally.track.tunnels[0];
        let sample = rally.track.sample(tunnel.start - 20);
        rally.car.x = sample.x;
        rally.car.z = sample.z;
        rally.car.reset_to_track(&rally.track);
        rally.camera_heading = rally.car.heading;
        rally.mode = Mode::EnjoyTheScenery;
        rally.state = State::Racing;
        rally.autopilot = true;
        let mut previous: Option<(f32, f32, f32)> = None;
        let mut worst = 0.0f32;
        while rally.car.index < tunnel.end + 20 && rally.frame < 60 * 60 {
            rally.update(&input);
            let camera = (rally.camera.x, rally.camera.y, rally.camera.z);
            if let Some(last) = previous {
                let step = ((camera.0 - last.0).powi(2)
                    + (camera.1 - last.1).powi(2)
                    + (camera.2 - last.2).powi(2))
                .sqrt();
                worst = worst.max(step);
            }
            previous = Some(camera);
        }
        assert!(rally.car.index >= tunnel.end + 20);
        assert!(worst < 1.5, "camera jumped {worst}");
    }

    #[test]
    fn tunnel_camera_stays_in_the_bore() {
        let mut checked = 0;
        for seed in [89022u64, 1, 2, 3, 4, 5] {
            let mut rally = Rally::new(seed);
            rally.track.ensure(3000);
            rally.state = State::Racing;
            let tunnels: Vec<_> = rally.track.tunnels.clone();
            for tunnel in tunnels {
                for index in (tunnel.start + 3..tunnel.end).step_by(4) {
                    let sample = rally.track.sample(index);
                    rally.car.x = sample.x;
                    rally.car.z = sample.z;
                    rally.car.y = sample.y + 0.3;
                    rally.car.heading = sample.heading;
                    rally.car.velocity = (0.0, 0.0);
                    rally.car.index = index;
                    rally.car.update(Controls::default(), &mut rally.track);
                    rally.camera_heading = rally.car.heading + 0.9;
                    rally.update_camera();
                    let camera = rally.camera;
                    let (at, _, lateral) = rally.track.locate(camera.x, camera.z, index);
                    let road = rally.track.sample(at);
                    assert!(
                        lateral.abs() < rally.track.half_width(at),
                        "seed {seed} index {index}: lateral {lateral}"
                    );
                    assert!(
                        camera.y < road.y + track::TUNNEL_HEIGHT,
                        "seed {seed} index {index}: height {}",
                        camera.y - road.y
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 20, "{checked}");
    }

    #[test]
    fn tunnel_portals_stop_the_car() {
        for seed in [89022u64, 2] {
            let mut track = Track::new(seed);
            track.ensure(3000);
            let tunnels: Vec<_> = track.tunnels.clone();
            for tunnel in tunnels.iter().take(3) {
                for (back, offset, angle, speed) in [
                    (4, 1.5, 0.0, 18.0),
                    (1, 0.0, 0.8, 10.0),
                    (2, 1.0, -0.2, 10.0),
                ] {
                    for side in [-1.0f32, 1.0] {
                        let index = tunnel.start - back;
                        let sample = track.sample(index);
                        let mut car = Car::new(&track);
                        let lateral = if offset > 0.0 {
                            side * (track.half_width(tunnel.start) + offset)
                        } else {
                            0.0
                        };
                        let (x, z) = sample.offset(lateral);
                        car.x = x;
                        car.z = z;
                        car.y = track.surface(x, z, sample.y + 2.0).0;
                        car.index = index;
                        car.heading = sample.heading + side * angle;
                        let (fx, fz) = car.forward();
                        car.velocity = (fx * speed, fz * speed);
                        let mut worst = 0.0f32;
                        for _ in 0..60 {
                            car.update(
                                Controls {
                                    throttle: 1.0,
                                    steer: 0.0,
                                    handbrake: false,
                                },
                                &mut track,
                            );
                            worst = worst.max(car.y - track.sample(car.index).y);
                        }
                        assert!(
                            worst < 1.5,
                            "seed {seed} tunnel {} side {side} angle {angle}: {worst}",
                            tunnel.start
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn tunnel_walls_do_not_launch_the_car() {
        let mut checked = 0;
        for seed in [89022u64, 1, 2, 3, 4, 5] {
            let mut track = Track::new(seed);
            track.ensure(3000);
            let tunnels: Vec<_> = track.tunnels.clone();
            for tunnel in tunnels {
                for index in (tunnel.start + 3..tunnel.end.saturating_sub(6)).step_by(5) {
                    for side in [-1.0f32, 1.0] {
                        for angle in [0.3f32, 0.7, 1.2] {
                            let sample = track.sample(index);
                            let mut car = Car::new(&track);
                            car.x = sample.x;
                            car.z = sample.z;
                            car.y = sample.y;
                            car.index = index;
                            car.heading = sample.heading + side * angle;
                            let (fx, fz) = car.forward();
                            car.velocity = (fx * 18.0, fz * 18.0);
                            for _ in 0..90 {
                                car.update(
                                    Controls {
                                        throttle: 1.0,
                                        steer: 0.0,
                                        handbrake: false,
                                    },
                                    &mut track,
                                );
                                let road = track.sample(car.index);
                                assert!(
                                    car.y - road.y < 1.0,
                                    "seed {seed} index {index} side {side} angle {angle}: {}",
                                    car.y - road.y
                                );
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 20, "{checked}");
    }

    fn gallery_camera_jerk(seed: u64) -> f32 {
        let mut rally = Rally::new(seed);
        rally.track.ensure(3000);
        let tunnel = *rally
            .track
            .tunnels
            .iter()
            .find(|tunnel| matches!(tunnel.style, track::TunnelStyle::Gallery(_)))
            .unwrap();
        let sample = rally.track.sample(tunnel.start - 12);
        rally.car.x = sample.x;
        rally.car.z = sample.z;
        rally.car.y = sample.y;
        rally.car.index = tunnel.start - 12;
        rally.car.heading = sample.heading;
        rally.camera_heading = sample.heading;
        rally.state = State::Racing;
        let mut previous: Option<(f32, f32, f32)> = None;
        let mut step: Option<(f32, f32, f32)> = None;
        let mut worst = 0.0f32;
        let mut frame = 0;
        while rally.car.index < tunnel.end + 8 && frame < 60 * 30 {
            let mut controls = rally.autopilot_controls();
            controls.steer = (controls.steer + (frame as f32 * 0.1).sin() * 0.6).clamp(-1.0, 1.0);
            controls.throttle = controls.throttle.min(0.6);
            rally.car.update(controls, &mut rally.track);
            rally.update_camera();
            let camera = (
                rally.camera.x - rally.car.x,
                rally.camera.y - rally.car.y,
                rally.camera.z - rally.car.z,
            );
            if let Some(last) = previous {
                let now = (camera.0 - last.0, camera.1 - last.1, camera.2 - last.2);
                if let Some(before) = step {
                    let change: (f32, f32, f32) =
                        (now.0 - before.0, now.1 - before.1, now.2 - before.2);
                    let size = (change.0.powi(2) + change.1.powi(2) + change.2.powi(2)).sqrt();
                    worst = worst.max(size);
                }
                step = Some(now);
            }
            previous = Some(camera);
            frame += 1;
        }
        assert!(
            rally.car.index >= tunnel.end + 8,
            "stuck at {}",
            rally.car.index
        );
        worst
    }

    #[test]
    fn gallery_camera_follows_a_weaving_car_smoothly() {
        for seed in [89022u64, 2] {
            let worst = gallery_camera_jerk(seed);
            assert!(worst < 0.3, "seed {seed}: camera jerked {worst}");
        }
    }

    #[test]
    fn tunnel_camera_ignores_cars_below_galleries() {
        let mut checked = 0;
        for seed in [89022u64, 1, 2, 3, 4, 5] {
            let mut rally = Rally::new(seed);
            rally.track.ensure(3000);
            rally.state = State::Racing;
            let tunnels: Vec<_> = rally.track.tunnels.clone();
            for tunnel in tunnels {
                let track::TunnelStyle::Gallery(open) = tunnel.style else {
                    continue;
                };
                for index in (tunnel.start..tunnel.end).step_by(3) {
                    let sample = rally.track.sample(index);
                    let lateral = open * (rally.track.half_width(index) + 8.0);
                    let (x, z) = sample.offset(lateral);
                    let ground = rally.track.surface(x, z, sample.y - 3.0).0;
                    if ground > sample.y - 4.0 {
                        continue;
                    }
                    rally.car.x = x;
                    rally.car.z = z;
                    rally.car.y = ground;
                    rally.car.index = index;
                    rally.car.along = 0.0;
                    rally.car.lateral = lateral;
                    rally.car.heading = sample.heading;
                    rally.camera_heading = sample.heading;
                    rally.update_camera();
                    let camera = rally.camera;
                    let (at, _, camera_lateral) = rally.track.locate(camera.x, camera.z, index);
                    let road = rally.track.sample(at);
                    let in_bore = camera_lateral.abs() < rally.track.half_width(at) + 1.0
                        && camera.y > road.y - 1.0;
                    assert!(!in_bore, "seed {seed} index {index}: camera in the gallery");
                    checked += 1;
                }
            }
        }
        assert!(checked > 5, "{checked}");
    }

    #[test]
    fn attract_mode_drives_through_tunnels() {
        let input = Input::default();
        let mut rally = Rally::new(89022);
        rally.track.ensure(700);
        let tunnel = rally.track.tunnels[0];
        let sample = rally.track.sample(tunnel.start - 16);
        rally.car.x = sample.x;
        rally.car.z = sample.z;
        rally.car.reset_to_track(&rally.track);
        let mut last = rally.car.index;
        for _ in 0..60 * 40 {
            rally.update(&input);
            assert!(rally.car.index + 5 >= last, "reset back from {last}");
            last = rally.car.index;
        }
        assert!(
            rally.car.index > tunnel.end + 20,
            "{} {}",
            rally.car.index,
            tunnel.end
        );
    }

    #[test]
    fn sprint_fences_stop_the_car() {
        let mut rally = Rally::new(2527);
        rally.track.ensure(3400);
        let gate = 3000 + 2;
        let sample = rally.track.sample(gate + 4);
        rally.car.x = sample.x;
        rally.car.z = sample.z;
        rally.car.reset_to_track(&rally.track);
        rally.mode = Mode::Sprint;
        rally.begin_sprint();
        rally.world.sprint = Some((3000, 4000));
        let (rx, rz) = sample.right();
        rally.car.heading = rx.atan2(rz);
        rally.car.velocity = (rx * 15.0, rz * 15.0);
        rally.state = State::Racing;
        rally.controls = Controls::default();
        let fence = rally.track.shoulder(gate + 4) + 1.2;
        for _ in 0..90 {
            rally.race_update();
        }
        let (dx, dz) = (rally.car.x - sample.x, rally.car.z - sample.z);
        let lateral = dx * rx + dz * rz;
        assert!(lateral < fence + 0.5, "{lateral} {fence}");
    }

    #[test]
    fn autopilot_recovers_after_a_rough_finish() {
        let input = Input::default();
        for seed in [1u64, 4] {
            let mut rally = Rally::new(seed);
            rally.track.ensure(4600);
            let sample = rally.track.sample(4000);
            let (rx, rz) = sample.right();
            rally.car.x = sample.x + rx * 8.0;
            rally.car.z = sample.z + rz * 8.0;
            rally.car.reset_to_track(&rally.track);
            rally.car.x = sample.x + rx * 8.0;
            rally.car.z = sample.z + rz * 8.0;
            rally.car.y = rally.track.terrain(rally.car.x, rally.car.z).height;
            rally.car.heading = sample.heading + 0.8;
            rally.car.velocity = (
                rally.car.heading.sin() * 30.0,
                rally.car.heading.cos() * 30.0,
            );
            rally.mode = Mode::Sprint;
            rally.state = State::Finished(0.0);
            let start = rally.car.index;
            for _ in 0..60 * 60 {
                rally.update(&input);
            }
            assert!(rally.car.index > start + 300, "seed {seed}");
            assert!(!rally.car.overturned(), "seed {seed}");
        }
    }

    #[test]
    fn sprint_times_splits_and_finish() {
        let input = Input::default();
        let mut rally = Rally::new(7);
        rally.mode = Mode::Sprint;
        rally.begin_sprint();
        rally.sprint.finish = rally.sprint.start + 400.0;
        rally.state = State::Racing;
        rally.autopilot = true;
        for _ in 0..60 * 120 {
            rally.update(&input);
            if matches!(rally.state, State::Finished(_)) {
                break;
            }
        }
        assert!(matches!(rally.state, State::Finished(_)));
        assert_eq!(rally.sprint.splits.len(), SPLITS - 1);
        assert!(rally.sprint.splits.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(rally.sprint.time > *rally.sprint.splits.last().unwrap());
        assert!(rally.sprint.time <= rally.elapsed && rally.sprint.time > rally.elapsed - DT);
        assert!(rally.sprint.finish_called);
        assert_eq!(race_time(83.456), "1:23.46");
        assert_eq!(time_delta(-1.5), "-1.50");
    }

    #[test]
    fn menu_rows_cover_modes_car_and_help() {
        assert_eq!(menu_row(0), MenuRow::Mode(0));
        assert_eq!(menu_row(MODES.len()), MenuRow::Car);
        assert_eq!(menu_row(MODES.len() + 1), MenuRow::Help);
        let mut rally = Rally::new(3);
        let sprint = MODES
            .iter()
            .position(|(mode, _)| *mode == Mode::Sprint)
            .unwrap();
        assert_eq!(rally.menu_label(sprint), "SPRINT 5 KM");
        let input = Input::default();
        let spawn = rally.car.index;
        for _ in 0..600 {
            rally.update(&input);
        }
        assert!(rally.car.index > spawn + 20);
        assert_eq!(rally.menu_label(sprint), "SPRINT 5 KM");
    }

    #[test]
    fn walls_stop_the_car() {
        let mut track = Track::new(8);
        track.ensure(800);
        let (index, side) = (40..700)
            .flat_map(|index| [(index, -1.0f32), (index, 1.0)])
            .find(|&(index, side)| {
                (index - 3..=index + 3).all(|near| track.wall(near, side).is_some())
            })
            .unwrap();
        let wall = track.wall(index, side).unwrap();
        let sample = track.sample(index);
        let mut car = Car::new(&track);
        car.x = sample.x;
        car.z = sample.z;
        car.y = sample.y;
        car.index = index;
        car.heading = sample.heading + side * std::f32::consts::FRAC_PI_2;
        let (rx, rz) = sample.right();
        car.velocity = (rx * side * 15.0, rz * side * 15.0);
        let controls = Controls {
            throttle: 1.0,
            steer: 0.0,
            handbrake: false,
        };
        for _ in 0..90 {
            car.update(controls, &mut track);
        }
        let (_, _, lateral) = track.locate(car.x, car.z, index);
        assert!(lateral * side < wall.abs(), "{lateral} {wall}");
    }

    #[test]
    fn scattered_trees_are_solid() {
        let mut track = Track::new(2);
        track.ensure(1200);
        let landscape = crate::landscape::Landscape::default();
        let (tx, tz, radius, index) = (200..1100)
            .step_by(5)
            .find_map(|index| {
                let sample = track.sample(index);
                let (x, z) = sample.offset(track.shoulder(index) + 12.0);
                landscape
                    .solid_near(&track, x, z, 6.0)
                    .into_iter()
                    .find(|&(_, _, radius)| radius < 0.8)
                    .map(|(sx, sz, radius)| (sx, sz, radius, index))
            })
            .expect("a tree near the road");
        let mut car = Car::new(&track);
        let (start_x, start_z) = (tx - 12.0, tz);
        car.x = start_x;
        car.z = start_z;
        car.index = index;
        car.y = track.terrain(start_x, start_z).height;
        car.heading = std::f32::consts::FRAC_PI_2;
        car.velocity = (car.forward().0 * 16.0, car.forward().1 * 16.0);
        let controls = Controls {
            throttle: 1.0,
            steer: 0.0,
            handbrake: false,
        };
        let mut closest = f32::MAX;
        for _ in 0..90 {
            car.update(controls, &mut track);
            let solids = landscape.solid_near(&track, car.x, car.z, 4.0);
            car.collide_with_solids(&solids);
            closest = closest.min((car.x - tx).hypot(car.z - tz));
        }
        assert!(car.x < tx, "drove through the tree: {} vs {tx}", car.x);
        assert!(closest >= radius, "{closest} {radius}");
    }

    #[test]
    fn tree_corridors_are_solid() {
        let mut track = Track::new(3);
        track.ensure(3000);
        let index = (40..2900)
            .find(|&index| (index - 3..=index + 3).all(|near| track.treeline(near, 1.0).is_some()))
            .unwrap();
        for side in [-1.0f32, 1.0] {
            let wall = track.treeline(index, side).unwrap();
            let sample = track.sample(index);
            let mut car = Car::new(&track);
            car.x = sample.x;
            car.z = sample.z;
            car.y = sample.y;
            car.index = index;
            car.heading = sample.heading + side * std::f32::consts::FRAC_PI_2;
            let (rx, rz) = sample.right();
            car.velocity = (rx * side * 25.0, rz * side * 25.0);
            let controls = Controls {
                throttle: 1.0,
                steer: 0.0,
                handbrake: false,
            };
            for _ in 0..120 {
                car.update(controls, &mut track);
            }
            let (_, _, lateral) = track.locate(car.x, car.z, index);
            assert!(
                lateral * side <= wall.abs() - track::TREELINE_STANDOFF,
                "{side} {lateral} {wall}"
            );
        }
        let start = (40..2900)
            .find(|&index| track.treeline(index, 1.0).is_some())
            .unwrap();
        let approach = track.sample(start - 4);
        let lateral = track.treeline(start, 1.0).unwrap() + 4.0;
        let (x, z) = approach.offset(lateral);
        let mut car = Car::new(&track);
        car.x = x;
        car.z = z;
        car.y = track.terrain(x, z).height;
        car.index = start - 4;
        car.heading = approach.heading;
        let (fx, fz) = approach.forward();
        car.velocity = (fx * 20.0, fz * 20.0);
        let controls = Controls {
            throttle: 1.0,
            steer: 0.0,
            handbrake: false,
        };
        for _ in 0..120 {
            car.update(controls, &mut track);
            let (index, _, lateral) = track.locate(car.x, car.z, car.index);
            assert!(
                !track.in_forest(index, lateral),
                "entered forest at {index} {lateral}"
            );
        }
    }

    #[test]
    fn car_drives_out_of_stream() {
        let mut track = Track::new(8);
        track.ensure(3000);
        let ford = track
            .fords
            .iter()
            .find(|ford| ford.path.len() > ford.crossing + 6)
            .unwrap()
            .clone();
        let mut car = Car::new(&track);
        let point = ford.path[ford.crossing + 4];
        let next = ford.path[ford.crossing + 5];
        let (x, z) = (point.x, point.z);
        car.x = x;
        car.z = z;
        car.y = track.terrain(x, z).height;
        car.heading = (next.x - x).atan2(next.z - z);
        car.index = track.terrain(x, z).road.unwrap().index;
        let controls = Controls {
            throttle: 1.0,
            steer: 0.0,
            handbrake: false,
        };
        let mut deepest = 0.0f32;
        for _ in 0..180 {
            car.update(controls, &mut track);
            deepest = deepest.max(car.water_depth);
        }
        assert!(deepest > 0.2, "{deepest}");
        assert!(car.speed() > 6.0, "{}", car.speed());
    }

    #[test]
    fn autopilot_soak_keeps_car_and_camera_sane() {
        let input = Input::default();
        let mut framebuffer = Framebuffer {
            width: SCREEN_WIDTH as usize,
            height: SCREEN_HEIGHT as usize,
            pixels: vec![0; (SCREEN_WIDTH * SCREEN_HEIGHT) as usize],
        };
        let mut failures = Vec::new();
        for seed in 0..10u64 {
            let mut rally = Rally::new(seed);
            rally.mode = Mode::EnjoyTheScenery;
            rally.state = State::Racing;
            rally.autopilot = true;
            for tick in 0..3600 {
                rally.update(&input);
                if tick % 600 == 0 {
                    rally.render(&mut framebuffer);
                }
                let car = &rally.car;
                let index = car.index;
                let ground = rally.track.surface(car.x, car.z, car.y + 0.5).0;
                let camera = rally.camera;
                let camera_ground = rally.track.surface(camera.x, camera.z, camera.y).0;
                let problem = if car.y < ground - 1.0 {
                    Some(format!("car below ground by {:.1}", ground - car.y))
                } else if camera.y < camera_ground + 0.3 {
                    Some(format!(
                        "camera in ground ({:.1} vs {:.1})",
                        camera.y, camera_ground
                    ))
                } else {
                    None
                };
                if let Some(problem) = problem {
                    failures.push(format!(
                        "seed {seed} tick {tick} index {index} {:?}: {problem}",
                        rally.track.character(index)
                    ));
                    break;
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn chase_camera_stays_inside_tree_corridors() {
        let mut rally = Rally::new(3);
        rally.track.ensure(3000);
        let index = (40..2900)
            .find(|&index| {
                (index - 3..=index + 3).all(|near| rally.track.treeline(near, 1.0).is_some())
            })
            .unwrap();
        let sample = rally.track.sample(index);
        let wall = rally.track.treeline(index, 1.0).unwrap();
        rally.car.x = sample.x;
        rally.car.z = sample.z;
        rally.car.reset_to_track(&rally.track);
        let (x, z) = sample.offset(wall - track::TREELINE_STANDOFF);
        rally.car.x = x;
        rally.car.z = z;
        rally.car.heading = sample.heading - std::f32::consts::FRAC_PI_2;
        rally.camera_heading = rally.car.heading;
        rally.mode = Mode::EnjoyTheScenery;
        rally.state = State::Racing;
        let input = Input::default();
        for _ in 0..30 {
            rally.update(&input);
            let (near, _, lateral) =
                rally
                    .track
                    .locate(rally.camera.x, rally.camera.z, rally.car.index);
            if let Some(wall) = rally.track.treeline(near, lateral.signum()) {
                assert!(lateral.abs() < wall.abs(), "{lateral} {wall}");
            }
        }
    }
}
