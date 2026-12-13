use std::cell::RefCell;
use std::collections::HashMap;

use crate::biome::BiomeSchedule;
use crate::rng::{smooth, value_noise, value_noise_2d, Rng};

mod forest;
mod pieces;
mod water;

pub use pieces::{Piece, PieceKind};
use water::*;
pub use water::{Fall, Humpback, Lake, Stream, StreamPoint, WaterPoint};

pub const SAMPLE: f32 = 4.0;
pub const ROAD_HALF: f32 = 4.5;
pub const SHOULDER: f32 = 6.5;
pub const BOUNDARY: f32 = 12.5;
pub const CHECKPOINT_SPACING: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

impl Direction {
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Left => "LEFT",
            Self::Right => "RIGHT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Turn { direction: Direction, severity: u8 },
    Crest,
    Jump,
    Ford,
    Bridge,
    Tunnel,
    Ice,
    Gap,
    Yumps(u8),
    Dam,
    Arch,
    Humpback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaceNote {
    pub start: usize,
    pub end: usize,
    pub kind: NoteKind,
    pub long: bool,
    pub tightens: bool,
    pub into: bool,
}

impl PaceNote {
    pub fn caution(&self) -> bool {
        matches!(
            self.kind,
            NoteKind::Jump
                | NoteKind::Gap
                | NoteKind::Yumps(_)
                | NoteKind::Ford
                | NoteKind::Ice
                | NoteKind::Humpback
                | NoteKind::Turn {
                    severity: 0..=1,
                    ..
                }
        )
    }

    pub fn modifiers(&self) -> String {
        let mut words = Vec::new();
        if self.long {
            words.push("LONG");
        }
        if self.tightens {
            words.push("TIGHTENS");
        }
        if self.into {
            words.push("INTO");
        }
        words.join(" ")
    }

    pub fn call(&self) -> String {
        let mut words: Vec<String> = Vec::new();
        match self.kind {
            NoteKind::Turn {
                direction,
                severity: 0,
            } => {
                words.push("HAIRPIN".into());
                words.push(direction.word().into());
            }
            NoteKind::Turn {
                direction,
                severity,
            } => {
                words.push(direction.word().into());
                words.push(severity.to_string());
            }
            NoteKind::Crest => words.push("OVER CREST".into()),
            NoteKind::Jump => words.push("JUMP!".into()),
            NoteKind::Ford => words.push("WATER SPLASH".into()),
            NoteKind::Bridge => words.push("OVER BRIDGE".into()),
            NoteKind::Tunnel => words.push("TUNNEL".into()),
            NoteKind::Ice => words.push("ICE!".into()),
            NoteKind::Gap => words.push("CANYON JUMP!".into()),
            NoteKind::Yumps(count) => words.push(format!("{count} JUMPS!")),
            NoteKind::Dam => words.push("OVER DAM".into()),
            NoteKind::Arch => words.push("UNDER ARCH".into()),
            NoteKind::Humpback => words.push("HUMP BRIDGE!".into()),
        }
        words.join(" ")
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub heading: f32,
    pub curvature: f32,
    pub clearance: [f32; 2],
    pub fold: [f32; 2],
    pub deck: bool,
    pub tunnel: bool,
    pub gap: bool,
    pub smooth: bool,
    pub gallery: bool,
}

impl Sample {
    pub fn forward(&self) -> (f32, f32) {
        (self.heading.sin(), self.heading.cos())
    }

    pub fn right(&self) -> (f32, f32) {
        (self.heading.cos(), -self.heading.sin())
    }

    pub fn clearance(&self, lateral: f32) -> f32 {
        self.clearance[usize::from(lateral > 0.0)]
    }

    pub fn fold(&self, lateral: f32) -> f32 {
        self.fold[usize::from(lateral > 0.0)]
    }

    pub fn sink(&self, lateral: f32) -> f32 {
        let beyond = lateral.abs() - self.clearance(lateral);
        if beyond > 0.0 {
            -(beyond * 1.2).min(45.0)
        } else {
            0.0
        }
    }

    pub fn offset(&self, lateral: f32) -> (f32, f32) {
        let (rx, rz) = self.right();
        (self.x + rx * lateral, self.z + rz * lateral)
    }
}

struct Bump {
    center: f32,
    height: f32,
    width: f32,
    flat: f32,
    tail: f32,
}

struct Calm {
    start: f32,
    end: f32,
    from: f32,
    to: f32,
}

impl Calm {
    fn apply(&self, hills: f32, distance: f32) -> f32 {
        let inside = ((distance - self.start).min(self.end - distance) / CALM_EASE).clamp(0.0, 1.0);
        let weight = inside * inside * (3.0 - 2.0 * inside);
        let level = self.from
            + (self.to - self.from)
                * ((distance - self.start) / (self.end - self.start)).clamp(0.0, 1.0);
        hills + (level - hills) * weight
    }
}

struct Rise {
    start: f32,
    top: f32,
    fall: f32,
    end: f32,
    height: f32,
}

impl Rise {
    fn height_at(&self, distance: f32) -> f32 {
        let ramp = |x: f32| {
            let half = RISE_BLEND * 0.5;
            if x <= -half {
                0.0
            } else if x >= half {
                x
            } else {
                (x + half).powi(2) / (2.0 * RISE_BLEND)
            }
        };
        let climb = self.height / (self.top - self.start);
        let descent = self.height / (self.end - self.fall);
        climb * (ramp(distance - self.start) - ramp(distance - self.top))
            - descent * (ramp(distance - self.fall) - ramp(distance - self.end))
    }
}

#[derive(Clone, Copy)]
struct Pen {
    x: f32,
    z: f32,
    heading: f32,
    curvature: f32,
}

impl Pen {
    fn step(&mut self, target_curvature: f32) {
        self.curvature += (target_curvature - self.curvature).clamp(-0.018, 0.018);
        let next = self.heading + self.curvature * SAMPLE;
        let middle = (self.heading + next) * 0.5;
        self.x += middle.sin() * SAMPLE;
        self.z += middle.cos() * SAMPLE;
        self.heading = next;
    }

    fn settling_turn(&self) -> f32 {
        let mut curvature = self.curvature;
        let mut turn = 0.0;
        while curvature.abs() > 1e-4 {
            curvature -= curvature.clamp(-0.018, 0.018);
            turn += curvature * SAMPLE;
        }
        turn
    }
}

#[derive(Default)]
struct Plan {
    targets: Vec<f32>,
    points: Vec<(f32, f32)>,
    turns: Vec<(usize, usize, Direction, u8)>,
}

impl Plan {
    fn push(&mut self, pen: &mut Pen, target: f32) {
        pen.step(target);
        self.targets.push(target);
        self.points.push((pen.x, pen.z));
    }

    fn turn(
        &mut self,
        pen: &mut Pen,
        heading: f32,
        direction: Direction,
        radius: f32,
        severity: u8,
    ) {
        let sign = direction.sign();
        let first = self.targets.len();
        for _ in 0..64 {
            let remaining = wrap_angle(heading - pen.heading) * sign;
            let settling = pen.settling_turn() * sign;
            if remaining - settling <= sign / radius * SAMPLE * 0.5 {
                break;
            }
            self.push(pen, sign / radius);
        }
        self.turns
            .push((first, self.targets.len(), direction, severity));
    }

    fn hold(&mut self, pen: &mut Pen, heading: f32, count: usize) {
        for _ in 0..count {
            let target = (wrap_angle(heading - pen.heading) / (SAMPLE * 2.0)).clamp(-0.03, 0.03);
            self.push(pen, target);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Puddle {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub heading: f32,
    pub radius: f32,
    pub frozen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    pub old: usize,
    pub center: f32,
    pub end: f32,
    pub old_upper: bool,
}

pub struct StructureHit {
    pub height: f32,
    pub road: RoadPoint,
    pub tunnel: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Ravine {
    pub x: f32,
    pub z: f32,
    pub line: (f32, f32),
    pub road_y: f32,
    pub depth: f32,
    pub half_top: f32,
    pub half_bed: f32,
    pub jump: bool,
    pub index: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Dam {
    pub first: usize,
    pub last: usize,
    pub x: f32,
    pub z: f32,
    pub forward: (f32, f32),
    pub side: f32,
    pub half_span: f32,
    pub road_y: f32,
    pub depth: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Tunnel {
    pub start: usize,
    pub end: usize,
    pub cover: f32,
    pub style: TunnelStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TunnelStyle {
    Square,
    Arched,
    Hewn,
    Gallery(f32),
}

pub const STRUCTURE_KERB: f32 = 0.6;
pub const TUNNEL_HEIGHT: f32 = 5.0;
pub const BORE_CROWN: f32 = 7.0;
const TUNNEL_MIN_COVER: f32 = BORE_CROWN + 2.0;
const GALLERY_COVER: f32 = TUNNEL_HEIGHT + 1.0;
const RAVINE_CHANCE: f32 = 0.2;
const RAVINE_REACH: f32 = 120.0;
const RAVINE_FADE: f32 = 30.0;
const RAVINE_RIM: f32 = 80.0;
const ICE_PATCH_CHANCE: f32 = 0.06;
const WALL_START: usize = 40;
const WALL_RUN: usize = 28;
const WALL_CHANCE: f32 = 0.22;
const WALL_OFFSET: f32 = 0.8;
pub const WALL_HEIGHT: f32 = 1.1;
pub const WALL_THICKNESS: f32 = 0.6;
const HEDGE_CHANCE: f32 = 0.6;
const HEDGE_OFFSET: f32 = DITCH_OFFSET + DITCH_WIDTH + 0.2;
pub const HEDGE_HEIGHT: f32 = 1.9;
const HEDGE_THICKNESS: f32 = 1.4;
const HEDGE_DITCH: f32 = 0.8;
const BARRIER_HEIGHT: f32 = 0.8;
const BARRIER_THICKNESS: f32 = 0.3;
const BARRIER_OFFSET: f32 = 0.3;
const BARRIER_CURVATURE: f32 = 1.0 / 30.0;
pub const TREELINE_HEIGHT: f32 = 12.0;
const TREELINE_MARGIN: f32 = 0.5;
pub const TREELINE_STANDOFF: f32 =
    crate::landscape::RAINFOREST_SIZE.0 * crate::world::FRINGE_SCALE * 0.5 + TREELINE_MARGIN;

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub lateral: f32,
    pub height: f32,
    pub thickness: f32,
    pub barrier: bool,
    pub trees: bool,
    pub rock: bool,
    pub hedge: bool,
}
const RAVINE_RIVER_CHANCE: f32 = 0.5;
const GAP_CHANCE: f32 = 0.35;
const GAP_MIN_LENGTH: usize = 24;
const GAP_LANDING: usize = 12;
const GAP_WALL: f32 = 2.5;
const GAP_DEPTH: (f32, f32) = (14.0, 26.0);
const KICKER_HEIGHT: f32 = 2.5;
const KICKER_WIDTH: f32 = 6.0;
const GAP_RUN_UP: usize = 12;
const GAP_RUN_UP_MAX: usize = 30;
const GAP_SPAN: usize = 3;
const GAP_STRAIGHT: f32 = 0.002;
const GAP_SPACING: usize = 150;
const GAP_DROP: f32 = 0.5;
const GAP_FLARE: f32 = 12.0;
const GAP_FLARE_SLOPE: f32 = 1.2;
const CALM_EASE: f32 = 70.0;
const RISE_BLEND: f32 = 30.0;
const LIFT_HOLD: f32 = 40.0;
const LIFT_FADE: f32 = 140.0;
const LIFT_REACH: f32 = LIFT_HOLD + LIFT_FADE;
const SWITCHBACK_CHANCE: f32 = 0.025;
const SWITCHBACK_SPACING: usize = 300;
const SWITCHBACK_LEAN: f32 = 0.18;
const SWITCHBACK_GRADE: f32 = 0.085;
const SWITCHBACK_DESCENT: f32 = 0.045;
const HAIRPIN_RADIUS: f32 = 15.0;
const ENTRY_RADIUS: f32 = 30.0;
const PLAN_CLEARANCE: f32 = 30.0;
const PLAN_LOCAL: usize = 40;
const LAKE_CHANCE: f32 = 0.07;
const LAKE_SPACING: usize = 250;
const LAKE_SHORE: f32 = 5.0;
const LAKE_WIDTH: (f32, f32) = (22.0, 50.0);
const LAKE_DROP: f32 = 1.35;
const LAKE_MARGIN: f32 = 30.0;
const LAKE_TILT: f32 = 5.0;
const CAUSEWAY_CHANCE: f32 = 0.35;
const CAUSEWAY_SHORE: f32 = 1.5;
const DAM_CHANCE: f32 = 0.03;
const DAM_SPACING: usize = 500;
const DAM_LENGTH: usize = 60;
const DAM_INSET: usize = 4;
const DAM_WIDTH: (f32, f32) = (40.0, 65.0);
const DAM_SHORE: f32 = 1.0;
const DAM_DRAWDOWN: f32 = 0.8;
const DAM_DEPTH: (f32, f32) = (18.0, 30.0);
const DAM_FACE: f32 = 1.5;
const DAM_ABUTMENT: f32 = 40.0;
const DAM_WALL_SLOPE: f32 = 1.5;
const DAM_REACH: f32 = 180.0;
const DAM_FADE: f32 = 80.0;
const DAM_FLARE: f32 = 0.35;
const DAM_VALLEY_FALL: f32 = 0.04;
const DAM_PARAPET_INSET: f32 = 1.0;
const CULVERT_MARGIN: f32 = 4.0;
pub(super) const CULVERT_MIN: f32 = TUNNEL_HEIGHT + 1.0;
const CULVERT_MAX: f32 = 30.0;
const CULVERT_PAD: usize = 4;
const CULVERT_SPAN: usize = 10;
const HUMPBACK_CHANCE: f32 = 0.35;
const CROSSING_CHANCE: f32 = 0.5;
const RIVERSIDE_CHANCE: f32 = 0.2;
const STRAIGHT_CHANCE: f32 = 0.4;
const LONG_STRAIGHT_CHANCE: f32 = 0.12;
const LONG_STRAIGHT: (usize, usize) = (60, 110);
const SETTLE_CHANCE: f32 = 0.8;
const SETTLE: (usize, usize) = (3, 10);
const FEATURE_SPACING: usize = 45;
const CHICANE_CHANCE: f32 = 0.05;
const CHICANE_SEVERITY: u8 = 2;
const CHICANE_ANGLE: f32 = 0.7;
const CHICANE_LINK: usize = 1;
const CHICANE_EXIT: usize = 4;
const RIVERSIDE_LENGTH: usize = 20;
const PIECE_LENGTH: usize = 16;
const HUMP_HEIGHT: f32 = HUMP_RISE;
const ARCHED_CHANCE: f32 = 0.5;
const HEWN_CHANCE: f32 = 0.35;
const ARCHED_COVER: f32 = 7.5;
const GALLERY_SEVERITY: u8 = 3;
const GALLERY_BEND_LENGTH: usize = 14;
const GALLERY_BEND_CHANCE: f32 = 0.5;
const GALLERY_VIEW: f32 = 8.0;
const GALLERY_DROP: f32 = 3.0;
const ARCH_CHANCE: f32 = 0.25;
const ARCH_SPAN: usize = 1;
pub const ARCH_CLEARANCE: f32 = 1.5;
pub const ARCH_LEG: f32 = 4.0;
pub const ARCH_RISE: f32 = 8.0;
const SWITCHBACK_MIN_RISE: f32 = 20.0;
const SWITCHBACK_DOWNHILL: f32 = 0.45;
const GORGE_HILLINESS: f32 = 1.2;
const GORGE_HEIGHT: f32 = 22.0;
const GORGE_WALL: f32 = 6.0;
const GORGE_SLOPE: f32 = 0.2;
const RIDGE_DROP: f32 = 16.0;
const RIDGE_FALL: f32 = 9.0;
const RIDGE_SLOPE: f32 = 0.3;
const RIDGE_VERGE: f32 = 2.0;
const SNOW_BANK_HEIGHT: f32 = 1.5;
const SNOW_BANK_RISE: f32 = 1.2;
const SNOW_BANK_TOP: f32 = 2.4;
const SNOW_BANK_FALL: f32 = 2.5;
const SNOW_BANK_RUN: f32 = 60.0;
const SNOW_BANK_GAPS: f32 = 0.35;
pub const GAP_SPEED: f32 = 33.0;
const YUMP_CHANCE: f32 = 0.35;
const YUMP_LENGTH: usize = 22;
const YUMP_SPACING: (f32, f32) = (14.0, 19.0);
const YUMP_HEIGHT: (f32, f32) = (0.7, 1.1);
const YUMP_WIDTH: f32 = 4.0;
const YUMP_VARY: f32 = 0.22;
const YUMP_SHIFT: f32 = 2.0;
const BUMP_TAIL: (f32, f32) = (0.65, 1.55);
const YUMP_GRADE: f32 = 0.09;
pub const YUMP_SPEED: f32 = 24.0;
const TUNNEL_CHANCE: f32 = 0.45;
const TUNNEL_BURIAL: f32 = 5.0;
const BURIAL_REACH: [f32; 2] = [12.0, 35.0];
const TUNNEL_COVER: f32 = 9.0;
const TUNNEL_SHOULDER: f32 = 14.0;
const TUNNEL_SPREAD: f32 = 45.0;
const PORTAL_FACE: f32 = 6.0;
pub const TUNNEL_ROOF_HALF: f32 = 15.0;

const BRIDGE_CLEARANCE: f32 = 7.5;
const BRIDGE_RAMP: f32 = 42.0;
const DECK_REACH: f32 = 18.0;
const DECK_RISE: f32 = 3.0;
const DECK_STEP_UP: f32 = 1.2;
const DECK_BLEND: f32 = 1.0;
const DECK_EDGE: f32 = 0.3;
const BORE_EDGE: f32 = 1.5;
const CAMBER_GAIN: f32 = 1.6;
const CAMBER_MAX: f32 = 0.085;
const CAMBER_FADE: f32 = 5.0;
const ADVERSE_CAMBER: f32 = 0.6;
const ADVERSE_CURVATURE: f32 = 1.0 / 30.0;
const UNDULATION_SHORT: f32 = 12.0;
const UNDULATION_SHORT_HEIGHT: f32 = 0.2;
const UNDULATION_LONG: f32 = 34.0;
const UNDULATION_LONG_HEIGHT: f32 = 0.45;
const SURFACE_JITTER: f32 = 0.04;
const TILT_RUN: f32 = 28.0;
const TILT_HEIGHT: f32 = 0.18;
const ROAD_HUMP_RUN: f32 = 14.0;
const ROAD_HUMP_THRESHOLD: f32 = 0.68;
const ROAD_HUMP_FADE: f32 = 0.14;
const ROAD_HUMP_HEIGHT: f32 = 0.35;
const ROAD_HUMP_SIDE_RUN: f32 = 45.0;
const KICK_RUN: f32 = 20.0;
const KICK_THRESHOLD: f32 = 0.8;
const KICK_FADE: f32 = 0.15;
const KICK_HEIGHT: f32 = 0.22;
const SURFACE_GAP_CLEAR: usize = 4;
const DIP_RUN: f32 = 26.0;
const DIP_THRESHOLD: f32 = 0.76;
const DIP_SPAN: f32 = 14.0;
const DIP_GRADE: f32 = 0.025;
const DIP_FADE: f32 = 0.12;
const DIP_DEPTH: f32 = 0.5;
const DIP_EDGE: f32 = 0.85;
const DIP_WET: f32 = 0.12;
const DIP_FILL: f32 = 0.7;
const POOL_REACH: usize = 16;
const POOL_MIN_DEPTH: f32 = 0.08;
const RUT_SPACING: f32 = 0.8;
const RUT_DEPTH: f32 = 0.07;
const RUT_CROWN: f32 = 0.03;
const WASHBOARD_ZONE: f32 = 12.0;
const SOFT_THRESHOLD: f32 = 0.62;
const SOFT_PUDDLES: f32 = 2.5;
const EXTEND_FADE: f32 = 6.0;
const ROAD_REACH: f32 = 130.0;
const CROSSING_ARC: usize = 40;

const FORD_DEPTH: f32 = 1.2;
const FORD_WIDTH: f32 = 7.0;
const FORD_FLAT: f32 = 5.0;

pub struct Track {
    pub seed: u64,
    pub samples: Vec<Sample>,
    pub notes: Vec<PaceNote>,
    pub biomes: BiomeSchedule,
    rng: Rng,
    bumps: Vec<Bump>,
    pub fords: Vec<Stream>,
    pub crossings: Vec<Crossing>,
    pub ravines: Vec<Ravine>,
    pub rivers: Vec<Stream>,
    pub tunnels: Vec<Tunnel>,
    pub lakes: Vec<Lake>,
    pub dams: Vec<Dam>,
    pub arches: Vec<usize>,
    pub humpbacks: Vec<Humpback>,
    pub pieces: Vec<Piece>,
    pub riversides: Vec<(usize, usize)>,
    culvert: Option<(usize, usize, f32)>,
    last_feature: usize,
    bridging: Option<Bridging>,
    calms: Vec<Calm>,
    rises: Vec<Rise>,
    pub switchbacks: Vec<(usize, usize)>,
    structures: Vec<(usize, usize)>,
    pub dirty: Vec<(f32, f32, f32, f32)>,
    general_heading: f32,
    curvature: f32,
    phases: [f32; 3],
    grid: HashMap<(i32, i32), Vec<u32>>,
    treeline_edges: RefCell<HashMap<(usize, bool), Option<f32>>>,
    pool_levels: RefCell<HashMap<usize, Option<f32>>>,
}

const GRID_CELL: f32 = 64.0;
const GRID_REACH: i32 = 3;
const LOCAL_SAMPLES: usize = 8;
const INSIDE_BEND_REACH: usize = 10;
pub const MAX_TERRAIN: f32 = 160.0;
pub const MIN_CLEARANCE: f32 = BOUNDARY + 1.5;
const SECTION_LENGTH: f32 = 260.0;
const MAX_DEVIATION: f32 = 1.9;
const GENERAL_DRIFT: f32 = 0.7;
const PREVIEW_MARGIN: usize = 10;
const LOOP_RATIO: f32 = 0.3;
const PREVIEW_CLEARANCE: f32 = 35.0;
const SECTION_FADE: f32 = 45.0;

const FAR_BLEND_START: f32 = 30.0;
const FAR_BLEND_LENGTH: f32 = 70.0;
const BLEND_RANGE: f32 = 30.0;
const BLEND_SOFTNESS: f32 = 9.0;
const OVERSHOOT_PENALTY: f32 = 2.0;
const BLEND_FLOOR: f32 = 1e-3;
const ROAD_SOFTNESS: f32 = 0.8;
const NEAR_ROAD: f32 = 40.0;
const NEAR_ROAD_CURVE: f32 = 0.12;
const NEAR_ROAD_RAMP: f32 = 0.7;
const DITCH_DEPTH: f32 = 0.6;
const DITCH_OFFSET: f32 = 0.3;
const DITCH_WIDTH: f32 = 3.0;
const DITCH_LENGTH: f32 = 60.0;
const DITCH_THRESHOLD: f32 = 0.8;
const DITCH_FADE: f32 = 0.08;
const DITCH_START_INDEX: usize = 60;
const LANE_RUN: f32 = 70.0;
const LANE_THRESHOLD: f32 = 0.6;
const LANE_FADE: f32 = 0.1;
const LANE_HEIGHT: (f32, f32) = (0.5, 1.5);
const LANE_VARY: f32 = 14.0;
const LANE_RISE: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadPoint {
    pub index: usize,
    pub t: f32,
    pub along: f32,
    pub lateral: f32,
    pub distance: f32,
    pub overshoot: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terrain {
    pub height: f32,
    pub road: Option<RoadPoint>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Character {
    pub forest: f32,
    pub open: f32,
    pub cutting: f32,
    pub ledge: f32,
    pub valley: f32,
    pub ridge: f32,
    pub gorge: f32,
}

fn wrap_angle(mut angle: f32) -> f32 {
    while angle > std::f32::consts::PI {
        angle -= std::f32::consts::TAU;
    }
    while angle < -std::f32::consts::PI {
        angle += std::f32::consts::TAU;
    }
    angle
}

fn severity_radius(severity: u8) -> f32 {
    [13.0, 26.0, 40.0, 60.0, 95.0, 150.0, 260.0][severity as usize]
}

impl Track {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let turn = std::f32::consts::TAU;
        let phases = [
            rng.range(0.0, turn),
            rng.range(0.0, turn),
            rng.range(0.0, turn),
        ];
        let mut track = Self {
            seed,
            samples: Vec::new(),
            notes: Vec::new(),
            biomes: BiomeSchedule::new(seed),
            rng,
            bumps: Vec::new(),
            fords: Vec::new(),
            crossings: Vec::new(),
            ravines: Vec::new(),
            rivers: Vec::new(),
            tunnels: Vec::new(),
            lakes: Vec::new(),
            dams: Vec::new(),
            arches: Vec::new(),
            humpbacks: Vec::new(),
            pieces: Vec::new(),
            riversides: Vec::new(),
            culvert: None,
            last_feature: 0,
            bridging: None,
            calms: Vec::new(),
            rises: Vec::new(),
            switchbacks: Vec::new(),
            structures: Vec::new(),
            dirty: Vec::new(),
            general_heading: 0.0,
            curvature: 0.0,
            phases,
            grid: HashMap::new(),
            treeline_edges: RefCell::new(HashMap::new()),
            pool_levels: RefCell::new(HashMap::new()),
        };
        track.push_samples(30, 0.0);
        track.ensure(200);
        track
    }

    pub fn distance(index: usize) -> f32 {
        index as f32 * SAMPLE
    }

    pub fn ensure(&mut self, index: usize) {
        while self.samples.len() < index + 2 {
            self.generate_segment();
        }
    }

    fn push_samples(&mut self, count: usize, target_curvature: f32) {
        self.push_targets(std::iter::repeat_n(target_curvature, count));
    }

    fn push_targets(&mut self, targets: impl IntoIterator<Item = f32>) {
        let first = self.samples.len();
        for target_curvature in targets {
            let previous = self.samples.last().copied().unwrap_or_default();
            let difference = (target_curvature - self.curvature).clamp(-0.018, 0.018);
            self.curvature += difference;
            let heading = if self.samples.is_empty() {
                0.0
            } else {
                previous.heading + self.curvature * SAMPLE
            };
            let (x, z) = if self.samples.is_empty() {
                (0.0, 0.0)
            } else {
                let middle = (previous.heading + heading) * 0.5;
                (
                    previous.x + middle.sin() * SAMPLE,
                    previous.z + middle.cos() * SAMPLE,
                )
            };
            let index = self.samples.len();
            let mut sample = Sample {
                x,
                z,
                y: 0.0,
                heading,
                curvature: self.curvature,
                clearance: [MAX_TERRAIN; 2],
                fold: [MAX_TERRAIN; 2],
                deck: false,
                tunnel: false,
                gap: false,
                smooth: false,
                gallery: false,
            };
            sample.y = self.elevation(Self::distance(index));
            self.detect_crossing(index, &mut sample);
            sample.deck =
                self.over_crossing(&sample, Self::distance(index)) || self.over_ravine(&sample);
            if sample.deck {
                self.mark_structure(index);
            }
            self.samples.push(sample);
            self.clamp_inside_of_bend(index);
            self.clamp_after_bend(index);
            self.register(index);
            self.track_culvert(index);
            self.track_bridging(index);
        }
        let lifted = self.rises.iter().any(|rise| {
            rise.end > Self::distance(first) && rise.start < Self::distance(self.samples.len())
        });
        let reach = if lifted { LIFT_REACH } else { ROAD_REACH };
        self.touch_samples(first.saturating_sub(1), self.samples.len(), reach);
    }

    fn touch(&mut self, (min_x, min_z, max_x, max_z): (f32, f32, f32, f32), reach: f32) {
        self.treeline_edges.get_mut().clear();
        self.pool_levels.get_mut().clear();
        self.dirty
            .push((min_x - reach, min_z - reach, max_x + reach, max_z + reach));
    }

    fn touch_samples(&mut self, low: usize, high: usize, reach: f32) {
        let high = high.min(self.samples.len());
        if low >= high {
            return;
        }
        let bounds = self.samples[low..high].iter().fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(min_x, min_z, max_x, max_z), sample| {
                (
                    min_x.min(sample.x),
                    min_z.min(sample.z),
                    max_x.max(sample.x),
                    max_z.max(sample.z),
                )
            },
        );
        self.touch(bounds, reach);
    }

    fn cell(x: f32, z: f32) -> (i32, i32) {
        (
            (x / GRID_CELL).floor() as i32,
            (z / GRID_CELL).floor() as i32,
        )
    }

    fn narrow(&mut self, index: usize, other: usize) {
        let sample = self.samples[index];
        let neighbour = self.samples[other];
        let (dx, dz) = (neighbour.x - sample.x, neighbour.z - sample.z);
        let (fx, fz) = sample.forward();
        let (rx, rz) = sample.right();
        let lateral = dx * rx + dz * rz;
        let along = dx * fx + dz * fz;
        if along.abs() > lateral.abs() * 1.5 + SAMPLE * 2.0 {
            return;
        }
        let side = usize::from(lateral > 0.0);
        let half = (lateral.abs() * 0.5).max(MIN_CLEARANCE);
        let clearance = &mut self.samples[index].clearance[side];
        *clearance = clearance.min(half);
    }

    fn clamp_inside_of_bend(&mut self, index: usize) {
        let curvature = self.samples[index].curvature;
        if curvature.abs() < 1e-4 {
            return;
        }
        let side = usize::from(curvature > 0.0);
        let limit = (0.7 / curvature.abs()).max(SHOULDER + 1.0);
        let first = index.saturating_sub(INSIDE_BEND_REACH);
        for sample in &mut self.samples[first..=index] {
            sample.fold[side] = sample.fold[side].min(limit);
        }
    }

    fn clamp_after_bend(&mut self, index: usize) {
        let first = index.saturating_sub(INSIDE_BEND_REACH);
        for earlier in first..index {
            let curvature = self.samples[earlier].curvature;
            if curvature.abs() < 1e-4 {
                continue;
            }
            let side = usize::from(curvature > 0.0);
            let limit = (0.7 / curvature.abs()).max(SHOULDER + 1.0);
            let fold = &mut self.samples[index].fold[side];
            *fold = fold.min(limit);
        }
    }

    fn register(&mut self, index: usize) {
        let sample = self.samples[index];
        let (cx, cz) = Self::cell(sample.x, sample.z);
        let mut nearby = Vec::new();
        for gx in cx - GRID_REACH..=cx + GRID_REACH {
            for gz in cz - GRID_REACH..=cz + GRID_REACH {
                if let Some(entries) = self.grid.get(&(gx, gz)) {
                    nearby.extend(
                        entries
                            .iter()
                            .map(|&other| other as usize)
                            .filter(|&other| other + LOCAL_SAMPLES < index),
                    );
                }
            }
        }
        for other in nearby {
            let neighbour = self.samples[other];
            let distance =
                ((neighbour.x - sample.x).powi(2) + (neighbour.z - sample.z).powi(2)).sqrt();
            if distance < MAX_TERRAIN * 2.0 {
                self.narrow(index, other);
                self.narrow(other, index);
            }
        }
        self.grid.entry((cx, cz)).or_default().push(index as u32);
    }

    fn detect_crossing(&mut self, index: usize, sample: &mut Sample) {
        let (cx, cz) = Self::cell(sample.x, sample.z);
        let mut best: Option<(f32, usize)> = None;
        for gx in cx - 1..=cx + 1 {
            for gz in cz - 1..=cz + 1 {
                for &entry in self.grid.get(&(gx, gz)).into_iter().flatten() {
                    let old = entry as usize;
                    if old + CROSSING_ARC > index {
                        continue;
                    }
                    let other = self.samples[old];
                    let distance = (other.x - sample.x).hypot(other.z - sample.z);
                    if distance < DECK_REACH && best.is_none_or(|(near, _)| distance < near) {
                        best = Some((distance, old));
                    }
                }
            }
        }
        let Some((distance, old)) = best else {
            return;
        };
        let old_height = self.samples[old].y;
        let existing = self
            .crossings
            .iter_mut()
            .find(|crossing| crossing.old.abs_diff(old) < 24)
            .map(|crossing| {
                crossing.old = old;
                crossing.end = Self::distance(index);
                *crossing
            });
        let old_upper = match existing {
            Some(crossing) => crossing.old_upper,
            None => old_height - sample.y >= BRIDGE_CLEARANCE,
        };
        let center = Self::distance(index) + distance * 0.5;
        if existing.is_none() {
            self.crossings.push(Crossing {
                old,
                center,
                end: center,
                old_upper,
            });
            if !old_upper {
                let note = PaceNote {
                    start: index,
                    end: index + (distance / SAMPLE) as usize,
                    kind: NoteKind::Bridge,
                    long: false,
                    tightens: false,
                    into: false,
                };
                let position = self
                    .notes
                    .partition_point(|existing| existing.start <= note.start);
                self.notes.insert(position, note);
            }
        }
        let target = if old_upper {
            old_height - BRIDGE_CLEARANCE
        } else {
            old_height + BRIDGE_CLEARANCE
        };
        let short = if old_upper {
            sample.y - target
        } else {
            target - sample.y
        };
        if short > 0.3 {
            self.bumps.push(Bump {
                center,
                height: target - self.elevation(center),
                width: BRIDGE_RAMP,
                flat: 0.0,
                tail: 1.0,
            });
            let reach = (BRIDGE_RAMP * 2.5 / SAMPLE) as usize;
            for earlier in index.saturating_sub(reach)..index {
                self.samples[earlier].y = self.elevation(Self::distance(earlier));
            }
            self.touch_samples(index.saturating_sub(reach), index, ROAD_REACH);
            self.level_lakes(index.saturating_sub(reach));
            self.unford(index.saturating_sub(reach));
            sample.y = self.elevation(Self::distance(index));
        }
        let reach = (BRIDGE_RAMP * 1.5 / SAMPLE) as usize;
        for earlier in index.saturating_sub(reach)..index {
            let previous = self.samples[earlier];
            let deck = self.over_crossing(&previous, Self::distance(earlier))
                || self.over_ravine(&previous);
            self.samples[earlier].deck = deck;
            if deck {
                self.mark_structure(earlier);
            }
        }
    }

    fn over_crossing(&mut self, sample: &Sample, distance: f32) -> bool {
        let mut deck = false;
        for crossing in self.crossings.clone() {
            if distance < crossing.center - BRIDGE_RAMP * 1.5
                || distance > crossing.end + BRIDGE_RAMP * 1.5
            {
                continue;
            }
            let low = crossing.old.saturating_sub(12);
            let high = (crossing.old + 12).min(self.samples.len() - 1);
            for old_index in low..=high {
                let old = self.samples[old_index];
                if (old.x - sample.x).hypot(old.z - sample.z) >= DECK_REACH {
                    continue;
                }
                if sample.y - old.y > DECK_RISE {
                    deck = true;
                } else if old.y - sample.y > DECK_RISE {
                    self.samples[old_index].deck = true;
                    self.mark_structure(old_index);
                }
            }
        }
        deck
    }

    fn mark_structure(&mut self, index: usize) {
        self.touch_samples(index.saturating_sub(1), index + 2, ROAD_REACH);
        if let Some(span) = self
            .structures
            .iter_mut()
            .find(|(low, high)| index + 24 >= *low && index <= *high + 24)
        {
            span.0 = span.0.min(index);
            span.1 = span.1.max(index + 1);
        } else {
            self.structures.push((index, index + 1));
        }
    }

    pub fn structure_at(&self, x: f32, z: f32, margin: f32) -> Option<StructureHit> {
        self.structure_below(x, z, margin, f32::MAX)
    }

    fn structure_below(&self, x: f32, z: f32, margin: f32, ceiling: f32) -> Option<StructureHit> {
        let mut best: Option<StructureHit> = None;
        for &(low, high) in &self.structures {
            let low = low.saturating_sub(2);
            let high = (high + 2).min(self.samples.len().saturating_sub(2));
            let near = (low..=high).step_by(6).chain([high]).any(|index| {
                let anchor = self.samples[index];
                (anchor.x - x).hypot(anchor.z - z) < SAMPLE * 6.0 + DECK_REACH
            });
            if !near {
                continue;
            }
            for index in low..high {
                let point = self.project(index, x, z);
                let half = self.half_width(point.index);
                let wedge = point.t >= 1.0
                    && self.is_structure(point.index + 1)
                    && self.project_segment(point.index + 1, x, z).along < 0.0;
                if !self.is_structure(point.index)
                    || (point.overshoot > 0.01 && !wedge)
                    || point.lateral.abs() > half + STRUCTURE_KERB + margin
                {
                    continue;
                }
                let hit = StructureHit {
                    height: self.ground(point.index, point.t, point.lateral.clamp(-half, half)),
                    road: point,
                    tunnel: self.is_tunnel(point.index),
                };
                if ceiling == f32::MAX {
                    return Some(hit);
                }
                let better = best.as_ref().is_none_or(|current| {
                    let fits = |height: f32| height < ceiling;
                    match (fits(current.height), fits(hit.height)) {
                        (false, true) => true,
                        (true, true) => hit.height > current.height,
                        (false, false) => hit.height < current.height,
                        (true, false) => false,
                    }
                });
                if better {
                    best = Some(hit);
                }
            }
        }
        best
    }

    pub fn spans_ravine(&self, index: usize) -> bool {
        self.over_ravine(&self.sample(index))
    }

    pub fn ground_at(&self, index: usize) -> crate::art::Ground {
        let (a, b, t) = self.biomes.at(Self::distance(index));
        crate::biome::BIOMES[if t > 0.5 { b } else { a }].ground
    }

    pub fn obstacle(&self, index: usize, side: f32) -> Option<Obstacle> {
        if self.near_gap(index, 2) {
            return None;
        }
        if self.dam_at(index).is_some() {
            return Some(Obstacle {
                lateral: side * (self.shoulder(index) - DAM_PARAPET_INSET),
                height: WALL_HEIGHT,
                thickness: WALL_THICKNESS,
                barrier: false,
                trees: false,
                rock: false,
                hedge: false,
            });
        }
        if self.arch_at(index).is_some() {
            return Some(Obstacle {
                lateral: side * (self.shoulder(index) + ARCH_CLEARANCE),
                height: ARCH_RISE,
                thickness: ARCH_LEG,
                barrier: false,
                trees: false,
                rock: true,
                hedge: false,
            });
        }
        if let Some(obstacle) = self.piece_obstacle(index, side) {
            return Some(obstacle);
        }
        let flooded = |lateral: f32| {
            let (x, z) = self.sample(index).offset(lateral);
            self.riverbed(x, z)
        };
        if let Some(lateral) = self.treeline(index, side) {
            return Some(Obstacle {
                lateral,
                height: TREELINE_HEIGHT,
                thickness: self.treeline_depth(index, side),
                barrier: false,
                trees: true,
                rock: false,
                hedge: false,
            });
        }
        self.barrier(index, side)
            .filter(|&lateral| !flooded(lateral))
            .map(|lateral| Obstacle {
                lateral,
                height: BARRIER_HEIGHT,
                thickness: BARRIER_THICKNESS,
                barrier: true,
                trees: false,
                rock: false,
                hedge: false,
            })
            .or_else(|| {
                self.wall(index, side)
                    .filter(|&lateral| !flooded(lateral))
                    .map(|lateral| {
                        let hedge = self.hedge(index, side);
                        Obstacle {
                            lateral,
                            height: if hedge { HEDGE_HEIGHT } else { WALL_HEIGHT },
                            thickness: if hedge {
                                HEDGE_THICKNESS
                            } else {
                                WALL_THICKNESS
                            },
                            barrier: false,
                            trees: false,
                            rock: false,
                            hedge,
                        }
                    })
            })
    }

    fn barrier(&self, index: usize, side: f32) -> Option<f32> {
        if index < WALL_START || index + 3 >= self.samples.len() || self.is_structure(index) {
            return None;
        }
        let bend = (index - 2..=index + 2)
            .map(|near| self.samples[near].curvature)
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        if bend.abs() < BARRIER_CURVATURE || side != -bend.signum() {
            return None;
        }
        Some(side * (self.shoulder(index) + BARRIER_OFFSET))
    }

    pub fn wall(&self, index: usize, side: f32) -> Option<f32> {
        if index < WALL_START || index + 1 >= self.samples.len() || self.is_structure(index) {
            return None;
        }
        let character = self.character(index);
        if character.ledge.abs() > 0.3
            || character.cutting > 0.3
            || character.gorge > 0.3
            || character.ridge > 0.1
        {
            return None;
        }
        let ground = self.ground_at(index);
        let chance = match ground {
            crate::art::Ground::Grass | crate::art::Ground::Wheat => WALL_CHANCE,
            crate::art::Ground::Leaves | crate::art::Ground::Earth | crate::art::Ground::Jungle => {
                WALL_CHANCE * 0.7
            }
            crate::art::Ground::Snow => return None,
        };
        let key = self.wall_key(index, side);
        if crate::rng::hash_float(key, 0, 0) >= chance {
            return None;
        }
        let gap = (crate::rng::hash_float(key, 1, 0) * WALL_RUN as f32 * 0.4) as usize;
        if index % WALL_RUN < gap {
            return None;
        }
        let offset = if self.hedge(index, side) {
            HEDGE_OFFSET
        } else {
            WALL_OFFSET
        };
        Some(side * (self.shoulder(index) + offset))
    }

    fn wall_key(&self, index: usize, side: f32) -> u64 {
        let run = (index / WALL_RUN) as u64;
        crate::rng::hash(self.seed ^ 0x3a11, run, (side > 0.0) as u64)
    }

    pub fn hedge(&self, index: usize, side: f32) -> bool {
        matches!(
            self.ground_at(index),
            crate::art::Ground::Grass | crate::art::Ground::Wheat
        ) && crate::rng::hash_float(self.wall_key(index, side), 2, 0) < HEDGE_CHANCE
    }

    fn hedged(&self, index: usize, side: f32) -> bool {
        self.hedge(index, side) && self.wall(index, side).is_some()
    }

    pub fn is_deck(&self, index: usize) -> bool {
        self.sample(index).deck || self.sample(index + 1).deck
    }

    pub fn is_tunnel(&self, index: usize) -> bool {
        self.sample(index).tunnel && self.sample(index + 1).tunnel
    }

    pub fn is_structure(&self, index: usize) -> bool {
        self.is_deck(index) || self.is_tunnel(index)
    }

    pub fn surface(&self, x: f32, z: f32, y: f32) -> (f32, Option<RoadPoint>) {
        let (height, road) = self.solid_surface(x, z, y);
        match self.ice_at(x, z) {
            Some(ice) if ice > height && ice < y + DECK_STEP_UP => (ice, road),
            _ => (height, road),
        }
    }

    fn solid_surface(&self, x: f32, z: f32, y: f32) -> (f32, Option<RoadPoint>) {
        let terrain = self.terrain(x, z);
        match self.structure_below(x, z, DECK_EDGE, y + DECK_STEP_UP) {
            Some(hit)
                if hit.height < y + DECK_STEP_UP
                    && (hit.tunnel
                        || hit.height > terrain.height - DECK_BLEND
                        || terrain.height > y + DECK_STEP_UP) =>
            {
                (hit.height, Some(hit.road))
            }
            _ => match self.structure_below(x, z, BORE_EDGE, y + DECK_STEP_UP) {
                Some(hit)
                    if hit.tunnel
                        && hit.height < y + DECK_STEP_UP
                        && y < hit.height + TUNNEL_HEIGHT
                        && terrain.height > hit.height =>
                {
                    (hit.height, Some(hit.road))
                }
                _ => (terrain.height, terrain.road),
            },
        }
    }

    fn ravine_profile(ravine: &Ravine, x: f32, z: f32) -> Option<(f32, f32)> {
        let (dx, dz) = (x - ravine.x, z - ravine.z);
        let along = dx * ravine.line.0 + dz * ravine.line.1;
        let across = (dx * ravine.line.1 - dz * ravine.line.0).abs();
        let flare = if ravine.jump { GAP_FLARE } else { 0.0 };
        if along.abs() > RAVINE_REACH + RAVINE_FADE || across > ravine.half_top + flare {
            return None;
        }
        let wall =
            ((across - ravine.half_bed) / (ravine.half_top - ravine.half_bed)).clamp(0.0, 1.0);
        let wall = wall * wall * (3.0 - 2.0 * wall);
        let floor = ravine.road_y - ravine.depth;
        let end = ((along.abs() - RAVINE_REACH) / RAVINE_FADE).clamp(0.0, 1.0);
        let end = 1.0 - end * end * (3.0 - 2.0 * end);
        if ravine.jump {
            let outside = (across - ravine.half_top).max(0.0);
            let target =
                floor + (ravine.road_y - floor) * wall.powf(0.25) + outside * GAP_FLARE_SLOPE;
            let fade = 1.0 - (outside / flare).powi(2);
            return Some((target, end * fade));
        }
        let target =
            floor + (ravine.road_y + 3.0 - floor) * wall.powf(0.6) + RAVINE_RIM * wall.powi(6);
        let rim = 1.0 - wall.powi(4);
        Some((target, end * rim))
    }

    fn over_ravine(&self, sample: &Sample) -> bool {
        self.ravines
            .iter()
            .filter(|ravine| !ravine.jump)
            .any(|ravine| {
                Self::ravine_profile(ravine, sample.x, sample.z)
                    .is_some_and(|(target, weight)| weight > 0.5 && target < sample.y - DECK_RISE)
            })
    }

    fn add_ravine(&mut self, center: usize) -> bool {
        let sample = self.samples[center];
        let key = crate::rng::hash(self.seed ^ 0x2a71, center as u64, 0);
        self.place_ravine(
            center,
            Ravine {
                x: sample.x,
                z: sample.z,
                line: sample.right(),
                road_y: sample.y,
                depth: 10.0 + crate::rng::hash_float(key, 1, 0) * 14.0,
                half_top: 13.0 + crate::rng::hash_float(key, 2, 0) * 7.0,
                half_bed: 3.0 + crate::rng::hash_float(key, 3, 0) * 2.0,
                jump: false,
                index: center,
            },
        )
    }

    fn add_gap(&mut self, lip: usize, landing: usize) -> bool {
        let (a, b) = (self.samples[lip], self.samples[landing]);
        let key = crate::rng::hash(self.seed ^ 0x9a95, lip as u64, 0);
        let half = (landing - lip) as f32 * SAMPLE * 0.5;
        let placed = self.place_ravine(
            (lip + landing) / 2,
            Ravine {
                x: (a.x + b.x) * 0.5,
                z: (a.z + b.z) * 0.5,
                line: a.right(),
                road_y: a.y.max(b.y),
                depth: GAP_DEPTH.0
                    + crate::rng::hash_float(key, 1, 0) * (GAP_DEPTH.1 - GAP_DEPTH.0),
                half_top: half,
                half_bed: half - GAP_WALL,
                jump: true,
                index: (lip + landing) / 2,
            },
        );
        if placed {
            for sample in &mut self.samples[lip + 1..landing] {
                sample.gap = true;
            }
            self.touch_samples(lip, landing + 1, ROAD_REACH);
        }
        placed
    }

    pub fn is_gap(&self, index: usize) -> bool {
        self.sample(index).gap || self.sample(index + 1).gap
    }

    pub fn near_gap(&self, index: usize, reach: usize) -> bool {
        (index.saturating_sub(reach)..=index + reach).any(|near| self.sample(near).gap)
    }

    pub fn recovery_index(&self, index: usize) -> usize {
        let Some(mut lip) =
            (index.saturating_sub(3)..=index + 3).find(|&near| self.sample(near).gap)
        else {
            return index;
        };
        while lip > 0 && self.sample(lip).gap {
            lip -= 1;
        }
        let mut start = lip.saturating_sub(GAP_RUN_UP);
        while start > lip.saturating_sub(GAP_RUN_UP_MAX)
            && self.sample(start - 1).curvature.abs() < GAP_STRAIGHT
            && !self.is_structure(start - 1)
        {
            start -= 1;
        }
        start
    }

    fn place_ravine(&mut self, center: usize, ravine: Ravine) -> bool {
        let sample = self.samples[center];
        let (fx, fz) = sample.forward();
        let blocked = self.samples.iter().enumerate().any(|(index, other)| {
            if index.abs_diff(center) < 30 {
                return false;
            }
            let (dx, dz) = (other.x - ravine.x, other.z - ravine.z);
            let along = dx * ravine.line.0 + dz * ravine.line.1;
            let across = dx * fx + dz * fz;
            along.abs() < RAVINE_REACH + RAVINE_FADE + 10.0 && across.abs() < ravine.half_top + 20.0
        });
        if blocked {
            return false;
        }
        self.ravines.push(ravine);
        let span = RAVINE_REACH + RAVINE_FADE + ravine.half_top;
        self.touch((ravine.x, ravine.z, ravine.x, ravine.z), span);
        let low = center.saturating_sub(12);
        let high = (center + 12).min(self.samples.len() - 1);
        for index in low..=high {
            let other = self.samples[index];
            if self.over_ravine(&other) {
                self.samples[index].deck = true;
                self.mark_structure(index);
            }
        }
        let key = crate::rng::hash(self.seed ^ 0x2a71, center as u64, 0);
        if crate::rng::hash_float(key, 4, 0) < RAVINE_RIVER_CHANCE {
            let frozen = self.ground_at(center) == crate::art::Ground::Snow;
            self.add_ravine_river(&ravine, frozen, key);
        }
        true
    }

    fn track_culvert(&mut self, index: usize) {
        let margin = self.half_width(index) + CULVERT_MARGIN;
        let above = self
            .stream_above(index, margin)
            .filter(|&cover| cover > CULVERT_MIN);
        match (above, self.culvert) {
            (Some(cover), None) => self.culvert = Some((index, index, cover)),
            (Some(cover), Some((first, _, highest))) => {
                self.culvert = Some((first, index, highest.max(cover)));
            }
            (None, Some((first, last, cover))) if index >= last + CULVERT_PAD => {
                self.culvert = None;
                let (start, end) = (first.saturating_sub(CULVERT_PAD), last + CULVERT_PAD);
                let clear = (start..end).all(|near| {
                    let sample = self.samples[near];
                    !sample.deck && !sample.tunnel && !sample.gap
                });
                if clear && cover <= CULVERT_MAX && last - first <= CULVERT_SPAN {
                    let style = if cover >= ARCHED_COVER {
                        self.bore_style(start)
                    } else {
                        TunnelStyle::Square
                    };
                    self.add_tunnel(start, end, cover.max(TUNNEL_HEIGHT + 1.0), style);
                    let note = PaceNote {
                        start: start.saturating_sub(8),
                        end: start.saturating_sub(7),
                        kind: NoteKind::Tunnel,
                        long: false,
                        tightens: false,
                        into: false,
                    };
                    let position = self
                        .notes
                        .partition_point(|existing| existing.start <= note.start);
                    self.notes.insert(position, note);
                }
            }
            _ => {}
        }
    }

    fn try_gallery(&mut self, first: usize, last: usize) -> bool {
        let character = self.character((first + last) / 2);
        let open = if character.ledge.abs() > 0.5 {
            -character.ledge.signum()
        } else if character.valley.abs() > 0.5 {
            character.valley.signum()
        } else {
            return false;
        };
        let clear = (first.saturating_sub(4)..=last + 4).all(|index| {
            let sample = self.sample(index);
            !sample.deck && !sample.tunnel && !sample.gap && !sample.smooth
        });
        let drops = (first..last).all(|index| {
            let sample = self.samples[index];
            let reach = open * (self.half_width(index) + GALLERY_VIEW);
            let (x, z) = sample.offset(reach);
            self.terrain_raw(x, z).height < sample.y - GALLERY_DROP
        });
        if !clear
            || !drops
            || !self.buried(first, last, -open)
            || self.stream_near(first, last, TUNNEL_SHOULDER + TUNNEL_SPREAD)
        {
            return false;
        }
        self.add_tunnel(first, last, GALLERY_COVER, TunnelStyle::Gallery(open));
        let note = PaceNote {
            start: first.saturating_sub(8),
            end: first.saturating_sub(7),
            kind: NoteKind::Tunnel,
            long: last - first >= 28,
            tightens: false,
            into: false,
        };
        let position = self
            .notes
            .partition_point(|existing| existing.start <= note.start);
        self.notes.insert(position, note);
        true
    }

    fn buried(&self, first: usize, last: usize, side: f32) -> bool {
        let count = (first..last).step_by(2).count().max(1) as f32;
        let rise: f32 = (first..last)
            .step_by(2)
            .map(|index| {
                let sample = self.samples[index];
                BURIAL_REACH
                    .iter()
                    .map(|&reach| {
                        let lateral = side * (self.shoulder(index) + reach);
                        let (x, z) = sample.offset(lateral);
                        let far = self.far_height(x, z) + self.lift(Self::distance(index));
                        far.max(sample.y + self.shape_height(index, lateral)) - sample.y
                    })
                    .fold(f32::MAX, f32::min)
            })
            .sum::<f32>()
            / count;
        rise > TUNNEL_BURIAL
    }

    fn bore_style(&self, start: usize) -> TunnelStyle {
        let roll = crate::rng::hash_float(self.seed ^ 0x7b0e, start as u64, 0);
        let rough = matches!(
            self.ground_at(start),
            crate::art::Ground::Earth | crate::art::Ground::Jungle | crate::art::Ground::Snow
        );
        if rough && roll < HEWN_CHANCE {
            TunnelStyle::Hewn
        } else if roll < ARCHED_CHANCE {
            TunnelStyle::Arched
        } else {
            TunnelStyle::Square
        }
    }

    fn add_tunnel(&mut self, start: usize, end: usize, cover: f32, style: TunnelStyle) {
        for index in start..end {
            self.samples[index].tunnel = true;
            self.samples[index].gallery = matches!(style, TunnelStyle::Gallery(_));
            self.mark_structure(index);
        }
        let cover = if matches!(style, TunnelStyle::Gallery(_)) {
            cover
        } else {
            cover.max(TUNNEL_MIN_COVER)
        };
        self.tunnels.push(Tunnel {
            start,
            end,
            cover,
            style,
        });
        self.touch_samples(
            start,
            end,
            TUNNEL_SHOULDER + TUNNEL_SPREAD + PORTAL_FACE + 10.0,
        );
    }

    pub fn bore_floor(&self, x: f32, z: f32, margin: f32) -> Option<f32> {
        self.tunnels.iter().find_map(|tunnel| {
            let middle = self.samples[(tunnel.start + tunnel.end) / 2];
            let half_length = (tunnel.end - tunnel.start) as f32 * SAMPLE * 0.5;
            if (middle.x - x).hypot(middle.z - z) > half_length + margin + 20.0 {
                return None;
            }
            let last = (tunnel.end - 1).min(self.samples.len() - 2);
            let point = (tunnel.start..last)
                .map(|index| self.project(index, x, z))
                .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
            let inside = point.overshoot < 0.01
                && point.lateral.abs() < self.half_width(point.index) + STRUCTURE_KERB + margin;
            let crown = if matches!(tunnel.style, TunnelStyle::Gallery(_)) {
                TUNNEL_HEIGHT
            } else {
                BORE_CROWN
            };
            inside.then(|| self.ground(point.index, point.t, 0.0) + crown)
        })
    }

    pub fn tunnel_hill(&self, x: f32, z: f32) -> bool {
        self.tunnels
            .iter()
            .any(|tunnel| self.tunnel_cover(tunnel, x, z).is_some())
    }

    fn tunnel_cover(&self, tunnel: &Tunnel, x: f32, z: f32) -> Option<(f32, f32)> {
        let middle = self.samples[(tunnel.start + tunnel.end) / 2];
        let half_length = (tunnel.end - tunnel.start) as f32 * SAMPLE * 0.5;
        let reach = half_length + TUNNEL_SHOULDER + TUNNEL_SPREAD + 20.0;
        if (middle.x - x).hypot(middle.z - z) > reach {
            return None;
        }
        let low = tunnel.start.saturating_sub(3);
        let high = (tunnel.end + 3).min(self.samples.len() - 2);
        let point = (low..high)
            .map(|index| self.project(index, x, z))
            .min_by(|a, b| {
                (a.overshoot > 0.01, a.distance)
                    .partial_cmp(&(b.overshoot > 0.01, b.distance))
                    .unwrap()
            })?;
        let position = Self::distance(point.index) + point.t * SAMPLE;
        let (first, last) = (Self::distance(tunnel.start), Self::distance(tunnel.end - 1));
        let inside = (position - first).min(last - position) - point.overshoot;
        if inside < 0.0 {
            return None;
        }
        if let TunnelStyle::Gallery(open) = tunnel.style {
            if point.lateral * open > -self.half_width(point.index) {
                return None;
            }
        }
        let side = ((point.lateral.abs() - TUNNEL_SHOULDER) / TUNNEL_SPREAD).clamp(0.0, 1.0);
        let weight = 1.0 - side * side * (3.0 - 2.0 * side);
        if weight <= 0.0 {
            return None;
        }
        Some((
            self.ground(point.index, point.t, 0.0) + tunnel.cover,
            weight,
        ))
    }

    fn preview_clear(&self, count: usize, target_curvature: f32) -> bool {
        self.preview_gap(count, target_curvature, usize::MAX) >= PREVIEW_CLEARANCE
    }

    fn preview_gap(&self, count: usize, target_curvature: f32, arc_limit: usize) -> f32 {
        let mut gap = f32::MAX;
        let Some(last) = self.samples.last().copied() else {
            return gap;
        };
        let newest = self.samples.len();
        let (mut x, mut z, mut heading, mut curvature) =
            (last.x, last.z, last.heading, self.curvature);
        let mut preview: Vec<(f32, f32)> = Vec::with_capacity(count + PREVIEW_MARGIN);
        let scaled = |distance: f32, arc_samples: usize| {
            let required = arc_samples as f32 * SAMPLE * LOOP_RATIO;
            if required < PREVIEW_CLEARANCE {
                distance * PREVIEW_CLEARANCE / required.max(1e-3)
            } else {
                distance
            }
        };
        for step in 0..count + PREVIEW_MARGIN {
            curvature += (target_curvature - curvature).clamp(-0.018, 0.018);
            let next = heading + curvature * SAMPLE;
            let middle = (heading + next) * 0.5;
            x += middle.sin() * SAMPLE;
            z += middle.cos() * SAMPLE;
            heading = next;
            let (cx, cz) = Self::cell(x, z);
            for gx in cx - 1..=cx + 1 {
                for gz in cz - 1..=cz + 1 {
                    if let Some(entries) = self.grid.get(&(gx, gz)) {
                        for &entry in entries {
                            let index = entry as usize;
                            if newest + step - index > arc_limit {
                                continue;
                            }
                            let other = self.samples[index];
                            let distance = (other.x - x).hypot(other.z - z);
                            gap = gap.min(scaled(distance, newest + step - index));
                        }
                    }
                }
            }
            for ravine in self.ravines.iter().filter(|ravine| ravine.jump) {
                let arc = (newest + step).saturating_sub(ravine.index);
                gap = gap.min(scaled(Self::canyon_distance(ravine, x, z), arc));
            }
            for lake in &self.lakes {
                let (min_x, min_z, max_x, max_z) = lake.bounds;
                let reach = PREVIEW_CLEARANCE * 4.0;
                if x < min_x - reach || x > max_x + reach || z < min_z - reach || z > max_z + reach
                {
                    continue;
                }
                let arc = (newest + step).saturating_sub(lake.end);
                for point in &lake.path {
                    let distance = (point.x - x).hypot(point.z - z) - point.width;
                    gap = gap.min(scaled(distance, arc));
                }
            }
            for (earlier, &(px, pz)) in preview.iter().enumerate() {
                gap = gap.min(scaled((px - x).hypot(pz - z), step - earlier));
            }
            preview.push((x, z));
        }
        gap
    }

    fn hills(&self, distance: f32) -> f32 {
        let hilliness = self.biomes.scalar(distance, |biome| biome.hilliness);
        let [a, b, c] = self.phases;
        let hills = (distance / 190.0 + a).sin() * 9.0
            + (distance / 71.0 + b).sin() * 3.5
            + (distance / 33.0 + c).sin() * 0.8;
        let start_ramp = (distance / 200.0).min(1.0);
        hills * hilliness * start_ramp
    }

    fn lift(&self, distance: f32) -> f32 {
        self.rises.iter().map(|rise| rise.height_at(distance)).sum()
    }

    fn elevation(&self, distance: f32) -> f32 {
        let hills = self.calms.iter().fold(self.hills(distance), |hills, calm| {
            calm.apply(hills, distance)
        });
        let bumps: f32 = self
            .bumps
            .iter()
            .map(|bump| {
                let width = if distance > bump.center {
                    bump.width * bump.tail
                } else {
                    bump.width
                };
                let d = ((distance - bump.center).abs() - bump.flat).max(0.0) / width;
                bump.height * (-d * d).exp()
            })
            .sum();
        hills + bumps + self.lift(distance)
    }

    fn generate_turn(&mut self, start: usize, heading: f32, deviation: f32) {
        let severity = self
            .rng
            .pick_weighted(&[10.0, 8.0, 13.0, 20.0, 22.0, 20.0, 15.0]) as u8;
        let direction = if deviation.abs() > 1.1 {
            if deviation > 0.0 {
                Direction::Left
            } else {
                Direction::Right
            }
        } else if self.rng.chance(0.5) {
            Direction::Left
        } else {
            Direction::Right
        };
        let angle = match severity {
            0 => self.rng.range(2.6, 3.0),
            1..=2 => self.rng.range(1.0, 1.9),
            3..=4 => self.rng.range(0.6, 1.5),
            _ => self.rng.range(0.3, 0.9),
        };
        let opposite = match direction {
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        };
        let candidates = [
            (direction, angle, severity),
            (opposite, angle, severity),
            (direction, angle * 0.5, severity),
            (opposite, angle * 0.5, severity),
            (direction, 2.9, 0),
            (opposite, 2.9, 0),
        ];
        let assess = |&(candidate, candidate_angle, candidate_severity): &(Direction, f32, u8)| {
            let candidate_radius = severity_radius(candidate_severity);
            let length = ((candidate_angle * candidate_radius / SAMPLE).round() as usize).max(3);
            let final_heading = heading + candidate.sign() * candidate_angle;
            let gap = self.preview_gap(length, candidate.sign() / candidate_radius, usize::MAX);
            let aligned = (final_heading - self.general_heading).abs() < MAX_DEVIATION;
            (gap, aligned)
        };
        let loop_gap =
            |&(candidate, candidate_angle, candidate_severity): &(Direction, f32, u8)| {
                let candidate_radius = severity_radius(candidate_severity);
                let length =
                    ((candidate_angle * candidate_radius / SAMPLE).round() as usize).max(3);
                self.preview_gap(length, candidate.sign() / candidate_radius, CROSSING_ARC)
                    .min(PREVIEW_CLEARANCE)
            };
        let chosen = candidates
            .iter()
            .find(|candidate| {
                let (gap, aligned) = assess(candidate);
                aligned && gap >= PREVIEW_CLEARANCE
            })
            .or_else(|| {
                candidates.iter().max_by(|a, b| {
                    (loop_gap(a), assess(a).0)
                        .partial_cmp(&(loop_gap(b), assess(b).0))
                        .unwrap()
                })
            })
            .copied()
            .unwrap();
        let (direction, angle, severity) = chosen;
        let radius = severity_radius(severity);
        let length = ((angle * radius / SAMPLE).round() as usize).max(3);

        if let Some(previous) = self.notes.last_mut() {
            if previous.end + 2 >= start {
                previous.into = true;
                if let NoteKind::Turn {
                    direction: previous_direction,
                    severity: previous_severity,
                } = previous.kind
                {
                    if previous_direction == direction && severity < previous_severity {
                        previous.tightens = true;
                    }
                }
            }
        }
        self.notes.push(PaceNote {
            start,
            end: start + length,
            kind: NoteKind::Turn {
                direction,
                severity,
            },
            long: angle > 1.6 && severity > 0,
            tightens: false,
            into: false,
        });
        self.push_samples(length, direction.sign() / radius);
        if severity >= GALLERY_SEVERITY
            && length >= GALLERY_BEND_LENGTH
            && start > 60
            && crate::rng::hash_float(self.seed ^ 0x9a11, start as u64, 0) < GALLERY_BEND_CHANCE
        {
            self.try_gallery(start + 2, start + length - 2);
        }
        if self.rng.chance(SETTLE_CHANCE) {
            let settle = SETTLE.0 + self.rng.below((SETTLE.1 - SETTLE.0) as u32) as usize;
            self.push_samples(settle, 0.0);
        }
    }

    fn generate_chicane(&mut self, start: usize) -> bool {
        let key = crate::rng::hash(self.seed ^ 0xc41c, start as u64, 1);
        let first = if crate::rng::hash_float(key, 0, 0) < 0.5 {
            Direction::Left
        } else {
            Direction::Right
        };
        let second = match first {
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        };
        let radius = severity_radius(CHICANE_SEVERITY);
        let leg = ((CHICANE_ANGLE * radius / SAMPLE).round() as usize).max(3);
        let total = leg * 2 + CHICANE_LINK + CHICANE_EXIT;
        if !self.preview_clear(total, 0.0) {
            return false;
        }
        for (offset, direction) in [(0, first), (leg + CHICANE_LINK, second)] {
            self.notes.push(PaceNote {
                start: start + offset,
                end: start + offset + leg,
                kind: NoteKind::Turn {
                    direction,
                    severity: CHICANE_SEVERITY,
                },
                long: false,
                tightens: false,
                into: offset == 0,
            });
        }
        self.push_samples(leg, first.sign() / radius);
        self.push_samples(CHICANE_LINK, 0.0);
        self.push_samples(leg, second.sign() / radius);
        self.push_samples(CHICANE_EXIT, 0.0);
        true
    }

    fn generate_segment(&mut self) {
        let start = self.samples.len();
        let heading = self.samples.last().map(|s| s.heading).unwrap_or(0.0);
        self.general_heading = (self.general_heading + self.rng.range(-0.35, 0.35))
            .clamp(-GENERAL_DRIFT, GENERAL_DRIFT);
        let deviation = heading - self.general_heading;
        if self.try_switchback(start) || self.try_dam(start) || self.try_lake(start) {
            return;
        }

        let chicane_roll = crate::rng::hash_float(self.seed ^ 0xc41c, start as u64, 0);
        if start > 60 && chicane_roll < CHICANE_CHANCE && self.generate_chicane(start) {
            return;
        }
        if self.rng.chance(STRAIGHT_CHANCE) {
            let long =
                crate::rng::hash_float(self.seed ^ 0x5741, start as u64, 0) < LONG_STRAIGHT_CHANCE;
            let mut length = if long {
                LONG_STRAIGHT.0
                    + self.rng.below((LONG_STRAIGHT.1 - LONG_STRAIGHT.0) as u32) as usize
            } else {
                10 + self.rng.below(36) as usize
            };
            while length > 6 && !self.preview_clear(length, 0.0) {
                length /= 2;
            }
            if !self.preview_clear(length, 0.0) {
                return self.generate_turn(start, heading, deviation);
            }
            let roll = crate::rng::hash_float(self.seed ^ 0x7a1e, start as u64, 1);
            let quiet = start >= self.last_feature + FEATURE_SPACING;
            let gap = quiet
                && length >= GAP_MIN_LENGTH
                && start > 80
                && (RAVINE_CHANCE..RAVINE_CHANCE + GAP_CHANCE).contains(&roll)
                && !self
                    .notes
                    .iter()
                    .rev()
                    .take_while(|note| note.end + GAP_SPACING > start)
                    .any(|note| note.kind == NoteKind::Gap);
            let bump = self.rng.chance(0.45) && !gap && quiet && length >= 14;
            if bump {
                let center = Self::distance(start + length / 2);
                let width = self.rng.range(9.0, 15.0);
                let height = self.rng.range(1.2, 3.8);
                let tail = BUMP_TAIL.0
                    + (BUMP_TAIL.1 - BUMP_TAIL.0)
                        * crate::rng::hash_float(self.seed ^ 0xb7a1, start as u64, 0);
                self.bumps.push(Bump {
                    center,
                    height,
                    width,
                    flat: 0.0,
                    tail,
                });
                let sharpest = width * tail.min(1.0);
                let jump = height / (sharpest * sharpest) > 0.022;
                self.notes.push(PaceNote {
                    start: start + length / 2 - (width / SAMPLE) as usize,
                    end: start + length / 2,
                    kind: if jump {
                        NoteKind::Jump
                    } else {
                        NoteKind::Crest
                    },
                    long: false,
                    tightens: false,
                    into: false,
                });
            }
            let gentle = (start..start + length).all(|index| {
                let grade = self.elevation(Self::distance(index + 1))
                    - self.elevation(Self::distance(index));
                grade.abs() < YUMP_GRADE * SAMPLE
            });
            let yumps = !gap
                && !bump
                && quiet
                && gentle
                && length >= YUMP_LENGTH
                && crate::rng::hash_float(self.seed ^ 0x7a4b, start as u64, 0) < YUMP_CHANCE;
            if yumps {
                let key = crate::rng::hash(self.seed ^ 0x7a4b, start as u64, 1);
                let spacing = YUMP_SPACING.0
                    + (YUMP_SPACING.1 - YUMP_SPACING.0) * crate::rng::hash_float(key, 1, 0);
                let room = (length - 8) as f32 * SAMPLE;
                let count = (3 + (crate::rng::hash_float(key, 0, 0) * 3.0) as usize)
                    .min((room / spacing) as usize + 1);
                let height = YUMP_HEIGHT.0
                    + (YUMP_HEIGHT.1 - YUMP_HEIGHT.0) * crate::rng::hash_float(key, 2, 0);
                let first = Self::distance(start + 6);
                for crest in 0..count {
                    let vary = |salt: u64| crate::rng::hash_float(key, 10 + crest as u64, salt);
                    self.bumps.push(Bump {
                        center: first + crest as f32 * spacing + (vary(0) - 0.5) * 2.0 * YUMP_SHIFT,
                        height: height * (1.0 + (vary(1) - 0.5) * 2.0 * YUMP_VARY),
                        width: YUMP_WIDTH * (1.0 + (vary(2) - 0.5) * 2.0 * YUMP_VARY),
                        flat: 0.0,
                        tail: 1.0 + (vary(3) - 0.5) * 2.0 * YUMP_VARY,
                    });
                }
                let last = first + (count - 1) as f32 * spacing;
                self.notes.push(PaceNote {
                    start: start + 1,
                    end: (last / SAMPLE) as usize,
                    kind: NoteKind::Yumps(count as u8),
                    long: false,
                    tightens: false,
                    into: false,
                });
            }
            let center = (start + 4..start + length.saturating_sub(4).max(5))
                .min_by(|&a, &b| {
                    self.elevation(Self::distance(a))
                        .total_cmp(&self.elevation(Self::distance(b)))
                })
                .unwrap_or(start + length / 2);
            let ford = !bump
                && !yumps
                && !gap
                && quiet
                && length >= 12
                && self
                    .biomes
                    .mix(Self::distance(center), |biome| biome.weather)
                    .0
                    != crate::biome::Weather::Dust
                && {
                    let character = self.character(center);
                    character.ridge + character.gorge + character.ledge.abs() < 0.05
                }
                && crate::rng::hash_float(self.seed ^ 0xf04d, start as u64, 0) < CROSSING_CHANCE;
            let humpback = ford
                && crate::rng::hash_float(self.seed ^ 0xb0b, start as u64, 0) < HUMPBACK_CHANCE;
            if ford {
                self.bumps.push(if humpback {
                    Bump {
                        center: Self::distance(center),
                        height: HUMP_HEIGHT,
                        width: HUMP_WIDTH,
                        flat: 0.0,
                        tail: 1.0,
                    }
                } else {
                    Bump {
                        center: Self::distance(center),
                        height: -FORD_DEPTH,
                        width: FORD_WIDTH,
                        flat: FORD_FLAT,
                        tail: 1.0,
                    }
                });
                let frozen = self.ground_at(center) == crate::art::Ground::Snow;
                self.notes.push(PaceNote {
                    start: center.saturating_sub(4),
                    end: center,
                    kind: if humpback {
                        NoteKind::Humpback
                    } else if frozen {
                        NoteKind::Ice
                    } else {
                        NoteKind::Ford
                    },
                    long: false,
                    tightens: false,
                    into: false,
                });
            }
            let hilliness = self
                .biomes
                .scalar(Self::distance(center), |biome| biome.hilliness);
            let ravine = !bump
                && !yumps
                && !ford
                && quiet
                && length >= 16
                && start > 60
                && roll < RAVINE_CHANCE;
            let tunnel = quiet
                && !bump
                && !yumps
                && !ford
                && !ravine
                && length >= 16
                && start > 60
                && hilliness >= 1.0
                && roll > 1.0 - TUNNEL_CHANCE;
            if gap || bump || yumps || ford || ravine || tunnel {
                self.last_feature = start + length;
            }
            let middle = start + length / 2;
            let lip = start + length - GAP_LANDING;
            let landing = lip + GAP_SPAN;
            let gap = gap && {
                self.bumps.push(Bump {
                    center: Self::distance(lip) + KICKER_WIDTH * std::f32::consts::FRAC_1_SQRT_2,
                    height: KICKER_HEIGHT,
                    width: KICKER_WIDTH,
                    flat: 0.0,
                    tail: 1.0,
                });
                let drop =
                    self.elevation(Self::distance(lip)) - self.elevation(Self::distance(landing));
                if drop < GAP_DROP {
                    self.bumps.pop();
                }
                drop >= GAP_DROP
            };
            if gap {
                self.notes.push(PaceNote {
                    start: lip.saturating_sub(10),
                    end: lip,
                    kind: NoteKind::Gap,
                    long: landing - lip > 3,
                    tightens: false,
                    into: false,
                });
            }
            if ravine {
                self.notes.push(PaceNote {
                    start: middle.saturating_sub(8),
                    end: middle.saturating_sub(3),
                    kind: NoteKind::Bridge,
                    long: false,
                    tightens: false,
                    into: false,
                });
            }
            if tunnel {
                self.notes.push(PaceNote {
                    start: start + 2,
                    end: start + 3,
                    kind: NoteKind::Tunnel,
                    long: length >= 28,
                    tightens: false,
                    into: false,
                });
            }
            self.push_samples(length, 0.0);
            let placed = if humpback {
                self.add_humpback(center)
            } else {
                !ford || self.add_ford(center)
            };
            if !placed {
                self.drop_ford(center);
            }
            if !ford && !ravine && !tunnel && !gap && !yumps && !bump && length >= PIECE_LENGTH {
                self.try_pieces(start, start + length);
            }
            if !ford
                && !ravine
                && !tunnel
                && !gap
                && !yumps
                && length >= RIVERSIDE_LENGTH
                && crate::rng::hash_float(self.seed ^ 0x5157, start as u64, 0) < RIVERSIDE_CHANCE
            {
                self.add_riverside(start, start + length);
            }
            if ravine && !self.add_ravine(middle) {
                let bridge_end = middle.saturating_sub(3);
                if let Some(index) = self
                    .notes
                    .iter()
                    .rposition(|note| note.kind == NoteKind::Bridge && note.end == bridge_end)
                {
                    self.notes.remove(index);
                }
            }
            if tunnel {
                let character = self.character(middle);
                let open = if character.ledge.abs() > 0.5 {
                    Some(-character.ledge.signum())
                } else if character.valley.abs() > 0.5 {
                    Some(character.valley.signum())
                } else {
                    None
                };
                let drops = |open: f32| {
                    (start + 3..start + length - 3).all(|index| {
                        let sample = self.samples[index];
                        let reach = open * (self.half_width(index) + GALLERY_VIEW);
                        let (x, z) = sample.offset(reach);
                        self.terrain_raw(x, z).height < sample.y - GALLERY_DROP
                    })
                };
                let style = match open {
                    Some(open) if drops(open) => TunnelStyle::Gallery(open),
                    _ => self.bore_style(start),
                };
                let (first, last) = (start + 3, start + length - 3);
                let buried = match style {
                    TunnelStyle::Gallery(open) => self.buried(first, last, -open),
                    _ => self.buried(first, last, -1.0) && self.buried(first, last, 1.0),
                };
                if buried && !self.stream_near(first, last, TUNNEL_SHOULDER + TUNNEL_SPREAD) {
                    self.add_tunnel(first, last, TUNNEL_COVER, style);
                } else if let Some(index) = self
                    .notes
                    .iter()
                    .rposition(|note| note.kind == NoteKind::Tunnel && note.start == start + 2)
                {
                    self.notes.remove(index);
                }
            }
            let arch = !bump
                && !yumps
                && !ford
                && !ravine
                && !tunnel
                && !gap
                && length >= 12
                && start > 60
                && self.ground_at(middle) == crate::art::Ground::Earth
                && crate::rng::hash_float(self.seed ^ 0xa7c4, start as u64, 0) < ARCH_CHANCE;
            if arch {
                let position = self
                    .notes
                    .partition_point(|note| note.end <= middle.saturating_sub(2));
                self.notes.insert(
                    position,
                    PaceNote {
                        start: middle.saturating_sub(8),
                        end: middle.saturating_sub(2),
                        kind: NoteKind::Arch,
                        long: false,
                        tightens: false,
                        into: false,
                    },
                );
                self.arches.push(middle);
            }
            if gap && !self.add_gap(lip, landing) {
                if let Some(note) = self
                    .notes
                    .iter_mut()
                    .rev()
                    .find(|note| note.kind == NoteKind::Gap && note.end == lip)
                {
                    note.kind = NoteKind::Jump;
                    note.long = false;
                }
            }
            return;
        }

        self.generate_turn(start, heading, deviation);
    }

    fn plan_from_end(&self) -> Option<Pen> {
        let last = self.samples.last()?;
        Some(Pen {
            x: last.x,
            z: last.z,
            heading: last.heading,
            curvature: self.curvature,
        })
    }

    fn clear_of_existing(&self, x: f32, z: f32, index: usize, clearance: f32) -> bool {
        let (cx, cz) = Self::cell(x, z);
        let roads = (cx - 1..=cx + 1)
            .flat_map(|gx| (cz - 1..=cz + 1).map(move |gz| (gx, gz)))
            .filter_map(|cell| self.grid.get(&cell))
            .flatten()
            .map(|&entry| entry as usize)
            .filter(|&other| other + PLAN_LOCAL <= index)
            .all(|other| {
                let sample = self.samples[other];
                (sample.x - x).hypot(sample.z - z) >= clearance
            });
        let lakes = self.lakes.iter().all(|lake| {
            lake.end + PLAN_LOCAL <= index
                || lake
                    .path
                    .iter()
                    .all(|point| (point.x - x).hypot(point.z - z) >= point.width + clearance)
        });
        let canyons = self
            .ravines
            .iter()
            .filter(|ravine| ravine.jump && ravine.index + PLAN_LOCAL <= index)
            .all(|ravine| Self::canyon_distance(ravine, x, z) >= clearance);
        let streams = self
            .fords
            .iter()
            .chain(&self.rivers)
            .filter(|stream| stream.index + PLAN_LOCAL <= index)
            .all(|stream| stream.clearance(x, z, clearance, f32::MAX) >= clearance);
        roads && lakes && canyons && streams
    }

    fn canyon_distance(ravine: &Ravine, x: f32, z: f32) -> f32 {
        let (dx, dz) = (x - ravine.x, z - ravine.z);
        let along = (dx * ravine.line.0 + dz * ravine.line.1).abs();
        let across = (dx * ravine.line.1 - dz * ravine.line.0).abs();
        let beyond_end = (along - RAVINE_REACH - RAVINE_FADE).max(0.0);
        let beyond_side = (across - ravine.half_top - GAP_FLARE).max(0.0);
        beyond_end.hypot(beyond_side)
    }

    fn plan_clear(&self, plan: &Plan) -> bool {
        let start = self.samples.len();
        let existing = plan
            .points
            .iter()
            .enumerate()
            .all(|(step, &(x, z))| self.clear_of_existing(x, z, start + step, PLAN_CLEARANCE));
        let own = plan.points.iter().enumerate().all(|(step, &(x, z))| {
            plan.points[..step.saturating_sub(PLAN_LOCAL)]
                .iter()
                .all(|&(ox, oz)| (ox - x).hypot(oz - z) >= HAIRPIN_RADIUS * 1.6)
        });
        existing && own
    }

    fn push_turn_notes(&mut self, start: usize, plan: &Plan) {
        for &(first, last, direction, severity) in &plan.turns {
            if last <= first {
                continue;
            }
            if let Some(previous) = self.notes.last_mut() {
                if previous.end + 2 >= start + first {
                    previous.into = true;
                }
            }
            self.notes.push(PaceNote {
                start: start + first,
                end: start + last,
                kind: NoteKind::Turn {
                    direction,
                    severity,
                },
                long: false,
                tightens: false,
                into: false,
            });
        }
    }

    fn try_switchback(&mut self, start: usize) -> bool {
        let distance = Self::distance(start);
        let key = crate::rng::hash(self.seed ^ 0x5b1c, start as u64, 0);
        if start < 150
            || crate::rng::hash_float(key, 0, 0) >= SWITCHBACK_CHANCE
            || self.biomes.scalar(distance, |biome| biome.hilliness) < 1.0
            || self.lift(distance).abs() > 0.5
            || self
                .switchbacks
                .last()
                .is_some_and(|&(_, last)| last + SWITCHBACK_SPACING > start)
        {
            return false;
        }
        let Some(origin) = self.plan_from_end() else {
            return false;
        };
        let hairpins = 3 + (crate::rng::hash_float(key, 1, 0) * 3.0) as usize;
        let leg = 12 + (crate::rng::hash_float(key, 2, 0) * 7.0) as usize;
        let progress = self.general_heading;
        let across = std::f32::consts::FRAC_PI_2 - SWITCHBACK_LEAN;
        let toward = |angle: f32| {
            if angle < 0.0 {
                Direction::Left
            } else {
                Direction::Right
            }
        };
        let mut sides = [-1.0f32, 1.0];
        sides.sort_by(|a, b| {
            let entry = |side: f32| wrap_angle(progress + side * across - origin.heading).abs();
            entry(*a).total_cmp(&entry(*b))
        });
        let chosen = sides.iter().find_map(|&side| {
            let legs = [progress + side * across, progress - side * across];
            let entry = wrap_angle(legs[0] - origin.heading);
            if entry.abs() > 2.2 {
                return None;
            }
            let mut pen = origin;
            let mut plan = Plan::default();
            plan.turn(&mut pen, legs[0], toward(entry), ENTRY_RADIUS, 1);
            plan.hold(&mut pen, legs[0], leg);
            for hairpin in 0..hairpins {
                let next = legs[(hairpin + 1) % 2];
                let turn = if hairpin % 2 == 0 { -side } else { side };
                plan.turn(&mut pen, next, toward(turn), HAIRPIN_RADIUS, 0);
                plan.hold(&mut pen, next, leg);
            }
            let climbed = plan.targets.len();
            let exit = wrap_angle(progress - pen.heading);
            plan.turn(&mut pen, progress, toward(exit), ENTRY_RADIUS, 1);
            plan.hold(&mut pen, progress, 4);
            self.plan_clear(&plan).then_some((plan, climbed))
        });
        let Some((plan, climbed)) = chosen else {
            return false;
        };
        let climb_start = Self::distance(start + plan.turns[0].1);
        let top = Self::distance(start + climbed);
        let calm = Calm {
            start: distance,
            end: top + CALM_EASE,
            from: self.hills(distance),
            to: self.hills(top + CALM_EASE),
        };
        let direction = if crate::rng::hash_float(key, 4, 0) < SWITCHBACK_DOWNHILL {
            -1.0
        } else {
            1.0
        };
        let height = direction * SWITCHBACK_GRADE * (top - climb_start) - (calm.to - calm.from);
        let height = direction * (height * direction).max(SWITCHBACK_MIN_RISE);
        let fall = top + 120.0 + crate::rng::hash_float(key, 3, 0) * 200.0;
        self.rises.push(Rise {
            start: climb_start,
            top,
            fall,
            end: fall + height.abs() / SWITCHBACK_DESCENT,
            height,
        });
        self.calms.push(calm);
        self.switchbacks.push((start, start + plan.targets.len()));
        self.push_turn_notes(start, &plan);
        self.push_targets(plan.targets);
        true
    }

    fn try_lake(&mut self, start: usize) -> bool {
        let distance = Self::distance(start);
        let key = crate::rng::hash(self.seed ^ 0x1a4e, start as u64, 0);
        if start < 120
            || crate::rng::hash_float(key, 0, 0) >= LAKE_CHANCE
            || self.biomes.mix(distance, |biome| biome.weather).0 == crate::biome::Weather::Dust
            || self
                .lakes
                .last()
                .is_some_and(|lake| lake.end + LAKE_SPACING > start)
        {
            return false;
        }
        let Some(origin) = self.plan_from_end() else {
            return false;
        };
        let length = 60 + (crate::rng::hash_float(key, 1, 0) * 30.0) as usize;
        let calm = Calm {
            start: distance,
            end: Self::distance(start + length),
            from: self.hills(distance),
            to: self.hills(Self::distance(start + length)),
        };
        if (calm.to - calm.from).abs() > LAKE_TILT {
            return false;
        }
        let bend = if crate::rng::hash_float(key, 2, 0) < 0.5 {
            -1.0 / 240.0
        } else {
            1.0 / 240.0
        };
        let mut pen = origin;
        let mut plan = Plan::default();
        let mut headings = Vec::with_capacity(length);
        for step in 0..length {
            let target = if (step / 15) % 2 == 0 { bend } else { -bend };
            plan.push(&mut pen, target);
            headings.push(pen.heading);
        }
        if !self.plan_clear(&plan) {
            return false;
        }
        let ease = (CALM_EASE / SAMPLE).ceil() as usize;
        let (first, last) = (ease, length - ease);
        let width =
            LAKE_WIDTH.0 + (LAKE_WIDTH.1 - LAKE_WIDTH.0) * crate::rng::hash_float(key, 3, 0);
        let path_for = |side: f32, shore: f32| {
            Self::lake_path(
                &plan.points,
                &headings,
                (first, last),
                side,
                shore,
                width,
                key,
            )
        };
        let first_side = if crate::rng::hash_float(key, 4, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let clear = |path: &Vec<StreamPoint>| {
            path.iter().all(|point| {
                self.clear_of_existing(point.x, point.z, start, point.width + LAKE_MARGIN)
            })
        };
        let causeway = [
            path_for(-1.0, CAUSEWAY_SHORE),
            path_for(1.0, CAUSEWAY_SHORE),
        ];
        let options: Vec<Vec<Vec<StreamPoint>>> = vec![
            causeway.to_vec(),
            vec![path_for(first_side, LAKE_SHORE)],
            vec![path_for(-first_side, LAKE_SHORE)],
        ];
        let skip = usize::from(crate::rng::hash_float(key, 5, 0) >= CAUSEWAY_CHANCE);
        let Some(paths) = options
            .into_iter()
            .skip(skip)
            .find(|paths| paths.iter().all(clear))
        else {
            return false;
        };
        self.calms.push(calm);
        self.push_turn_notes(start, &plan);
        self.push_targets(plan.targets);
        let shore = (start + first, start + last);
        let level = self.lake_level(shore);
        let frozen = self.ground_at(start + length / 2) == crate::art::Ground::Snow;
        for path in paths {
            self.add_lake(Lake::new(path, level, frozen, shore, start + length, key));
        }
        true
    }

    fn lake_path(
        points: &[(f32, f32)],
        headings: &[f32],
        (first, last): (usize, usize),
        side: f32,
        shore: f32,
        width: f32,
        key: u64,
    ) -> Vec<StreamPoint> {
        let shape = |step: usize| {
            let t = (step - first) as f32 / (last - first) as f32;
            let wobble = 0.8 + 0.4 * value_noise(key, step as f32 / 8.0);
            ((t * std::f32::consts::PI).sin().powf(0.6) * width * wobble).max(3.0)
        };
        (first..=last)
            .step_by(2)
            .map(|step| {
                let (x, z) = points[step];
                let heading = headings[step];
                let (rx, rz) = (heading.cos(), -heading.sin());
                let half = shape(step);
                let offset = side * (SHOULDER + shore + half);
                StreamPoint::at(x + rx * offset, z + rz * offset, half)
            })
            .collect()
    }

    fn try_dam(&mut self, start: usize) -> bool {
        let distance = Self::distance(start);
        let key = crate::rng::hash(self.seed ^ 0xda11, start as u64, 0);
        if start < 150
            || crate::rng::hash_float(key, 0, 0) >= DAM_CHANCE
            || self.biomes.scalar(distance, |biome| biome.hilliness) < 1.0
            || self.biomes.mix(distance, |biome| biome.weather).0 == crate::biome::Weather::Dust
            || self
                .dams
                .last()
                .is_some_and(|dam| dam.last + DAM_SPACING > start)
            || self
                .lakes
                .last()
                .is_some_and(|lake| lake.end + LAKE_SPACING > start)
        {
            return false;
        }
        let Some(origin) = self.plan_from_end() else {
            return false;
        };
        let calm = Calm {
            start: distance,
            end: Self::distance(start + DAM_LENGTH),
            from: self.hills(distance),
            to: self.hills(Self::distance(start + DAM_LENGTH)),
        };
        if (calm.to - calm.from).abs() > LAKE_TILT {
            return false;
        }
        let mut pen = origin;
        let mut plan = Plan::default();
        let mut headings = Vec::with_capacity(DAM_LENGTH);
        for _ in 0..DAM_LENGTH {
            plan.hold(&mut pen, origin.heading, 1);
            headings.push(pen.heading);
        }
        if !self.plan_clear(&plan) {
            return false;
        }
        let ease = (CALM_EASE / SAMPLE).ceil() as usize;
        let span = (ease, DAM_LENGTH - ease);
        let wall = (span.0 + DAM_INSET, span.1 - DAM_INSET);
        let width = DAM_WIDTH.0 + (DAM_WIDTH.1 - DAM_WIDTH.0) * crate::rng::hash_float(key, 1, 0);
        let downstream_clear = |side: f32| {
            (wall.0..=wall.1).step_by(3).all(|step| {
                let (x, z) = plan.points[step];
                let (rx, rz) = (headings[step].cos(), -headings[step].sin());
                [20.0f32, 70.0, 130.0, 200.0].iter().all(|&reach| {
                    let (px, pz) = (x + rx * side * reach, z + rz * side * reach);
                    self.clear_of_existing(px, pz, start, PLAN_CLEARANCE)
                })
            })
        };
        let reservoir_side = if crate::rng::hash_float(key, 2, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let Some((side, path)) = [reservoir_side, -reservoir_side]
            .into_iter()
            .find_map(|side| {
                let path =
                    Self::lake_path(&plan.points, &headings, span, side, DAM_SHORE, width, key);
                let clear = path.iter().all(|point| {
                    self.clear_of_existing(point.x, point.z, start, point.width + LAKE_MARGIN)
                });
                (clear && downstream_clear(-side)).then_some((side, path))
            })
        else {
            return false;
        };
        self.calms.push(calm);
        self.notes.push(PaceNote {
            start: start + wall.0.saturating_sub(8),
            end: start + wall.0,
            kind: NoteKind::Dam,
            long: false,
            tightens: false,
            into: false,
        });
        self.push_targets(plan.targets);
        let shore = (start + span.0, start + span.1);
        let level = self.lake_level(shore) - DAM_DRAWDOWN;
        let frozen = self.ground_at(start + DAM_LENGTH / 2) == crate::art::Ground::Snow;
        self.add_lake(Lake::new(
            path,
            level,
            frozen,
            shore,
            start + DAM_LENGTH,
            key,
        ));
        let (first, last) = (start + wall.0, start + wall.1);
        let (a, b) = (self.samples[first], self.samples[last]);
        let road_y = (first..=last)
            .map(|index| self.samples[index].y)
            .fold(f32::MAX, f32::min);
        let dam = Dam {
            first,
            last,
            x: (a.x + b.x) * 0.5,
            z: (a.z + b.z) * 0.5,
            forward: a.forward(),
            side: -side,
            half_span: (last - first) as f32 * SAMPLE * 0.5,
            road_y,
            depth: DAM_DEPTH.0 + (DAM_DEPTH.1 - DAM_DEPTH.0) * crate::rng::hash_float(key, 3, 0),
        };
        let reach = dam.half_span + DAM_ABUTMENT + (DAM_REACH + DAM_FADE) * (1.0 + DAM_FLARE);
        self.touch((dam.x, dam.z, dam.x, dam.z), reach);
        self.dams.push(dam);
        true
    }

    fn dam_profile(&self, dam: &Dam, x: f32, z: f32) -> Option<(f32, f32)> {
        let (dx, dz) = (x - dam.x, z - dam.z);
        let (fx, fz) = dam.forward;
        let along = dx * fx + dz * fz;
        let across = (dx * fz - dz * fx) * dam.side - SHOULDER;
        let beyond_end = (along.abs() - dam.half_span - across.max(0.0) * DAM_FLARE).max(0.0);
        if across <= 0.0 || beyond_end > DAM_ABUTMENT || across > DAM_REACH + DAM_FADE {
            return None;
        }
        let floor = dam.road_y - dam.depth - across * DAM_VALLEY_FALL;
        let target = dam.road_y
            + (floor - dam.road_y) * smooth(across / DAM_FACE)
            + beyond_end * DAM_WALL_SLOPE;
        Some((target, 1.0 - smooth((across - DAM_REACH) / DAM_FADE)))
    }

    pub fn arch_at(&self, index: usize) -> Option<usize> {
        self.arches
            .iter()
            .copied()
            .find(|&arch| arch.abs_diff(index) <= ARCH_SPAN)
    }

    pub fn dam_at(&self, index: usize) -> Option<&Dam> {
        self.dams
            .iter()
            .find(|dam| (dam.first.saturating_sub(1)..=dam.last + 1).contains(&index))
    }

    fn drop_ford(&mut self, center: usize) {
        let at = Self::distance(center);
        self.bumps.retain(|bump| bump.center != at);
        self.notes.retain(|note| {
            !(matches!(
                note.kind,
                NoteKind::Ford | NoteKind::Ice | NoteKind::Humpback
            ) && note.end == center)
        });
        let reach = (FORD_WIDTH * 3.0 / SAMPLE).ceil() as usize;
        let (first, last) = (
            center.saturating_sub(reach),
            (center + reach).min(self.samples.len() - 1),
        );
        for index in first..=last {
            self.samples[index].y = self.elevation(Self::distance(index));
        }
        self.touch_samples(first, last + 1, ROAD_REACH);
    }

    fn add_lake(&mut self, lake: Lake) {
        self.touch(lake.bounds, LAKE_LEVEE + LAKE_BANK + 10.0);
        self.lakes.push(lake);
    }

    fn lake_level(&self, (first, last): (usize, usize)) -> f32 {
        (first..=last)
            .map(|index| self.samples[index].y)
            .fold(f32::MAX, f32::min)
            - LAKE_DROP
    }

    fn level_lakes(&mut self, from: usize) {
        for number in 0..self.lakes.len() {
            let shore = self.lakes[number].shore;
            if shore.1 < from || self.lakes[number].pond() {
                continue;
            }
            let level = self.lake_level(shore);
            let lake = &mut self.lakes[number];
            if level >= lake.level {
                continue;
            }
            lake.relevel(level);
            let bounds = lake.bounds;
            self.touch(bounds, LAKE_LEVEE + LAKE_BANK + 10.0);
        }
    }

    pub fn sample(&self, index: usize) -> Sample {
        self.samples[index.min(self.samples.len() - 1)]
    }

    fn project(&self, index: usize, x: f32, z: f32) -> RoadPoint {
        let along = |index: usize| {
            let sample = self.samples[index];
            let (fx, fz) = sample.forward();
            ((x - sample.x) * fx + (z - sample.z) * fz) / SAMPLE
        };
        let mut index = index.min(self.samples.len() - 2);
        if along(index) < 0.0 && index > 0 {
            index -= 1;
        }
        self.project_segment(index, x, z)
    }

    fn project_segment(&self, index: usize, x: f32, z: f32) -> RoadPoint {
        let sample = self.samples[index];
        let (fx, fz) = sample.forward();
        let raw = ((x - sample.x) * fx + (z - sample.z) * fz) / SAMPLE;
        let t = raw.clamp(0.0, 1.0);
        let (rx, rz) = sample.right();
        let lateral = (x - sample.x) * rx + (z - sample.z) * rz;
        let overshoot = (raw - t).abs() * SAMPLE;
        RoadPoint {
            index,
            t,
            along: raw.clamp(-0.5, 1.5),
            lateral,
            distance: (lateral * lateral + overshoot * overshoot).sqrt(),
            overshoot,
        }
    }

    fn profile_height(&self, road: &RoadPoint, x: f32, z: f32) -> f32 {
        let distance = road.distance;
        let extend = (1.0 - (distance - self.shoulder(road.index)) / EXTEND_FADE).clamp(0.0, 1.0);
        let lateral = road.lateral.signum() * distance;
        let mut near = self.ground(road.index, road.t, lateral);
        if extend > 0.0 && road.along != road.t {
            let base = Self::distance(road.index);
            near += (self.elevation(base + road.along * SAMPLE)
                - self.elevation(base + road.t * SAMPLE)
                + self.relief(road.index, road.along, lateral)
                - self.relief(road.index, road.t, lateral))
                * extend;
        }
        let lifted = ((distance - LIFT_HOLD) / LIFT_FADE).clamp(0.0, 1.0);
        let lifted = 1.0 - lifted * lifted * (3.0 - 2.0 * lifted);
        let far = self.far_height(x, z) + self.lift(Self::distance(road.index)) * lifted;
        let weight = ((distance - FAR_BLEND_START) / FAR_BLEND_LENGTH).clamp(0.0, 1.0);
        let weight = weight * weight * (3.0 - 2.0 * weight);
        near + (far - near) * weight
    }

    pub fn far_height(&self, x: f32, z: f32) -> f32 {
        let noise =
            |scale: f32, salt: u64| value_noise_2d(self.seed ^ salt, x / scale, z / scale) - 0.5;
        noise(420.0, 0xa1) * 44.0 + noise(160.0, 0xb2) * 16.0 + noise(55.0, 0xc3) * 4.0 + 4.0
    }

    pub fn terrain(&self, x: f32, z: f32) -> Terrain {
        let mut terrain = self.terrain_raw(x, z);
        let road_guard = terrain.road.map_or(1.0, |road| {
            let half = self.half_width(road.index);
            ((road.distance - half) / (self.shoulder(road.index) - half)).clamp(0.0, 1.0)
        });
        for ravine in &self.ravines {
            if let Some((target, weight)) = Self::ravine_profile(ravine, x, z) {
                let weight = if ravine.jump {
                    weight
                } else {
                    weight * road_guard
                };
                terrain.height += (terrain.height.min(target) - terrain.height) * weight;
            }
        }
        let off_road = terrain.road.map_or(1.0, |road| {
            let half = self.half_width(road.index);
            ((road.distance - half) / 3.0).clamp(0.0, 1.0)
        });
        self.carve_water(&mut terrain, x, z, off_road);
        for tunnel in &self.tunnels {
            if let Some((cover, weight)) = self.tunnel_cover(tunnel, x, z) {
                let raised = terrain.height + (cover - terrain.height) * weight;
                terrain.height = terrain.height.max(raised);
            }
        }
        self.cut_channels(&mut terrain, x, z, off_road);
        self.carve_lakes(&mut terrain, x, z, off_road);
        for dam in &self.dams {
            if let Some((target, weight)) = self.dam_profile(dam, x, z) {
                terrain.height += (terrain.height.min(target) - terrain.height) * weight;
            }
        }
        self.level_pieces(&mut terrain, x, z);
        if let Some(road) = terrain.road {
            let shoulder = self.shoulder(road.index);
            if road.distance < shoulder + NEAR_ROAD && !self.tunnel_hill(x, z) {
                let road_y = self.ground(road.index, road.t, 0.0);
                let out = (road.distance - shoulder).max(0.0);
                let ramp = road_y + 0.3 + out * NEAR_ROAD_RAMP + out * out * NEAR_ROAD_CURVE;
                terrain.height = terrain.height.min(ramp);
            }
        }
        terrain
    }

    pub fn puddle(&self, index: usize) -> Option<Puddle> {
        if index < 40
            || index + 1 >= self.samples.len()
            || self.near_gap(index, 1)
            || self.paved(index)
        {
            return None;
        }
        let key = crate::rng::hash(self.seed ^ 0x9dd1e, index as u64, 0);
        let roll = crate::rng::hash_float(key, 1, 0);
        let weather = self
            .biomes
            .mix(Self::distance(index), |biome| biome.weather)
            .0;
        let chance = match weather {
            crate::biome::Weather::Rain => 0.09,
            crate::biome::Weather::Clear => 0.015,
            crate::biome::Weather::Snow => ICE_PATCH_CHANCE,
            _ => 0.0,
        };
        let chance = chance * (1.0 + SOFT_PUDDLES * self.softness(index));
        if roll >= chance {
            return None;
        }
        let sample = self.samples[index];
        let half = self.half_width(index);
        let radius = 0.7 + crate::rng::hash_float(key, 2, 0) * 1.1;
        let lateral = (crate::rng::hash_float(key, 3, 0) * 2.0 - 1.0) * (half - radius).max(0.0);
        let (x, z) = sample.offset(lateral);
        Some(Puddle {
            x,
            z,
            y: self.ground(index, 0.0, lateral),
            heading: sample.heading,
            radius,
            frozen: weather == crate::biome::Weather::Snow,
        })
    }

    pub fn puddle_at(&self, index: usize, x: f32, z: f32) -> Option<Puddle> {
        (index.saturating_sub(1)..=index + 1).find_map(|index| {
            self.puddle(index).filter(|puddle| {
                let (dx, dz) = (x - puddle.x, z - puddle.z);
                let (sin, cos) = puddle.heading.sin_cos();
                let along = (dx * sin + dz * cos) / 1.4;
                let across = dx * cos - dz * sin;
                along * along + across * across < puddle.radius * puddle.radius
            })
        })
    }

    fn terrain_raw(&self, x: f32, z: f32) -> Terrain {
        let (cx, cz) = Self::cell(x, z);
        let mut segments: Vec<usize> = Vec::new();
        for gx in cx - GRID_REACH..=cx + GRID_REACH {
            for gz in cz - GRID_REACH..=cz + GRID_REACH {
                if let Some(entries) = self.grid.get(&(gx, gz)) {
                    for &entry in entries {
                        let index = entry as usize;
                        segments.extend([index.saturating_sub(1), index]);
                    }
                }
            }
        }
        segments.sort_unstable();
        segments.dedup();
        let points: Vec<RoadPoint> = segments
            .into_iter()
            .filter(|&segment| {
                segment + 1 < self.samples.len()
                    && (!self.is_structure(segment) || self.samples[segment].gallery)
            })
            .map(|segment| self.project_segment(segment, x, z))
            .collect();
        let Some(nearest) = points
            .iter()
            .copied()
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
        else {
            return Terrain {
                height: self.far_height(x, z),
                road: None,
            };
        };
        let effective = |point: &RoadPoint| point.distance + point.overshoot * OVERSHOOT_PENALTY;
        let best = points.iter().map(effective).fold(f32::MAX, f32::min);
        let half = self.half_width(nearest.index);
        let own = ((nearest.lateral.abs() - half) / (self.shoulder(nearest.index) - half))
            .clamp(0.0, 1.0);
        let own = own * own * (3.0 - 2.0 * own);
        let reach = if own > 0.0 {
            BLEND_RANGE.min(BLEND_SOFTNESS * (-BLEND_FLOOR.ln()).sqrt())
        } else {
            ROAD_SOFTNESS * 3.0
        };
        let profiles: Vec<(f32, f32)> = points
            .iter()
            .map(|point| (effective(point) - best, point))
            .filter(|(excess, _)| *excess <= reach)
            .map(|(excess, point)| (excess, self.profile_height(point, x, z)))
            .collect();
        let blend = |softness: f32, limit: f32| {
            let (total, weighted) = profiles.iter().filter(|(excess, _)| *excess <= limit).fold(
                (0.0, 0.0),
                |(total, weighted), &(excess, height)| {
                    let weight = (-(excess / softness).powi(2)).exp();
                    (total + weight, weighted + height * weight)
                },
            );
            weighted / total
        };
        let on_road = blend(ROAD_SOFTNESS, ROAD_SOFTNESS * 3.0);
        let blended = if own > 0.0 {
            blend(BLEND_SOFTNESS, reach)
        } else {
            on_road
        };
        Terrain {
            height: on_road + (blended - on_road) * own,
            road: Some(nearest),
        }
    }

    pub fn locate(&self, x: f32, z: f32, hint: usize) -> (usize, f32, f32) {
        let low = hint.saturating_sub(6);
        let high = (hint + 16).min(self.samples.len() - 2);
        let mut best = (hint.min(high), f32::MAX);
        for (index, sample) in self.samples.iter().enumerate().take(high + 1).skip(low) {
            let distance = (sample.x - x).powi(2) + (sample.z - z).powi(2);
            if distance < best.1 {
                best = (index, distance);
            }
        }
        let mut index = best.0;
        let along = |index: usize| {
            let sample = self.samples[index];
            let (fx, fz) = sample.forward();
            ((x - sample.x) * fx + (z - sample.z) * fz) / SAMPLE
        };
        if along(index) < 0.0 && index > 0 {
            index -= 1;
        }
        let sample = self.samples[index];
        let t = along(index).clamp(0.0, 1.0);
        let (rx, rz) = sample.right();
        let lateral = (x - sample.x) * rx + (z - sample.z) * rz;
        (index, t, lateral)
    }

    pub fn character(&self, index: usize) -> Character {
        let distance = Self::distance(index);
        let section = (distance / SECTION_LENGTH).floor();
        let into = distance - section * SECTION_LENGTH;
        let fade = (into / SECTION_FADE)
            .min((SECTION_LENGTH - into) / SECTION_FADE)
            .clamp(0.0, 1.0);
        let weight = fade * fade * (3.0 - 2.0 * fade);
        let key = crate::rng::hash(self.seed ^ 0xc4a7, section as u64, 0);
        let pick = crate::rng::hash_float(key, 1, 0);
        let side = if crate::rng::hash_float(key, 2, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let mut character = Character::default();
        if index < 40 {
            return character;
        }
        let weight = weight * (1.0 - self.switchback_weight(index));
        match pick {
            p if p < 0.29 => character.forest = weight,
            p if p < 0.42 => character.cutting = weight,
            p if p < 0.53 => character.ledge = weight * side,
            p if p < 0.65 => character.valley = weight * side,
            p if p < 0.78 => character.open = weight,
            p if p < 0.86 => character.ridge = weight,
            p if p < 0.94
                && self.biomes.scalar(distance, |biome| biome.hilliness) >= GORGE_HILLINESS =>
            {
                character.gorge = weight
            }
            _ => {}
        }
        character
    }

    fn switchback_weight(&self, index: usize) -> f32 {
        self.switchbacks
            .iter()
            .copied()
            .chain(
                self.lakes
                    .iter()
                    .map(|lake| (lake.shore.0.saturating_sub(10), lake.shore.1 + 10)),
            )
            .map(|(first, last)| {
                let inside = (index as f32 - first as f32).min(last as f32 - index as f32) / 10.0;
                let inside = inside.clamp(0.0, 1.0);
                inside * inside * (3.0 - 2.0 * inside)
            })
            .fold(0.0, f32::max)
    }

    pub fn half_width(&self, index: usize) -> f32 {
        let character = self.character(index);
        ROAD_HALF
            - 1.3 * character.ledge.abs()
            - 0.7 * character.cutting
            - 0.6 * character.ridge
            - 0.5 * character.gorge
    }

    pub fn shoulder(&self, index: usize) -> f32 {
        self.half_width(index) + SHOULDER - ROAD_HALF
    }

    pub fn boundary(&self, index: usize, lateral: f32) -> f32 {
        let character = self.character(index);
        let half = self.half_width(index);
        let wall_side = character.ledge.signum() == lateral.signum();
        let ledge_limit = if wall_side { half + 3.0 } else { half + 2.2 };
        let walled = BOUNDARY + (half + 3.0 - BOUNDARY) * character.cutting.max(character.gorge);
        let ridged = walled + (half + 2.2 - walled) * character.ridge;
        ridged + (ledge_limit - ridged) * character.ledge.abs()
    }

    pub fn bank(&self, index: usize, side: f32) -> f32 {
        let distance = Self::distance(index);
        let height = self.biomes.scalar(distance, |biome| biome.bank_height);
        let side_key = if side < 0.0 { 1 } else { 2 };
        let character = value_noise(self.seed ^ side_key, distance / 90.0) * 2.0 - 0.8;
        height * character
    }

    pub fn side_height(&self, index: usize, lateral: f32) -> f32 {
        self.shape_height(index, lateral) + self.relief(index, 0.0, lateral)
    }

    pub fn paved(&self, index: usize) -> bool {
        self.is_tunnel(index)
    }

    pub fn road_traits(&self, index: usize) -> (f32, f32, f32) {
        if self.paved(index) {
            return (0.0, 0.0, 0.0);
        }
        let distance = Self::distance(index);
        let trait_of = |pick: fn((f32, f32, f32)) -> f32| {
            self.biomes.scalar(distance, |biome| {
                pick(crate::biome::road_traits(biome.road))
            })
        };
        (
            trait_of(|traits| traits.0),
            trait_of(|traits| traits.1),
            trait_of(|traits| traits.2),
        )
    }

    pub fn camber(&self, index: usize) -> f32 {
        let curvature = self.sample(index).curvature;
        let bank = (curvature.abs() * CAMBER_GAIN).min(CAMBER_MAX) * curvature.signum();
        bank * (1.0 - (1.0 + ADVERSE_CAMBER) * self.adverse(index))
    }

    fn adverse(&self, index: usize) -> f32 {
        let distance = Self::distance(index);
        let curvature = self.sample(index).curvature.abs();
        let fast = smooth((ADVERSE_CURVATURE - curvature) / (ADVERSE_CURVATURE * 0.4));
        let hilly = smooth((self.biomes.scalar(distance, |biome| biome.hilliness) - 0.9) / 0.3);
        let noise = value_noise(self.seed ^ 0xadce, distance / 180.0);
        smooth((noise - 0.7) / 0.08) * fast * hilly
    }

    pub fn surface_nodes(&self, index: usize) -> [f32; 5] {
        let half = self.half_width(index);
        let rut = RUT_SPACING.min(half * 0.5);
        [-half, -rut, 0.0, rut, half]
    }

    fn undulation(&self, index: usize, t: f32, lateral: f32) -> f32 {
        let a = self.surface_row(index, lateral);
        let b = self.surface_row(index + 1, lateral);
        a + (b - a) * t
    }

    fn surface_row(&self, index: usize, lateral: f32) -> f32 {
        let half = self.half_width(index);
        let across = (lateral / half).clamp(-1.0, 1.0);
        self.undug_row(index, lateral) - self.mud_dip(index) * (1.0 - DIP_EDGE * across * across)
    }

    fn mud_dip(&self, index: usize) -> f32 {
        let distance = Self::distance(index);
        let muddy = self.biomes.scalar(distance, |biome| {
            f32::from(u8::from(biome.road == crate::art::Road::Mud))
        });
        if muddy < 0.5 || self.paved(index) || self.near_gap(index, SURFACE_GAP_CLEAR) {
            return 0.0;
        }
        let near_structure = (index.saturating_sub(2)..=index + 2)
            .any(|near| self.is_structure(near) || self.sample(near).smooth);
        if near_structure {
            return 0.0;
        }
        let grade = (self.elevation(distance + DIP_SPAN) - self.elevation(distance - DIP_SPAN))
            .abs()
            / (2.0 * DIP_SPAN);
        let level = smooth((DIP_GRADE - grade) / (DIP_GRADE * 0.4));
        smooth((value_noise(self.seed ^ 0xd1b0, distance / DIP_RUN) - DIP_THRESHOLD) / DIP_FADE)
            * DIP_DEPTH
            * level
    }

    pub fn mud_pool(&self, index: usize, _t: f32) -> Option<f32> {
        self.pool_level(index)
            .or_else(|| self.pool_level(index + 1))
    }

    fn pool_level(&self, index: usize) -> Option<f32> {
        if index < 2 || self.mud_dip(index) < DIP_WET {
            return None;
        }
        let mut first = index;
        while first > index.saturating_sub(POOL_REACH) && self.mud_dip(first - 1) >= DIP_WET {
            first -= 1;
        }
        if let Some(level) = self.pool_levels.borrow().get(&first) {
            return *level;
        }
        let mut last = index;
        while last < index + POOL_REACH && self.mud_dip(last + 1) >= DIP_WET {
            last += 1;
        }
        let height = |index: usize, lateral: f32| self.ground(index, 0.0, lateral);
        let lowest = (first..=last)
            .flat_map(|index| self.surface_nodes(index).map(|node| height(index, node)))
            .fold(f32::MAX, f32::min);
        let lip = (first..=last)
            .flat_map(|index| {
                let half = self.half_width(index);
                [height(index, -half), height(index, half)]
            })
            .chain([height(first - 1, 0.0), height(last + 1, 0.0)])
            .fold(f32::MAX, f32::min);
        let level = (lip > lowest + POOL_MIN_DEPTH).then_some(lowest + (lip - lowest) * DIP_FILL);
        self.pool_levels.borrow_mut().insert(first, level);
        level
    }

    fn undug_row(&self, index: usize, lateral: f32) -> f32 {
        let amplitude = self.road_traits(index).0;
        if amplitude <= 0.0 {
            return 0.0;
        }
        let near_structure = (index.saturating_sub(2)..=index + 2)
            .any(|near| self.is_structure(near) || self.sample(near).smooth);
        if near_structure || self.near_gap(index, SURFACE_GAP_CLEAR) {
            return 0.0;
        }
        let distance = Self::distance(index);
        let wave = |salt: u64| {
            (value_noise(self.seed ^ salt, distance / UNDULATION_SHORT) - 0.5)
                * UNDULATION_SHORT_HEIGHT
                + (value_noise(self.seed ^ salt ^ 0x77, distance / UNDULATION_LONG) - 0.5)
                    * UNDULATION_LONG_HEIGHT
        };
        let (left, right) = (wave(0x0d1a), wave(0x0d1b));
        let feature = |salt: u64, run: f32, threshold: f32, fade: f32| {
            smooth((value_noise(self.seed ^ salt, distance / run) - threshold) / fade)
        };
        let level = 1.0 - (self.mud_dip(index) / DIP_DEPTH).clamp(0.0, 1.0);
        let tilt = (value_noise(self.seed ^ 0x7117, distance / TILT_RUN) - 0.5)
            * 2.0
            * TILT_HEIGHT
            * level;
        let hump =
            feature(0x4a3b, ROAD_HUMP_RUN, ROAD_HUMP_THRESHOLD, ROAD_HUMP_FADE) * ROAD_HUMP_HEIGHT;
        let hump_side = value_noise(self.seed ^ 0x4a3c, distance / ROAD_HUMP_SIDE_RUN);
        let kick = feature(0x6b1c, KICK_RUN, KICK_THRESHOLD, KICK_FADE) * KICK_HEIGHT;
        let nodes = self.surface_nodes(index);
        let half = nodes[4];
        let height = |node: usize| {
            let across = nodes[node] / half * 0.5 + 0.5;
            let side_hump = hump
                * if hump_side < 0.5 {
                    1.0 - across
                } else {
                    across
                };
            let jitter = (crate::rng::hash_float(self.seed ^ 0x7a3e, index as u64, node as u64)
                - 0.5)
                * 2.0
                * SURFACE_JITTER;
            let rut = [0.0, -RUT_DEPTH, RUT_CROWN, -RUT_DEPTH, 0.0][node];
            amplitude
                * (left
                    + (right - left) * across
                    + jitter
                    + rut
                    + tilt * (across * 2.0 - 1.0)
                    + side_hump
                    + kick)
        };
        let lateral = lateral.clamp(-half, half);
        let segment = nodes[1..4]
            .iter()
            .take_while(|&&node| node < lateral)
            .count();
        let (from, to) = (nodes[segment], nodes[segment + 1]);
        let mix = ((lateral - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
        height(segment) + (height(segment + 1) - height(segment)) * mix
    }

    #[cfg(test)]
    pub fn surface_reach(amplitude: f32) -> f32 {
        amplitude
            * ((UNDULATION_SHORT_HEIGHT + UNDULATION_LONG_HEIGHT) * 0.5
                + SURFACE_JITTER
                + RUT_DEPTH.max(RUT_CROWN)
                + TILT_HEIGHT
                + ROAD_HUMP_HEIGHT
                + KICK_HEIGHT)
    }

    fn relief(&self, index: usize, t: f32, lateral: f32) -> f32 {
        let half = self.half_width(index);
        let shoulder = self.shoulder(index);
        let camber = self.camber(index) + (self.camber(index + 1) - self.camber(index)) * t;
        let beyond = ((lateral.abs() - shoulder) / CAMBER_FADE).clamp(0.0, 1.0);
        let banked = -lateral.clamp(-shoulder, shoulder)
            * camber
            * (1.0 - beyond * beyond * (3.0 - 2.0 * beyond));
        let edge = ((lateral.abs() - half) / (shoulder - half)).clamp(0.0, 1.0);
        let fade = 1.0 - edge * edge * (3.0 - 2.0 * edge);
        banked + self.undulation(index, t, lateral) * fade
    }

    pub fn washboard(&self, index: usize) -> f32 {
        let braking = self
            .upcoming_notes(index, 2)
            .filter(|note| {
                matches!(
                    note.kind,
                    NoteKind::Turn {
                        severity: 0..=3,
                        ..
                    }
                )
            })
            .map(|note| {
                let before = note.start as f32 - index as f32;
                (1.0 - (before / WASHBOARD_ZONE).abs()).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max);
        self.road_traits(index).1 * (0.3 + 0.7 * braking)
    }

    pub fn softness(&self, index: usize) -> f32 {
        let noise = value_noise(self.seed ^ 0x50f7, Self::distance(index) / 90.0);
        let patch = ((noise - SOFT_THRESHOLD) / 0.12).clamp(0.0, 1.0);
        self.road_traits(index).2 * patch * patch * (3.0 - 2.0 * patch)
    }

    pub fn snow_bank(&self, index: usize, lateral: f32) -> f32 {
        let distance = Self::distance(index);
        let snowy = self.biomes.scalar(distance, |biome| {
            f32::from(u8::from(biome.ground == crate::art::Ground::Snow))
        });
        if snowy <= 0.0 {
            return 0.0;
        }
        let side_key = if lateral < 0.0 { 0x5b01 } else { 0x5b02 };
        let noise = value_noise(self.seed ^ side_key, distance / SNOW_BANK_RUN);
        let present = ((noise - SNOW_BANK_GAPS) / 0.1).clamp(0.0, 1.0);
        let height = 0.75 + 0.5 * value_noise(self.seed ^ side_key ^ 0xff, distance / 12.0);
        snowy * present * present * (3.0 - 2.0 * present) * height * SNOW_BANK_HEIGHT
    }

    fn shape_height(&self, index: usize, lateral: f32) -> f32 {
        let distance = lateral.abs();
        let half = self.half_width(index);
        let shoulder = self.shoulder(index);
        if distance <= shoulder {
            return -((distance - half).max(0.0) * 0.12);
        }
        let beyond = distance - shoulder;
        let ditch = self.ditch(index, lateral) * Self::ditch_profile(beyond);
        let bank = self.bank(index, lateral);
        let t = (beyond / 25.0).min(1.6);
        let side_seed = self.seed ^ if lateral < 0.0 { 0x51de } else { 0x7a11 };
        let roughness = value_noise(side_seed, index as f32 * 0.35 + distance * 0.11) - 0.5;
        let character = self.character(index);
        let open = 1.0 - character.open * 0.7;
        let mut height = -0.24 + bank * t * open + roughness * t.min(1.0);
        height += character.cutting * (5.5 * smooth(beyond / 4.0) + beyond.min(12.0) * 0.15);
        height += character.gorge
            * (GORGE_HEIGHT * smooth(beyond / GORGE_WALL) + beyond.min(30.0) * GORGE_SLOPE);
        let crest = (beyond - RIDGE_VERGE).max(0.0);
        height -= character.ridge
            * (RIDGE_DROP * smooth(crest / RIDGE_FALL) + crest.min(40.0) * RIDGE_SLOPE);
        height += self.lane_bank(index, lateral) * smooth(beyond / LANE_RISE);
        height += self.snow_bank(index, lateral)
            * smooth(beyond / SNOW_BANK_RISE)
            * (1.0 - smooth((beyond - SNOW_BANK_TOP) / SNOW_BANK_FALL));
        height -= ditch;
        if character.ledge != 0.0 {
            let amount = character.ledge.abs();
            if character.ledge.signum() == lateral.signum() {
                height += amount * (8.0 * smooth(beyond / 3.0) + beyond.min(20.0) * 0.3);
            } else {
                height -= amount * (14.0 * smooth(beyond / 7.0) + beyond.min(40.0) * 0.25);
            }
        }
        if character.valley != 0.0 {
            let amount = character.valley.abs();
            if character.valley.signum() == lateral.signum() {
                height -= amount * 18.0 * smooth(beyond / 45.0);
            } else {
                height += amount * 5.0 * smooth(beyond / 25.0);
            }
        }
        height
    }

    pub fn lane_bank(&self, index: usize, lateral: f32) -> f32 {
        if index < DITCH_START_INDEX
            || !matches!(
                self.ground_at(index),
                crate::art::Ground::Grass
                    | crate::art::Ground::Wheat
                    | crate::art::Ground::Leaves
                    | crate::art::Ground::Earth
                    | crate::art::Ground::Jungle
            )
            || (index.saturating_sub(2)..=index + 2).any(|near| self.is_structure(near))
            || self.hedged(index, lateral.signum())
        {
            return 0.0;
        }
        let character = self.character(index);
        let rugged = character.cutting
            + character.gorge
            + character.ridge
            + character.ledge.abs()
            + character.valley.abs();
        let calm = 1.0 - smooth(rugged / 0.3);
        let distance = Self::distance(index);
        let side_key = if lateral < 0.0 { 0x1a4e } else { 0x1a4f };
        let present = smooth(
            (value_noise(self.seed ^ side_key, distance / LANE_RUN) - LANE_THRESHOLD) / LANE_FADE,
        );
        let height = LANE_HEIGHT.0
            + (LANE_HEIGHT.1 - LANE_HEIGHT.0)
                * value_noise(self.seed ^ side_key ^ 0x9, distance / LANE_VARY);
        calm * present * height
    }

    pub fn ditch(&self, index: usize, lateral: f32) -> f32 {
        if self.lane_bank(index, lateral) > 0.0 {
            return 0.0;
        }
        if index < DITCH_START_INDEX
            || self.ground_at(index) == crate::art::Ground::Earth
            || self.character(index).cutting > 0.0
            || self.character(index).gorge > 0.0
        {
            return 0.0;
        }
        if self.hedged(index, lateral.signum()) {
            return HEDGE_DITCH;
        }
        let side_key = if lateral < 0.0 { 0xd17c } else { 0xd17d };
        let noise = value_noise(self.seed ^ side_key, Self::distance(index) / DITCH_LENGTH);
        let amount = ((noise - DITCH_THRESHOLD) / DITCH_FADE).clamp(0.0, 1.0);
        DITCH_DEPTH * amount * amount * (3.0 - 2.0 * amount)
    }

    fn ditch_profile(beyond: f32) -> f32 {
        let across = (beyond - DITCH_OFFSET) / DITCH_WIDTH;
        if (0.0..=1.0).contains(&across) {
            (across * std::f32::consts::PI).sin()
        } else {
            0.0
        }
    }

    pub fn drawn_lateral(&self, index: usize, offset: f32) -> f32 {
        let sample = self.sample(index);
        if offset.abs() > self.shoulder(index) {
            offset.signum() * offset.abs().min(sample.fold(offset))
        } else {
            offset
        }
    }

    pub fn ground(&self, index: usize, t: f32, lateral: f32) -> f32 {
        let road = self.elevation(Self::distance(index) + t * SAMPLE);
        let side_a = self.shape_height(index, lateral);
        let side_b = self.shape_height(index + 1, lateral);
        let smooth = t * t * (3.0 - 2.0 * t);
        road + side_a + (side_b - side_a) * smooth + self.relief(index, t, lateral)
    }

    pub fn upcoming_notes(&self, index: usize, count: usize) -> impl Iterator<Item = &PaceNote> {
        let first = self.notes.partition_point(|note| note.end <= index);
        self.notes[first..].iter().take(count)
    }

    pub fn is_checkpoint(index: usize) -> bool {
        index > 0 && index.is_multiple_of(CHECKPOINT_SPACING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_seed() {
        let mut a = Track::new(42);
        let mut b = Track::new(42);
        a.ensure(2000);
        b.ensure(2000);
        assert_eq!(a.samples.len(), b.samples.len());
        assert_eq!(a.samples[1500].x, b.samples[1500].x);
        assert_eq!(a.notes, b.notes);
    }

    #[test]
    fn fords_flood_the_road_and_carve_a_channel() {
        let mut track = Track::new(6);
        track.ensure(6000);
        assert!(track.fords.len() > 3, "{}", track.fords.len());
        for ford in &track.fords {
            let crossing = ford.path[ford.crossing];
            let (x, z, level) = (crossing.x, crossing.z, crossing.surface);
            let road = track.terrain(x, z).road.unwrap();
            let road_y = track.ground(road.index, road.t, 0.0);
            assert!(level > road_y + 0.1, "{} {level} {road_y}", road.index);
            let surface = if ford.frozen {
                track.ice_at(x, z)
            } else {
                track.water_at(x, z)
            };
            assert_eq!(surface, Some(level));
            assert!(ford.path.len() > 4);
            for point in ford.path.iter().skip(ford.crossing + 3) {
                let bed = track.terrain(point.x, point.z).height;
                assert!(bed < point.surface, "{bed} {}", point.surface);
            }
            for pair in ford.path[ford.crossing..].windows(2) {
                assert!(pair[1].surface <= pair[0].surface);
            }
            for pair in ford.path[..=ford.crossing].windows(2) {
                assert!(pair[1].surface <= pair[0].surface);
            }
            assert!(track
                .notes
                .iter()
                .any(|note| matches!(note.kind, NoteKind::Ford | NoteKind::Ice)
                    && note.end <= road.index + 1));
        }
    }

    #[test]
    fn puddles_sit_on_the_road() {
        let mut track = Track::new(5);
        track.ensure(4000);
        let puddles: Vec<(usize, Puddle)> = (0..3900)
            .filter_map(|index| track.puddle(index).map(|puddle| (index, puddle)))
            .collect();
        assert!(puddles.len() > 10);
        for (index, puddle) in puddles {
            let (_, _, lateral) = track.locate(puddle.x, puddle.z, index);
            assert!(lateral.abs() <= track.half_width(index) + 0.01);
            assert!(track.puddle_at(index, puddle.x, puddle.z).is_some());
        }
    }

    #[test]
    fn samples_are_evenly_spaced() {
        let mut track = Track::new(7);
        track.ensure(3000);
        for pair in track.samples.windows(2) {
            let distance =
                ((pair[1].x - pair[0].x).powi(2) + (pair[1].z - pair[0].z).powi(2)).sqrt();
            assert!((distance - SAMPLE).abs() < 0.01, "{distance}");
        }
    }

    #[test]
    fn notes_are_ordered_and_called() {
        let mut track = Track::new(3);
        track.ensure(3000);
        assert!(track.notes.len() > 50);
        if let Some(pair) = track
            .notes
            .windows(2)
            .find(|pair| pair[0].start > pair[1].start)
        {
            panic!("{:?}", pair);
        }
        assert!(track
            .notes
            .iter()
            .any(|note| note.call().starts_with("HAIRPIN")));
        assert!(track
            .notes
            .iter()
            .any(|note| note.modifiers().contains("TIGHTENS")));
    }

    #[test]
    fn terrain_sinks_before_reaching_nearby_road() {
        let mut track = Track::new(5);
        track.ensure(4000);
        let narrowed = track
            .samples
            .iter()
            .filter(|s| s.clearance.iter().any(|&c| c < MAX_TERRAIN))
            .count();
        assert!(narrowed > 0);
        for (index, sample) in track.samples.iter().enumerate() {
            for (other_index, other) in track.samples.iter().enumerate() {
                if other_index.abs_diff(index) <= LOCAL_SAMPLES {
                    continue;
                }
                let (dx, dz) = (other.x - sample.x, other.z - sample.z);
                let (rx, rz) = sample.right();
                let (fx, fz) = sample.forward();
                let lateral = dx * rx + dz * rz;
                if (dx * fx + dz * fz).abs() < 2.0
                    && lateral.abs() > MIN_CLEARANCE * 2.0
                    && lateral.abs() < MAX_TERRAIN
                {
                    assert!(
                        sample.clearance(lateral) <= lateral.abs() * 0.5 + 0.01
                            && sample.sink(lateral) < -1.0,
                        "sample {index} side reaches road {other_index}"
                    );
                }
            }
        }
    }

    #[test]
    fn terrain_never_folds_inside_a_bend() {
        let mut track = Track::new(3);
        track.ensure(3000);
        for (index, sample) in track
            .samples
            .iter()
            .enumerate()
            .take(track.samples.len() - 1)
        {
            if sample.curvature.abs() < 1e-3 {
                continue;
            }
            let inside = if sample.curvature > 0.0 { 1.0 } else { -1.0 };
            let reach = sample.fold(inside).min(MAX_TERRAIN);
            assert!(
                reach * sample.curvature.abs() < 0.75,
                "sample {index} inside reach {reach} radius {}",
                1.0 / sample.curvature.abs()
            );
        }
    }

    #[test]
    fn stage_characters_vary_and_stay_drivable() {
        let mut track = Track::new(21);
        track.ensure(5000);
        let characters: Vec<Character> = (0..5000).map(|index| track.character(index)).collect();
        assert!(characters.iter().any(|c| c.ledge.abs() > 0.99));
        assert!(characters.iter().any(|c| c.cutting > 0.99));
        assert!(characters.iter().any(|c| c.forest > 0.99));
        assert!(characters.iter().any(|c| c.valley.abs() > 0.99));
        assert!(characters.iter().any(|c| c.ridge > 0.99));
        assert!(characters.iter().any(|c| c.gorge > 0.99));
        for index in 0..5000 {
            let half = track.half_width(index);
            assert!((3.0..=ROAD_HALF).contains(&half));
            for side in [-1.0f32, 1.0] {
                let boundary = track.boundary(index, side);
                assert!(
                    boundary >= half + 2.0 && boundary <= BOUNDARY + 0.01,
                    "{index} {boundary}"
                );
            }
        }
    }

    #[test]
    fn terrain_matches_road_and_is_continuous() {
        let mut track = Track::new(12);
        track.ensure(1500);
        for index in (60..1400).step_by(37) {
            let sample = track.sample(index);
            if track.is_structure(index)
                || track.near_gap(index, 1)
                || track.tunnel_hill(sample.x, sample.z)
            {
                continue;
            }
            let terrain = track.terrain(sample.x, sample.z);
            assert!(
                (terrain.height - track.ground(index, 0.0, 0.0)).abs() < 0.05,
                "road height mismatch at {index}"
            );
        }
        let mut worst = (0.0f32, 0usize, 0.0f32);
        for index in (100..1300).step_by(23) {
            for side in [-1.0f32, 1.0] {
                let start = track.sample(index);
                let (rx, rz) = start.right();
                let mut previous = track.terrain(start.x, start.z).height;
                let mut was_cliff = track.tunnel_hill(start.x, start.z);
                for step in 1..300 {
                    let lateral = side * step as f32 * 0.5;
                    let (x, z) = (start.x + rx * lateral, start.z + rz * lateral);
                    let height = track.terrain(x, z).height;
                    let cliff = track.tunnel_hill(x, z)
                        || track.structure_at(x, z, 6.0).is_some()
                        || track
                            .ravines
                            .iter()
                            .any(|ravine| Track::ravine_profile(ravine, x, z).is_some())
                        || track
                            .dams
                            .iter()
                            .any(|dam| track.dam_profile(dam, x, z).is_some());
                    let jump = if cliff || was_cliff {
                        0.0
                    } else {
                        (height - previous).abs()
                    };
                    was_cliff = cliff;
                    let jump = if lateral.abs() < 14.0 {
                        jump * 0.5
                    } else {
                        jump
                    };
                    if jump > worst.0 {
                        worst = (jump, index, lateral);
                    }
                    previous = height;
                }
            }
        }
        assert!(worst.0 < 2.5, "worst step {worst:?}");
    }

    #[test]
    fn stages_only_cross_on_bridges() {
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            let samples = &track.samples;
            let near_deck = |index: usize| {
                (index.saturating_sub(8)..(index + 8).min(samples.len()))
                    .any(|near| samples[near].deck)
            };
            for (index, sample) in samples.iter().enumerate().step_by(3) {
                for (other_index, other) in samples
                    .iter()
                    .enumerate()
                    .take(index.saturating_sub(40))
                    .step_by(2)
                {
                    let distance = (other.x - sample.x).hypot(other.z - sample.z);
                    if distance > 20.0 {
                        continue;
                    }
                    let rise = sample.y - other.y;
                    let bridged = (rise.abs() > DECK_RISE || distance > 12.0)
                        && (near_deck(index) || near_deck(other_index));
                    assert!(
                        bridged,
                        "seed {seed}: sample {index} within {distance:.1} m of {other_index}, rise {rise:.1}"
                    );
                    if distance < 10.0 {
                        let upper = if rise > 0.0 { sample } else { other };
                        assert!(upper.deck, "seed {seed}: crossing at {index} has no deck");
                    }
                }
            }
        }
    }

    #[test]
    fn ravines_and_tunnels_are_bridged_and_covered() {
        let (mut ravines, mut tunnels) = (0, 0);
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            ravines += track.ravines.iter().filter(|ravine| !ravine.jump).count();
            tunnels += track.tunnels.len();
            for ravine in track.ravines.iter().filter(|ravine| !ravine.jump) {
                let (x, z) = (ravine.x, ravine.z);
                let terrain = track.terrain(x, z).height;
                assert!(terrain < ravine.road_y - ravine.depth * 0.6, "{terrain}");
                let (deck, road) = track.surface(x, z, ravine.road_y + 0.5);
                assert!(
                    road.is_some() && (deck - ravine.road_y).abs() < 1.0,
                    "{deck}"
                );
            }
            for river in &track.rivers {
                for point in &river.path {
                    let near_road = track
                        .terrain(point.x, point.z)
                        .road
                        .is_some_and(|road| road.distance < track.shoulder(road.index) + 6.0);
                    if near_road {
                        continue;
                    }
                    let ground = track.terrain(point.x, point.z).height;
                    assert!(ground < point.surface, "{ground} {}", point.surface);
                }
            }
            for tunnel in &track.tunnels {
                for index in tunnel.start + 1..tunnel.end - 1 {
                    let sample = track.samples[index];
                    let cover = if matches!(tunnel.style, TunnelStyle::Gallery(_)) {
                        f32::MAX
                    } else {
                        track.terrain(sample.x, sample.z).height
                    };
                    assert!(
                        cover > sample.y + TUNNEL_HEIGHT,
                        "seed {seed} {index}: {cover} {}",
                        sample.y
                    );
                    let (inside, _) = track.surface(sample.x, sample.z, sample.y + 0.5);
                    assert!(
                        (inside - sample.y).abs() < 0.6,
                        "seed {seed} {index}: {inside}"
                    );
                }
            }
        }
        eprintln!("ravines {ravines} tunnels {tunnels}");
        assert!(ravines > 3 && tunnels > 3, "{ravines} {tunnels}");
    }

    #[test]
    fn canyon_gaps_are_open_and_recover_before_the_lip() {
        let mut gaps = 0;
        for seed in 0..16u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            let lips: Vec<usize> = (1..3900)
                .filter(|&index| track.samples[index].gap && !track.samples[index - 1].gap)
                .map(|index| index - 1)
                .collect();
            for lip in lips {
                gaps += 1;
                let landing = (lip + 1..)
                    .find(|&index| !track.samples[index].gap)
                    .unwrap();
                let (a, b) = (track.samples[lip], track.samples[landing]);
                assert!(a.y - b.y >= GAP_DROP - 0.01, "seed {seed} {lip}");
                for index in [lip, landing] {
                    let sample = track.samples[index];
                    let terrain = track.terrain(sample.x, sample.z).height;
                    assert!((terrain - sample.y).abs() < 0.3, "seed {seed} {index}");
                }
                let (mx, mz) = ((a.x + b.x) * 0.5, (a.z + b.z) * 0.5);
                let floor = track.terrain(mx, mz).height;
                assert!(
                    floor < b.y - GAP_DEPTH.0 * 0.6,
                    "seed {seed} {lip}: {floor}"
                );
                assert!(track.recovery_index(lip + 1) + GAP_RUN_UP <= lip);
                assert!(track.obstacle(lip, 1.0).is_none() && track.puddle(lip + 1).is_none());
                assert!(track
                    .notes
                    .iter()
                    .any(|note| note.kind == NoteKind::Gap && note.end == lip));
            }
        }
        assert!(gaps >= 5, "{gaps}");
    }

    #[test]
    fn switchbacks_climb_on_hairpins_without_crossing() {
        let (mut count, mut descents) = (0, 0);
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            for &(first, last) in track.switchbacks.iter().filter(|span| span.1 < 3900) {
                count += 1;
                let hairpins = track
                    .notes
                    .iter()
                    .filter(|note| note.start >= first && note.end <= last)
                    .filter(|note| matches!(note.kind, NoteKind::Turn { severity: 0, .. }))
                    .count();
                assert!(hairpins >= 3, "seed {seed} {first}: {hairpins}");
                let rise = track.samples[last].y - track.samples[first].y;
                assert!(rise.abs() > 15.0, "seed {seed} {first}: {rise}");
                descents += usize::from(rise < 0.0);
                for a in first..last {
                    let sample = track.samples[a];
                    assert!(!sample.deck && !sample.tunnel, "seed {seed} {a}");
                    let grade = (track.samples[a + 1].y - sample.y).abs() / SAMPLE;
                    assert!(grade < 0.2, "seed {seed} {a}: {grade}");
                    for other in track.samples[..last].iter().skip(a + PLAN_LOCAL) {
                        let distance = (other.x - sample.x).hypot(other.z - sample.z);
                        assert!(distance > HAIRPIN_RADIUS * 1.4, "seed {seed} {a}");
                    }
                }
            }
        }
        assert!(count >= 5, "{count}");
        assert!(descents > 0 && descents < count, "{descents} of {count}");
    }

    #[test]
    fn streams_do_not_hang_above_the_ground() {
        for seed in 0..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for stream in track.rivers.iter().chain(&track.fords) {
                for pair in stream.path.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let length = (b.x - a.x).hypot(b.z - a.z).max(1e-3);
                    let (nx, nz) = (-(b.z - a.z) / length, (b.x - a.x) / length);
                    for side in [-1.0f32, 1.0] {
                        let reach = side * a.width * 2.0;
                        let (x, z) = (a.x + nx * reach, a.z + nz * reach);
                        if let Some(level) = track.water_at(x, z) {
                            let depth = level - track.terrain(x, z).height;
                            assert!(
                                depth < 5.0,
                                "seed {seed} stream {}: {depth}",
                                stream.crossing
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn lakes_lie_beside_the_road_and_hold_their_water() {
        let mut count = 0;
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            for lake in &track.lakes {
                count += 1;
                for (index, point) in lake.path.iter().enumerate() {
                    if point.width > 8.0 {
                        let surface = track
                            .water_at(point.x, point.z)
                            .or(track.ice_at(point.x, point.z));
                        assert!(surface.is_some_and(|level| (level - lake.level).abs() < 0.01));
                    }
                    let before = lake.path[index.saturating_sub(1)];
                    let after = lake.path[(index + 1).min(lake.path.len() - 1)];
                    let (dx, dz) = (after.x - before.x, after.z - before.z);
                    let length = dx.hypot(dz);
                    for side in [-1.0f32, 1.0] {
                        let reach = (point.width + 1.5) * side / length;
                        let (x, z) = (point.x + dz * reach, point.z - dx * reach);
                        if track.in_lake(x, z) || track.in_stream(x, z) {
                            continue;
                        }
                        let rim = track.terrain(x, z).height;
                        assert!(rim > lake.level - 0.3, "seed {seed}: {rim} {}", lake.level);
                    }
                }
                for (index, sample) in track.samples.iter().enumerate() {
                    for lateral in [-ROAD_HALF, 0.0, ROAD_HALF] {
                        let (x, z) = sample.offset(lateral);
                        assert!(!track.in_lake(x, z), "seed {seed}: road {index} in lake");
                    }
                }
            }
        }
        assert!(count >= 5, "{count}");
    }

    #[test]
    fn roads_bank_into_bends_and_some_bends_are_off_camber() {
        let (mut banked, mut adverse) = (0, 0);
        for seed in 0..8u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for index in 60..2900 {
                let curvature = track.sample(index).curvature;
                let half = track.half_width(index);
                let outside = track.side_height(index, -curvature.signum() * half);
                let inside = track.side_height(index, curvature.signum() * half);
                if curvature.abs() < 1e-4 {
                    assert!(track.camber(index).abs() < 1e-3);
                } else if track.adverse(index) < 0.01 && curvature.abs() > 0.03 {
                    banked += 1;
                    let tilt = track.camber(index) * curvature.signum();
                    assert!(
                        tilt > 0.03 && tilt <= CAMBER_MAX,
                        "seed {seed} {index}: {tilt}"
                    );
                    let undulation = Track::surface_reach(track.road_traits(index).0) * 2.0;
                    assert!(outside > inside - undulation, "seed {seed} {index}");
                } else if track.adverse(index) > 0.99 && curvature.abs() > 0.008 {
                    adverse += 1;
                    assert!(track.camber(index) * curvature.signum() < 0.0);
                }
            }
        }
        assert!(banked > 100 && adverse > 10, "{banked} {adverse}");
    }

    #[test]
    fn loose_surfaces_undulate_while_tarmac_stays_smooth() {
        let (mut tarmac, mut loose, mut soft, mut biggest) = (0, 0, 0, 0.0f32);
        for seed in 0..8u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for index in 60..2900 {
                let (undulates, washboard, softness) = track.road_traits(index);
                let bump = track.undulation(index, 0.0, 0.0);
                biggest = biggest.max(bump.abs());
                if undulates == 0.0 {
                    tarmac += 1;
                    assert_eq!(bump, 0.0);
                    assert_eq!(track.washboard(index), 0.0);
                    assert_eq!(track.softness(index), 0.0);
                } else if !track.is_structure(index) && bump.abs() > 0.02 {
                    loose += 1;
                }
                assert!(track.washboard(index) <= washboard + 1e-6);
                assert!(track.softness(index) <= softness + 1e-6);
                if track.softness(index) > 0.5 {
                    soft += 1;
                }
            }
        }
        assert!(
            tarmac > 100 && loose > 1000 && soft > 50,
            "{tarmac} {loose} {soft}"
        );
        assert!(biggest <= Track::surface_reach(1.2) + 1e-4, "{biggest}");
    }

    #[test]
    fn yumps_come_in_rhythmic_runs() {
        let mut runs = 0;
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for note in track.notes.clone() {
                let NoteKind::Yumps(count) = note.kind else {
                    continue;
                };
                runs += 1;
                assert!((3..=5).contains(&count));
                let heights: Vec<f32> = (note.start * 4..=(note.end + 2) * 4)
                    .map(|step| track.elevation(step as f32))
                    .collect();
                let crests = heights
                    .windows(3)
                    .filter(|w| w[1] > w[0] && w[1] >= w[2])
                    .count();
                assert!(crests >= count as usize, "seed {seed}: {crests} of {count}");
            }
        }
        assert!(runs >= 5, "{runs}");
    }

    #[test]
    fn snow_banks_line_snow_roads_only() {
        let mut lined = 0;
        for seed in 0..8u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for index in (60..2900).step_by(3) {
                let snowy = track.ground_at(index) == crate::art::Ground::Snow;
                for side in [-1.0f32, 1.0] {
                    let bank = track.snow_bank(index, side);
                    let (a, b, _) = track
                        .biomes
                        .mix(Track::distance(index), |biome| biome.ground);
                    let snow_free = a != crate::art::Ground::Snow && b != crate::art::Ground::Snow;
                    if snow_free {
                        assert_eq!(bank, 0.0, "seed {seed} {index}");
                    }
                    if snowy && bank > 1.0 {
                        lined += 1;
                    }
                }
            }
        }
        assert!(lined > 50, "{lined}");
    }

    #[test]
    fn dams_hold_reservoirs_above_a_valley() {
        let (mut dams, mut causeways) = (0, 0);
        for seed in 0..40u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            causeways += track
                .lakes
                .windows(2)
                .filter(|pair| pair[0].shore == pair[1].shore)
                .count();
            for dam in track.dams.clone() {
                dams += 1;
                assert!(track
                    .notes
                    .iter()
                    .any(|note| note.kind == NoteKind::Dam && note.end == dam.first));
                let middle = (dam.first + dam.last) / 2;
                let sample = track.sample(middle);
                let (x, z) = sample.offset(dam.side * (track.shoulder(middle) + 12.0));
                let valley = track.terrain(x, z).height;
                assert!(
                    valley < dam.road_y - dam.depth * 0.7,
                    "seed {seed}: {valley}"
                );
                let (x, z) = sample.offset(-dam.side * (track.shoulder(middle) + 12.0));
                let level = track.water_at(x, z).or(track.ice_at(x, z));
                assert!(
                    level.is_some_and(|level| level < sample.y - 1.0),
                    "seed {seed}"
                );
                for index in dam.first..=dam.last {
                    for side in [-1.0f32, 1.0] {
                        let parapet = track.obstacle(index, side).unwrap();
                        assert!(parapet.lateral.abs() > track.half_width(index));
                    }
                }
            }
        }
        assert!(dams >= 3 && causeways >= 3, "{dams} {causeways}");
    }

    #[test]
    fn rock_arches_leave_the_road_clear() {
        let mut arches = 0;
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            for &arch in &track.arches {
                arches += 1;
                assert_eq!(track.ground_at(arch), crate::art::Ground::Earth);
                assert!(track
                    .notes
                    .iter()
                    .any(|note| note.kind == NoteKind::Arch && note.end + 2 == arch));
                for side in [-1.0f32, 1.0] {
                    let leg = track.obstacle(arch, side).unwrap();
                    assert!(leg.rock && leg.lateral.abs() > track.shoulder(arch));
                }
            }
        }
        assert!(arches >= 3, "{arches}");
    }

    #[test]
    fn streams_pass_over_low_roads_on_tunnels() {
        let mut culverts = 0;
        for seed in 0..20u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            culverts += track
                .tunnels
                .iter()
                .filter(|tunnel| tunnel.cover != TUNNEL_COVER)
                .count();
            for ford in track.fords.iter().chain(&track.rivers) {
                for point in &ford.path {
                    let Some(road) = track.terrain_raw(point.x, point.z).road else {
                        continue;
                    };
                    if road.distance > point.width + track.half_width(road.index)
                        || track.is_tunnel(road.index)
                    {
                        continue;
                    }
                    let above = point.surface - point.depth - track.ground(road.index, road.t, 0.0);
                    assert!(
                        above < CULVERT_MIN + 0.5,
                        "seed {seed} road {}: {above}",
                        road.index
                    );
                }
            }
        }
        eprintln!("culverts {culverts}");
    }

    #[test]
    fn streams_meander_widen_at_bends_and_step_down_in_falls() {
        let (mut bends, mut falls, mut points) = (0, 0, 0);
        for seed in 0..12u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            for stream in track.fords.iter().chain(&track.rivers) {
                for pair in stream.path.windows(2) {
                    assert!(pair[1].surface <= pair[0].surface + 1e-4, "seed {seed}");
                    assert!(pair[1].phase >= pair[0].phase, "seed {seed}");
                }
                for point in &stream.path {
                    points += 1;
                    if point.bend.abs() > 0.5 {
                        bends += 1;
                        let ground = track.terrain(point.x, point.z).height;
                        assert!(ground < point.surface, "seed {seed}: {ground}");
                    }
                }
                for fall in &stream.falls {
                    falls += 1;
                    assert!(fall.top > fall.bottom);
                }
            }
        }
        eprintln!("bends {bends} of {points}, falls {falls}");
        assert!(
            bends * 20 > points && falls >= 10,
            "{bends} {points} {falls}"
        );
    }

    #[test]
    fn water_stays_inside_its_banks() {
        for seed in 0..8u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for stream in track.fords.iter().chain(&track.rivers) {
                let path = &stream.path;
                for index in 1..path.len() - 1 {
                    let (before, point, after) = (path[index - 1], path[index], path[index + 1]);
                    let (dx, dz) = (after.x - before.x, after.z - before.z);
                    let length = dx.hypot(dz).max(1e-3);
                    for side in [-1.0f32, 1.0] {
                        let reach = (point.width + 2.5) * side / length;
                        let (x, z) = (point.x + dz * reach, point.z - dx * reach);
                        let ground = track.terrain(x, z).height;
                        let inside = track
                            .water_surface(x, z, track.terrain(x, z).road)
                            .is_some_and(|water| water.level > ground);
                        assert!(
                            !inside || track.riverbed(x, z),
                            "seed {seed}: water spilled at {x} {z}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn humpback_bridges_arch_over_streams() {
        let mut count = 0;
        for seed in 0..16u64 {
            let mut track = Track::new(seed);
            track.ensure(4000);
            for hump in &track.humpbacks {
                count += 1;
                let middle = (hump.first + hump.last) / 2;
                let sample = track.sample(middle);
                assert!(track.is_deck(middle), "seed {seed}");
                assert!(hump.crown > hump.spring + 1.0, "seed {seed}");
                let water = track
                    .water_at(hump.x, hump.z)
                    .or(track.ice_at(hump.x, hump.z))
                    .unwrap_or(f32::MIN);
                assert!(water < sample.y - 2.0, "seed {seed}: {water} {}", sample.y);
                let (deck, road) = track.surface(sample.x, sample.z, sample.y + 0.5);
                assert!(
                    road.is_some() && (deck - sample.y).abs() < 0.3,
                    "seed {seed}"
                );
                assert!(track.notes.iter().any(|note| matches!(
                    note.kind,
                    NoteKind::Humpback | NoteKind::Bridge
                ) && note.end.abs_diff(middle) < 8));
            }
        }
        assert!(count >= 5, "{count}");
    }

    #[test]
    fn tunnels_come_in_several_styles() {
        let mut styles = [0; 4];
        for seed in 0..20u64 {
            let mut track = Track::new(seed);
            track.ensure(5000);
            for tunnel in &track.tunnels {
                let slot = match tunnel.style {
                    TunnelStyle::Square => 0,
                    TunnelStyle::Arched => 1,
                    TunnelStyle::Hewn => 3,
                    TunnelStyle::Gallery(open) => {
                        let middle = (tunnel.start + tunnel.end) / 2;
                        let sample = track.sample(middle);
                        let half = track.half_width(middle);
                        let (hx, hz) = sample.offset(-open * (half + 8.0));
                        let (ox, oz) = sample.offset(open * (half + 8.0));
                        assert!(
                            track.terrain(hx, hz).height > track.terrain(ox, oz).height + 2.0,
                            "seed {seed} gallery at {middle} is not on a hillside"
                        );
                        2
                    }
                };
                if matches!(tunnel.style, TunnelStyle::Arched | TunnelStyle::Hewn) {
                    assert!(tunnel.cover >= ARCHED_COVER);
                }
                styles[slot] += 1;
            }
        }
        assert!(styles.iter().all(|&count| count >= 3), "{styles:?}");
    }

    #[test]
    fn locate_recovers_lateral_offset() {
        let track = Track::new(11);
        let sample = track.sample(120);
        let (x, z) = sample.offset(3.0);
        let (index, t, lateral) = track.locate(x, z, 115);
        assert!(index == 120 || index == 119, "{index}");
        assert!((lateral - 3.0).abs() < 0.3, "{lateral}");
        assert!((0.0..=1.0).contains(&t));
    }
}
