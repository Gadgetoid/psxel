use psxel_math::{Mat3Fx12, Vec3i16};
use psxel_prim::{BlendMode, Primitive, Vertex};
use psxel_vram::Vram;

use crate::art::{tiled, Art, Ground, Road};
use crate::biome::{lerp_rgb, scale_rgb, Horizon, Prop, Rgb, Weather, BIOMES};
use crate::blend::{Choice, Kind};
use crate::landscape::{FOREST_HAZE, GROUND_BIAS as LANDSCAPE_BIAS, RAINFOREST_SIZE};
use crate::render::{
    fog_amount, screen_quad, units, world_to_psx, Camera, Point, Renderer, Surface, OT_SIZE,
    PROJECTION_H, SCREEN_HEIGHT, SCREEN_WIDTH, UNITS_PER_METER,
};
use crate::rng::{hash, hash_float, value_noise, Rng};
use crate::signs::road_sign;
use crate::sprites::band_image;
use crate::structure::{
    along, lit as structure_lit, road_path, stack_rank, straight_path, Frame, Kit, Knot, Local,
    Shape, Sweep, CLIFF_TEXELS, CLIFF_TILE,
};
use crate::textures::{fog_band, Atlas, Image};
use crate::track::{
    NoteKind, Obstacle, Piece, PieceKind, RoadPoint, Track, TunnelStyle, ARCH_CLEARANCE, ARCH_LEG,
    ARCH_RISE, ROAD_HALF, SAMPLE, STRUCTURE_KERB, TUNNEL_HEIGHT, TUNNEL_ROOF_HALF,
};
use crate::water::{Corner, Waters, WATER_LIFT};

pub const VIEW_SAMPLES: usize = 68;
const BEHIND_SAMPLES: usize = 3;
const VIEW_MARGIN: f32 = 12.0;
const TEXTURED_SAMPLES: usize = 24;
const CHUNK: usize = 8;
const SIGN_WIDTH: f32 = 1.3;
const SIGN_TEXELS: f32 = 48.0;
const SIGN_MOUNT: f32 = 1.5;
const SIGN_POST: f32 = 0.16;
const SIGN_SETBACK: f32 = 0.8;
const TREELINE_INSIDE: f32 = 5.0;
const TRUNK_CHANCE: f32 = 0.18;
const FRINGE_NEAR: f32 = 1.5;
const FRINGE_SPREAD: f32 = 2.5;
const FRINGE_CLEAR: f32 = 0.8;
pub const FRINGE_SCALE: f32 = 0.9;
const TRUNK_PROUD: f32 = 0.6;
const TRUNK_ABOVE: f32 = 4.0;
const TRUNK_RADIUS: (f32, f32) = (0.45, 0.95);
const TRUNK_SIDES: usize = 6;
const TRUNK_TEXELS: f32 = 6.0;
const TREELINE_CROWNS: f32 = 0.5;
const TREELINE_FRONT: f32 = 0.45;
const TREELINE_CROWN_SINK: f32 = 0.15;
const CANOPY_CLOSE: f32 = 0.82;
const CANOPY_MIN_HEIGHT: f32 = 12.0;
const CANOPY_HEIGHT: f32 = 15.0;
const CANOPY_SPRING: f32 = 5.0;
const CANOPY_CROWN: f32 = 13.0;
const CANOPY_TOP: f32 = 26.0;
const CANOPY_STEPS: usize = 8;
const CANOPY_FACE: f32 = 1.5;
const CANOPY_FACE_TEXELS: f32 = 6.0;
const CANOPY_FACE_SHADE: Rgb = [72, 80, 72];
const CANOPY_LUMP: f32 = 9.0;
const CANOPY_BIAS: i32 = -4;
const CANOPY_TUCK: f32 = 9.0;
const CANOPY_RUN: usize = 6;
const CANOPY_TEXELS: f32 = 3.0;
const CANOPY_SHADE: Rgb = [70, 80, 70];
const SHAFT_CHANCE: f32 = 0.22;
const SHAFT_PATCH: f32 = 11.0;
const SHAFT_SPREAD: f32 = 8.0;
const SHAFT_PATCH_EDGE: f32 = 0.6;
const SHAFT_STRENGTH: f32 = 0.45;
const SHAFT_COLOR: [f32; 3] = [255.0, 240.0, 190.0];
const SHAFT_TOP_WIDTH: f32 = 0.8;
const SHAFT_BOTTOM_WIDTH: f32 = 1.6;
const TREELINE_VINES: f32 = 0.45;
const VINE_HEIGHT: f32 = 4.0;
const PRECIPITATION_DROPS: usize = 240;
const PRECIPITATION_RADIUS: f32 = 24.0;
const STORM_DROPS: f32 = 1.4;
const BACKDROP_BAND: f32 = 2.0;
const DUST_STORM_HAZE: f32 = 60.0;
const GUST_COUNT: usize = 60;
const GUST_RADIUS: f32 = 30.0;
const GUST_BASE: f32 = 5.0;
const GUST_STORM: f32 = 13.0;
const GUST_WIND: (f32, f32) = (0.8, 0.6);
const GUST_GROWTH: f32 = 1.4;
const GUST_GLOW: f32 = 1.6;
const BACKDROP_STORM_BANDS: f32 = 4.0;
const RAIN_FALL: f32 = 9.0;
const STORM_FALL: f32 = 7.0;
const STRIP_BIAS: i32 = 160;
const WATER_BIAS: i32 = -250;
const BEAM_STRENGTH: f32 = 0.5;
const SINGLE_TRACK_HALF: f32 = 3.7;
const PUDDLE_TEXELS: f32 = 12.0;
const ICE_SHADE: [f32; 3] = [0.62, 0.78, 1.0];
const TUNNEL_DARK: f32 = 0.22;
const PORTAL_HALF: f32 = TUNNEL_ROOF_HALF;
const FACADE_TEXELS: f32 = 8.0;
const ROOF_TEXELS: f32 = 8.0;
const PARAPET: f32 = 0.9;
const FASCIA: f32 = 1.1;
const PIER_SPACING: usize = 4;
const PIER_HALF: f32 = 0.45;
const PIER_SINK: f32 = 0.3;
const PARAPET_THICKNESS: f32 = 0.3;
const STONE_TEXELS: f32 = 24.0;
const WALL_SINK: f32 = 0.3;
const BARRIER_TOP: f32 = 0.85;
const BARRIER_BOTTOM: f32 = 0.4;
const BARRIER_TEXELS: f32 = 15.0;
const BARRIER_POST: Rgb = [150, 150, 150];
const PORTAL_TEXELS: f32 = 12.0;
const PIER_TEXELS: f32 = 8.0;
const PUDDLE_DRIFT: f32 = 2.0;
const PUDDLE_SHEEN: f32 = 1.4;
const SOFT_SHADE: f32 = 0.25;
const ARCH_SPRING: f32 = 3.2;
const ARCH_CROWN: f32 = 6.2;
const ARCH_SEGMENTS: usize = 8;
const HEWN_SPRING: f32 = 2.2;
const HEWN_CROWN: f32 = 6.0;
const HEWN_JITTER: f32 = 0.7;
const HEWN_LIP: f32 = 0.6;
const HEWN_LIP_WIDTH: f32 = 1.4;
const HEWN_LIP_PROUD: f32 = 0.3;
const HEWN_LIP_SHADE: f32 = 1.2;
const FACADE_WING: f32 = 5.0;
const FACADE_DEPTH: f32 = 0.9;
const CORNICE_OVERHANG: f32 = 0.35;
const CORNICE_HEIGHT: f32 = 0.6;
const LAMP_EVERY: usize = 3;
const LAMP_DROP: f32 = 0.25;
const LAMP_SIZE: (f32, f32, f32) = (0.35, 1.2, 0.18);
const ROOF_THICKNESS: f32 = 1.0;
const ROOF_LIFT: f32 = 0.05;
const ROOF_SPREAD: f32 = 7.5;
const ROOF_PORTAL: usize = 2;
const ROOF_STEPS: usize = 4;
const GALLERY_LIGHT: f32 = 2.2;
const GALLERY_PARAPET: f32 = 1.0;
const GALLERY_LINTEL: f32 = 1.1;
const GALLERY_PILLAR: f32 = 1.2;
const GALLERY_EAVE: f32 = 0.6;
const GALLERY_DEPTH: f32 = 1.4;
const GALLERY_FOOTING: f32 = 2.0;
const GALLERY_BACK: f32 = 1.5;
const GALLERY_ROOF: f32 = 0.9;
const GALLERY_EAVE_DEPTH: f32 = 0.5;
const GALLERY_PILLAR_SPACING: f32 = 7.0;
const DAM_TEXELS: f32 = 8.0;
const DAM_FOOT: f32 = 1.0;
const PIECE_RANGE: f32 = 230.0;
const PIECE_TEXELS: f32 = 12.0;
const PIECE_BIAS: i32 = 0;
const PIECE_LAYER: i32 = 16;
const PIECE_CENTRE: f32 = 2.0;
const PIECE_NEAREST: u16 = 192;
const HOUSE_PROUD: f32 = 0.12;
const HEDGE_TEXELS: f32 = 24.0;
const HEDGE_LUMP: f32 = 0.9;
const HOUSE_STOREY: f32 = 2.8;
const HOUSE_FOOTING: f32 = 0.6;
const HOUSE_PITCH: f32 = 0.7;
const HOUSE_EAVE: f32 = 0.45;
const HOUSE_SLAB: f32 = 0.2;
const ALONG_SHADE: f32 = 3.0;
const BACKDROP_DUSK: Rgb = [170, 112, 96];
const CLOD_LIMIT: usize = 220;
const CLOD_BURST: f32 = 24.0;
const CLOD_GRAVITY: f32 = 9.8;
const CLOD_SIZE: (f32, f32) = (0.1, 0.22);
const SNOW_WEAR_RUN: f32 = 90.0;
const SNOW_NARROW_WEAR: f32 = 0.45;
const SPECTATOR_SCALE: (f32, f32) = (0.9, 1.05);
const YARD_WALL_HEIGHT: f32 = 1.0;
const YARD_WALL_SINK: f32 = 0.4;
const YARD_WALL_THICKNESS: f32 = 0.45;
const YARD_GATE: f32 = 0.9;
const HOUSE_CHIMNEY: f32 = 0.35;
const HOUSE_CHIMNEY_RISE: f32 = 0.6;
const HOUSE_WINDOW_NIGHT: Rgb = [250, 200, 110];
const TEMPLE_TIER: f32 = 2.6;
const TEMPLE_TAPER: f32 = 0.6;
const TEMPLE_SHRINE: f32 = 3.2;
const TEMPLE_DOOR: Rgb = [20, 18, 15];
const TEMPLE_STEPS: usize = 3;
const TEMPLE_STAIR_FOOT: f32 = 1.5;
const TEMPLE_STAIR_SHADE: f32 = 0.6;
const HOODOO_DRUMS: usize = 4;
const HOODOO_SIDES: usize = 7;
const HOODOO_ROUGH: f32 = 0.3;
const HOODOO_TAPER: f32 = 0.82;
const DAM_CREST: f32 = 0.8;
const DAM_BATTER: f32 = 0.12;
const ARCH_STEPS: usize = 12;
const ARCH_LEG_STEPS: usize = 3;
const ARCH_SIDES: usize = 8;
const ARCH_FLARE: f32 = 1.8;
const ARCH_THICKNESS: f32 = 4.5;
const ARCH_DEPTH: f32 = 5.0;
const ARCH_SINK: f32 = 1.5;
const ARCH_TEXELS: f32 = 6.0;
const ARCH_VARIETY: f32 = 0.5;
const ARCH_ROUGH: f32 = 0.16;
const RIPPLE_BASE: f32 = 0.3;
const RIPPLE_STORM: f32 = 1.2;
const RIPPLE_WRAP: f32 = 4096.0;
const ROAD_BIAS: i32 = -180;
const CHEVRON_SEVERITY: u8 = 2;
const CHEVRON_SETBACK: f32 = 0.8;
const CHEVRON_LEVEL: f32 = 0.8;
const HUMP_STEPS: usize = 4;
const HUMP_TEXELS: f32 = 12.0;
const HUMP_FOOTING: f32 = 0.5;
const HUMP_WALL: f32 = 0.5;

struct Station {
    x: f32,
    z: f32,
    deck: f32,
    top: f32,
    bottom: f32,
    along: f32,
}

pub struct Particle {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub life: f32,
    pub size: f32,
    pub color: Rgb,
}

const GATE_AHEAD: usize = 2;
const A_FRAME_WIDTH: f32 = 0.8;
const A_FRAME_HEIGHT: f32 = 0.9;
const A_FRAME_SPLAY: f32 = 0.3;
const A_FRAME_BACK: f32 = 0.45;
const ENCLOSURE: usize = 15;
const FENCE_SETBACK: f32 = 1.2;
const FENCE_TOP: f32 = 1.0;
const FENCE_BOTTOM: f32 = 0.75;
const FENCE_POST_WIDTH: f32 = 0.08;
const FENCE_RED: Rgb = [200, 40, 40];
const FENCE_WHITE: Rgb = [225, 225, 225];
const FENCE_POST: Rgb = [70, 70, 75];
const FENCE_POSTS: usize = 4;
const FENCE_RADIUS: f32 = 0.3;
const FENCE_REACH: usize = 4;
const CROWD_ROWS: usize = 3;
const CROWD_GAP: f32 = 0.9;
const CROWD_SPACING: f32 = 1.1;
const CROWD_JITTER: f32 = 0.6;
const CROWD_SALT: u64 = 0xc40d;

pub struct World {
    pub particles: Vec<Particle>,
    clods: Vec<Particle>,
    gusts: Vec<Particle>,
    pub landscape: crate::landscape::Landscape,
    drops: Vec<[f32; 4]>,
    storm: f32,
    time: f32,
    ripple: (f32, f32),
    rng: Rng,
    pub sprint: Option<(usize, usize)>,
    pub splits: Vec<usize>,
}

#[derive(Clone, Copy)]
pub struct Lighting {
    pub sun: Rgb,
    pub ambient: Rgb,
    pub fog: Rgb,
    pub sun_direction: [f32; 3],
    pub sky_top: Rgb,
    pub sky_horizon: Rgb,
    pub daylight: f32,
    pub warmth: f32,
    pub headlight: Option<Headlight>,
}

#[derive(Clone, Copy)]
pub struct Headlight {
    pub x: f32,
    pub z: f32,
    pub forward: (f32, f32),
    pub strength: f32,
    pub rear: f32,
}

const BEAM_COLOR: [f32; 3] = [235.0, 220.0, 175.0];
const BEAM_RANGE: f32 = 60.0;
const REAR_COLOR: [f32; 3] = [130.0, 12.0, 8.0];
const REAR_RANGE: f32 = 10.0;
const REAR_WIDTH: f32 = 3.0;
const REAR_OFFSET: f32 = 1.9;
const REFLECT_RANGE: f32 = 160.0;
pub const REFLECT_COLOR: Rgb = [210, 205, 180];

impl Lighting {
    pub fn beam(&self, x: f32, z: f32) -> f32 {
        let Some(light) = self.headlight else {
            return 0.0;
        };
        let (dx, dz) = (x - light.x, z - light.z);
        let along = dx * light.forward.0 + dz * light.forward.1;
        if along <= 0.5 || along > BEAM_RANGE {
            return 0.0;
        }
        let lateral = (dx * light.forward.1 - dz * light.forward.0).abs();
        let width = 3.2 + along * 0.42;
        let spread = (1.0 - (lateral / width).powi(2)).max(0.0);
        let falloff = (1.0 - along / BEAM_RANGE).powi(2);
        let onset = (along / 3.0).min(1.0);
        light.strength * spread * falloff * onset
    }

    pub fn reflection(&self, x: f32, z: f32) -> f32 {
        let Some(light) = self.headlight else {
            return 0.0;
        };
        let (dx, dz) = (x - light.x, z - light.z);
        let along = dx * light.forward.0 + dz * light.forward.1;
        if along <= 0.5 || along > REFLECT_RANGE {
            return 0.0;
        }
        let lateral = (dx * light.forward.1 - dz * light.forward.0).abs();
        let width = 3.2 + along * 0.42;
        let spread = (1.0 - (lateral / width).powi(2)).max(0.0);
        let falloff = 1.0 - along / REFLECT_RANGE;
        (light.strength * spread.sqrt() * falloff.sqrt()).min(1.0)
    }

    pub fn lit_by_beam(&self, color: Rgb, x: f32, z: f32) -> Rgb {
        let (beam, rear) = (self.beam(x, z), self.rear_glow(x, z));
        if beam <= 0.0 && rear <= 0.0 {
            return color;
        }
        [0, 1, 2].map(|c| {
            (color[c] as f32 + BEAM_COLOR[c] * beam * BEAM_STRENGTH + REAR_COLOR[c] * rear)
                .min(255.0) as u8
        })
    }

    fn rear_glow(&self, x: f32, z: f32) -> f32 {
        let Some(light) = self.headlight else {
            return 0.0;
        };
        let (dx, dz) = (x - light.x, z - light.z);
        let behind = -(dx * light.forward.0 + dz * light.forward.1) - REAR_OFFSET;
        if behind <= 0.0 || behind > REAR_RANGE {
            return 0.0;
        }
        let lateral = (dx * light.forward.1 - dz * light.forward.0).abs();
        let width = REAR_WIDTH + behind * 0.4;
        let spread = (1.0 - (lateral / width).powi(2)).max(0.0);
        let falloff = (1.0 - behind / REAR_RANGE).powi(2);
        light.rear * spread * falloff * (behind / 0.8).min(1.0)
    }

    pub fn shade(&self) -> f32 {
        0.22 + 0.78 * self.daylight
    }
}

impl World {
    pub fn new(seed: u64) -> Self {
        let rng = Rng::new(seed ^ 0xf1a4e);
        Self {
            particles: Vec::new(),
            clods: Vec::new(),
            gusts: Vec::new(),
            landscape: crate::landscape::Landscape::default(),
            drops: Vec::new(),
            storm: 0.0,
            time: 0.0,
            ripple: (0.0, 0.0),
            rng,
            sprint: None,
            splits: Vec::new(),
        }
    }

    pub fn spawn_dust(
        &mut self,
        position: [f32; 3],
        heading_velocity: (f32, f32),
        color: Rgb,
        amount: f32,
    ) {
        let count = amount.min(3.0) as usize + usize::from(self.rng.chance(amount.fract()));
        for _ in 0..count {
            if self.particles.len() > 120 {
                break;
            }
            let spread = 1.2;
            self.particles.push(Particle {
                position: [
                    position[0] + self.rng.range(-spread, spread),
                    position[1] + 0.2,
                    position[2] + self.rng.range(-spread, spread),
                ],
                velocity: [
                    heading_velocity.0 * 0.15 + self.rng.range(-1.5, 1.5),
                    self.rng.range(0.8, 2.5),
                    heading_velocity.1 * 0.15 + self.rng.range(-1.5, 1.5),
                ],
                life: self.rng.range(0.5, 0.9),
                size: self.rng.range(0.5, 0.9),
                color,
            });
        }
    }

    pub fn spawn_clods(&mut self, position: [f32; 3], thrown: [f32; 3], color: Rgb, amount: f32) {
        let count = amount.min(CLOD_BURST) as usize + usize::from(self.rng.chance(amount.fract()));
        for _ in 0..count {
            if self.clods.len() >= CLOD_LIMIT {
                break;
            }
            let rise = thrown[1] * self.rng.range(0.6, 1.2);
            let shade = self.rng.range(0.75, 1.1);
            self.clods.push(Particle {
                position: [
                    position[0] + self.rng.range(-0.15, 0.15),
                    position[1] + 0.1,
                    position[2] + self.rng.range(-0.15, 0.15),
                ],
                velocity: [
                    thrown[0] * self.rng.range(0.6, 1.1) + self.rng.range(-1.0, 1.0),
                    rise,
                    thrown[2] * self.rng.range(0.6, 1.1) + self.rng.range(-1.0, 1.0),
                ],
                life: 2.0 * rise / CLOD_GRAVITY,
                size: self.rng.range(CLOD_SIZE.0, CLOD_SIZE.1),
                color: scale_rgb(color, shade),
            });
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        for clod in &mut self.clods {
            for axis in 0..3 {
                clod.position[axis] += clod.velocity[axis] * dt;
            }
            clod.velocity[1] -= CLOD_GRAVITY * dt;
            clod.life -= dt;
        }
        self.clods.retain(|clod| clod.life > 0.0);
        let breeze = RIPPLE_BASE + RIPPLE_STORM * self.storm;
        self.ripple.0 = (self.ripple.0 + GUST_WIND.0 * breeze * dt).rem_euclid(RIPPLE_WRAP);
        self.ripple.1 = (self.ripple.1 + GUST_WIND.1 * breeze * dt).rem_euclid(RIPPLE_WRAP);
        for particle in &mut self.particles {
            for axis in 0..3 {
                particle.position[axis] += particle.velocity[axis] * dt;
            }
            particle.velocity[1] -= 1.5 * dt;
            particle.size += dt * 1.1;
            particle.life -= dt;
        }
        self.particles.retain(|particle| particle.life > 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        renderer: &mut Renderer,
        vram: &Vram,
        atlas: &Atlas,
        art: &Art,
        track: &Track,
        camera: &Camera,
        from_index: usize,
        lighting: Lighting,
    ) {
        let distance = Track::distance(from_index);
        let window = view_window(track, camera, from_index);
        self.draw_sky(renderer, art, track, camera, distance, lighting);
        let waters = Waters::new(
            art,
            &|image: &Image| atlas.average(vram, image),
            lighting,
            self.time,
            self.ripple,
            (camera.x, camera.z),
        );
        self.landscape
            .draw(renderer, vram, atlas, art, track, camera, lighting, &waters);
        self.draw_ground(
            renderer, vram, atlas, art, track, from_index, window, lighting, &waters,
        );
        let fog_tint = |image: &Image| fog_tint_from(atlas.average(vram, image), lighting.fog);
        let material = |image: &Image| Surface::textured(image.texture).tinted(lighting.fog);
        let faded = |image: &Image, x: f32, z: f32| {
            let band = fog_band(fog_amount((x - camera.x).hypot(z - camera.z)));
            Surface::textured(band_image(image, band).texture).tinted(lighting.fog)
        };
        let ground = |x: f32, z: f32| self.landscape.height_at(track, x, z);
        let kit = Kit {
            track,
            lighting,
            eye: [camera.x, camera.y, camera.z],
            ground: &ground,
        };
        self.draw_bridges(renderer, art, &kit, window, &material);
        self.draw_humpbacks(renderer, art, track, window, lighting, &faded);
        self.draw_walls(renderer, art, &kit, window, &material);
        self.draw_treeline(renderer, atlas, art, track, camera, window, lighting);
        self.draw_tunnels(renderer, art, &kit, window, &material);
        self.draw_dams(renderer, art, &kit, window, &material);
        self.draw_pieces(renderer, art, &kit, camera, &material);
        self.draw_arches(renderer, art, track, window, lighting, &faded);
        self.draw_puddles(renderer, art, camera, track, window, lighting, &fog_tint);
        for stream in track.fords.iter().chain(&track.rivers) {
            for fall in &stream.falls {
                waters.fall(renderer, fall, stream.frozen, WATER_LIFT * 2);
            }
        }
        self.draw_props(renderer, atlas, art, track, camera, window, lighting);
        let boulder =
            |renderer: &mut Renderer, image: &Image, base: [f32; 3], scale: f32, key: u64| {
                self.boulder(renderer, image, base, scale, key, lighting);
            };
        self.landscape
            .draw_props(renderer, art, atlas, track, camera, lighting, &boulder);
        self.draw_particles(renderer, atlas, camera, lighting);
    }

    fn draw_walls(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        window: (usize, usize),
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let track = kit.track;
        let (start, end) = window;
        let kind = |index: usize, side: f32| {
            track
                .obstacle(index, side)
                .filter(|obstacle| !obstacle.trees && !obstacle.rock)
                .map(|obstacle| {
                    (
                        obstacle.barrier,
                        track.dam_at(index).is_some(),
                        obstacle.hedge,
                    )
                })
        };
        for side in [-1.0f32, 1.0] {
            let mut index = start;
            while index < end {
                let Some(first) = kind(index, side) else {
                    index += 1;
                    continue;
                };
                let mut last = index;
                while last + 1 < end && kind(last + 1, side) == Some(first) {
                    last += 1;
                }
                let run = (index, last + 1);
                index = last + 1;
                let Some(obstacle) = track.obstacle(run.0, side) else {
                    continue;
                };
                let caps = (
                    run.0 == start || kind(run.0 - 1, side) != Some(first),
                    run.1 >= end || kind(run.1, side) != Some(first),
                );
                let path = road_path(track, (run.0, 0.0), (run.1, 0.0));
                let set_back = obstacle.lateral.abs() - track.half_width(run.0);
                let (barrier, on_dam, hedge) = first;
                if barrier {
                    self.draw_barrier(renderer, art, kit, &path, side, set_back, material);
                    continue;
                }
                if hedge {
                    self.draw_hedge(
                        renderer, art, kit, &path, side, set_back, &obstacle, material,
                    );
                    continue;
                }
                let stone = tiled(&if track.ground_at(run.0) == Ground::Earth {
                    art.desert_wall
                } else {
                    art.stone_wall
                });
                let knot = |offset: f32, up: f32| {
                    let offset = side * (set_back + offset);
                    if on_dam {
                        Knot::road(side, offset, up)
                    } else {
                        Knot::ground(side, offset, up)
                    }
                };
                let height = obstacle.height;
                let shape = Shape::Loop(vec![
                    knot(0.0, -WALL_SINK),
                    knot(0.0, height),
                    knot(obstacle.thickness, height),
                    knot(obstacle.thickness, -WALL_SINK),
                ]);
                kit.sweep(
                    renderer,
                    &path,
                    &Sweep::new(shape, material(&stone), STONE_TEXELS)
                        .bias(ROAD_BIAS + 10)
                        .caps(caps.0, caps.1),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_hedge(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        path: &[Frame],
        side: f32,
        set_back: f32,
        obstacle: &Obstacle,
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let (height, thickness) = (obstacle.height, obstacle.thickness);
        let knot = |offset: f32, up: f32| Knot::ground(side, side * (set_back + offset), up);
        let shape = Shape::Loop(vec![
            knot(0.2, -WALL_SINK),
            knot(0.0, height * 0.55),
            knot(thickness * 0.25, height),
            knot(thickness * 0.75, height * 0.97),
            knot(thickness, height * 0.55),
            knot(thickness - 0.2, -WALL_SINK),
        ]);
        let seed = kit.track.seed ^ if side < 0.0 { 0x4ed6 } else { 0x4ed7 };
        kit.sweep(
            renderer,
            path,
            &Sweep::new(shape, material(&tiled(&art.hedge)), HEDGE_TEXELS)
                .bias(ROAD_BIAS + 10)
                .lumpy(seed, HEDGE_LUMP),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_barrier(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        path: &[Frame],
        side: f32,
        set_back: f32,
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let board = material(&tiled(&art.barrier));
        let knot = |up: f32| Knot::road(side, side * set_back, up);
        kit.sweep(
            renderer,
            path,
            &Sweep::new(
                Shape::Strip(vec![knot(BARRIER_TOP), knot(BARRIER_BOTTOM)]),
                board,
                BARRIER_TEXELS / (BARRIER_TOP - BARRIER_BOTTOM),
            )
            .bias(ROAD_BIAS + 10)
            .both_sides()
            .reflective(),
        );
        let post = Sweep::new(Shape::Strip(Vec::new()), Surface::gouraud(), 1.0)
            .tint(BARRIER_POST)
            .bias(ROAD_BIAS + 12);
        for frame in path {
            let base = kit.place(frame, &Knot::ground(side, side * (set_back + 0.15), -0.2));
            let heading = (-frame.right.1).atan2(frame.right.0);
            kit.block(
                renderer,
                base,
                heading,
                (0.08, 0.08, BARRIER_TOP + 0.2),
                &post,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_treeline(
        &self,
        renderer: &mut Renderer,
        atlas: &Atlas,
        art: &Art,
        track: &Track,
        camera: &Camera,
        window: (usize, usize),
        lighting: Lighting,
    ) {
        let (start, end) = window;
        let forest_fog = scale_rgb(lighting.fog, FOREST_HAZE);
        let canopy_tint = forest_fog;
        let right = (camera.yaw.cos(), -camera.yaw.sin());
        let lit = |shade: f32, x: f32, z: f32| {
            let base = [0, 1, 2].map(|c| {
                let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32 * 0.6) / 255.0;
                (128.0 * light * shade).clamp(0.0, 255.0) as u8
            });
            lighting.lit_by_beam(base, x, z)
        };
        let ground = |x: f32, z: f32| self.landscape.height_at(track, x, z);
        let kit = Kit {
            track,
            lighting,
            eye: [camera.x, camera.y, camera.z],
            ground: &ground,
        };
        let cover = |index: usize| {
            let sides = [-1.0f32, 1.0].map(|side| track.treeline(index, side).is_some());
            let open = value_noise(track.seed ^ 0xca71, index as f32 / 5.0) >= CANOPY_CLOSE;
            u8::from(!open && sides == [true, true])
        };
        let roofed = |index: usize| cover(index) != 0;
        let mut canopies: Vec<(usize, usize)> = Vec::new();
        let mut index = start;
        while index < end {
            if !roofed(index) {
                index += 1;
                continue;
            }
            let kind = cover(index);
            let mut last = index;
            while last + 1 < end && cover(last + 1) == kind {
                last += 1;
            }
            let run = (index, last + 1);
            index = last + 1;
            if run.1 - run.0 < CANOPY_RUN {
                continue;
            }
            canopies.push(run);
            let path = road_path(track, (run.0, 0.0), (run.1, 0.0));
            let foliage = Surface::textured(tiled(&art.foliage).texture).tinted(canopy_tint);
            let (from, to) = (-1.0f32, 1.0f32);
            let reach = track.shoulder(run.0) - track.half_width(run.0) + CANOPY_TUCK;
            let lumps = hash(track.seed ^ 0xca72, run.0 as u64, 0);
            let arch = |lump: f32, crown: f32, spring: f32| -> Vec<Knot> {
                (0..=CANOPY_STEPS)
                    .map(|step| {
                        let t = step as f32 / CANOPY_STEPS as f32;
                        let edge = from + (to - from) * t;
                        let rise = (std::f32::consts::PI * t).sin();
                        let bump = (hash_float(lumps, step as u64, 0) - 0.5) * lump;
                        Knot::road(edge, edge * reach, spring + (crown - spring) * rise + bump)
                    })
                    .collect()
            };
            let inner = arch(0.0, CANOPY_CROWN, CANOPY_SPRING);
            let outer = arch(CANOPY_LUMP, CANOPY_TOP, CANOPY_TOP);
            let ring = || Shape::Ring {
                inner: inner.clone(),
                outer: outer.clone(),
            };
            let mut shell = Sweep::new(ring(), foliage, CANOPY_TEXELS)
                .tint(CANOPY_SHADE)
                .bias(CANOPY_BIAS)
                .caps(false, false);
            shell.outer_faces = true;
            kit.sweep(renderer, &path, &shell);
            let trees = tiled(&art.treeline[run.0 % art.treeline.len()]);
            let face = Surface::textured(trees.texture).tinted(forest_fog);
            let ends = [
                (
                    run.0 == start || cover(run.0 - 1) == 0,
                    (run.0, 0.0),
                    along(track, run.0, CANOPY_FACE),
                    true,
                ),
                (
                    run.1 >= end || cover(run.1) == 0,
                    along(track, run.1, -CANOPY_FACE),
                    (run.1, 0.0),
                    false,
                ),
            ];
            for (open, a, b, front) in ends {
                if !open {
                    continue;
                }
                let mut slab = Sweep::new(ring(), face, CANOPY_FACE_TEXELS)
                    .tint(CANOPY_FACE_SHADE)
                    .bias(CANOPY_BIAS - 8)
                    .caps(front, !front);
                slab.outer_faces = true;
                kit.sweep(renderer, &road_path(track, a, b), &slab);
            }
        }
        for index in start..end {
            let walled = [-1.0f32, 1.0].map(|side| {
                track
                    .treeline(index, side)
                    .zip(track.treeline(index + 1, side))
            });
            let mut tops: Vec<(f32, f32, f32)> = Vec::new();
            for (side, walled) in [-1.0f32, 1.0].into_iter().zip(walled) {
                let Some((lateral_a, lateral_b)) = walled else {
                    continue;
                };
                let key = hash(track.seed ^ 0x7ee5, index as u64, side as i64 as u64);
                let edge = |index: usize, lateral: f32| {
                    let sample = track.sample(index);
                    let (x, z) = sample.offset(lateral);
                    let ground = track.terrain(x, z).height;
                    let (ix, iz) = sample.offset(lateral + side * TREELINE_INSIDE);
                    let height = (self.landscape.height_at(track, ix, iz) - ground).max(0.0);
                    (x, ground, z, height)
                };
                let (a, b) = (edge(index, lateral_a), edge(index + 1, lateral_b));
                let tall = a.3.min(b.3) > CANOPY_MIN_HEIGHT;
                tops.push((
                    (a.0 + b.0) * 0.5,
                    (a.1 + b.1) * 0.5 + CANOPY_HEIGHT,
                    (a.2 + b.2) * 0.5,
                ));
                for (salt, crown) in [
                    (6u64, true),
                    (7, true),
                    (8, false),
                    (15, false),
                    (16, false),
                ] {
                    if crown && !tall {
                        continue;
                    }
                    let chance = if crown {
                        TREELINE_CROWNS
                    } else {
                        TREELINE_FRONT
                    };
                    if hash_float(key, salt, 0) >= chance {
                        continue;
                    }
                    let tree_key = hash(key, salt, 1);
                    let Some((image, width, height)) =
                        crate::landscape::prop_sprite(art, atlas, Prop::Rainforest, tree_key)
                    else {
                        continue;
                    };
                    let t = hash_float(tree_key, 1, 0);
                    let scale =
                        if crown { 1.3 } else { FRINGE_SCALE } + hash_float(tree_key, 2, 0) * 0.9;
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.2 + (b.2 - a.2) * t);
                    let (rx, rz) = track.sample(index).right();
                    let push = if crown {
                        side * (2.0 + hash_float(tree_key, 3, 0) * 6.0)
                    } else {
                        -side * (FRINGE_NEAR + hash_float(tree_key, 3, 0) * FRINGE_SPREAD)
                    };
                    let edge = (lateral_a + (lateral_b - lateral_a) * t).abs();
                    if !crown && edge - push.abs() < track.shoulder(index) + FRINGE_CLEAR {
                        continue;
                    }
                    let (x, z) = (x + rx * push, z + rz * push);
                    let ground = if crown {
                        a.1 + (b.1 - a.1) * t
                    } else {
                        track.terrain(x, z).height
                    };
                    let top = a.3 + (b.3 - a.3) * t;
                    let base = if crown {
                        ground + top - height * scale * TREELINE_CROWN_SINK
                    } else {
                        ground
                    };
                    let distance = (x - camera.x).hypot(z - camera.z);
                    let image = band_image(&image, fog_band(fog_amount(distance)));
                    let color = lit(if crown { 0.95 } else { 0.8 }, x, z);
                    self.billboard(
                        renderer,
                        &image,
                        [x, base, z],
                        width * scale,
                        height * scale,
                        right,
                        color,
                        color,
                    );
                }
                if tall && hash_float(key, 10, 0) < TRUNK_CHANCE {
                    let t = hash_float(key, 11, 0);
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.2 + (b.2 - a.2) * t);
                    let (rx, rz) = track.sample(index).right();
                    let (x, z) = (x - rx * side * TRUNK_PROUD, z - rz * side * TRUNK_PROUD);
                    let ground = track.terrain(x, z).height - 0.3;
                    let top = a.1 + a.3 + TRUNK_ABOVE * hash_float(key, 12, 0);
                    let radius =
                        TRUNK_RADIUS.0 + (TRUNK_RADIUS.1 - TRUNK_RADIUS.0) * hash_float(key, 13, 0);
                    let bark = art.bark[(hash(key, 14, 0) % art.bark.len() as u64) as usize];
                    let distance = (x - camera.x).hypot(z - camera.z);
                    let bark = band_image(&tiled(&bark), fog_band(fog_amount(distance)));
                    self.trunk(
                        renderer,
                        &bark,
                        [x, ground, z],
                        (top - ground, radius),
                        forest_fog,
                        &lit,
                    );
                }
                if tall && hash_float(key, 2, 0) < TREELINE_VINES {
                    let vine = art.vines[(hash(key, 3, 0) % art.vines.len() as u64) as usize];
                    let t = hash_float(key, 4, 0);
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.2 + (b.2 - a.2) * t);
                    let top = a.1 + a.3 + (b.1 + b.3 - a.1 - a.3) * t + 0.6;
                    let (rx, rz) = track.sample(index).right();
                    let (x, z) = (x - rx * side * 0.4, z - rz * side * 0.4);
                    let distance = (x - camera.x).hypot(z - camera.z);
                    let image = band_image(&vine, fog_band(fog_amount(distance)));
                    let color = lit(1.0, x, z);
                    self.billboard(
                        renderer,
                        &image,
                        [x, top - VINE_HEIGHT, z],
                        VINE_HEIGHT * 0.8,
                        VINE_HEIGHT,
                        right,
                        color,
                        color,
                    );
                }
            }
            let shaft_key = hash(track.seed ^ 0x5aff, index as u64, 0);
            let canopied = canopies.iter().any(|run| (run.0..run.1).contains(&index));
            if canopied
                && !tops.is_empty()
                && hash_float(shaft_key, 1, 0) < SHAFT_CHANCE * shaft_cluster(track.seed, index)
                && lighting.daylight > 0.3
            {
                let count = tops.len() as f32;
                let top = (
                    tops.iter().map(|top| top.0).sum::<f32>() / count,
                    tops.iter().map(|top| top.1).sum::<f32>() / count,
                    tops.iter().map(|top| top.2).sum::<f32>() / count,
                );
                self.shaft(renderer, track, camera, lighting, index, top, shaft_key);
            }
        }
    }

    fn trunk(
        &self,
        renderer: &mut Renderer,
        bark: &Image,
        base: [f32; 3],
        (height, radius): (f32, f32),
        fog: Rgb,
        lit: &dyn Fn(f32, f32, f32) -> Rgb,
    ) {
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), Mat3Fx12::IDENTITY);
        let rim = |step: usize| {
            let angle = step as f32 / TRUNK_SIDES as f32 * std::f32::consts::TAU;
            (angle.sin() * radius, angle.cos() * radius)
        };
        let tall = (height * TRUNK_TEXELS).min(255.0) as u8;
        let across = (std::f32::consts::TAU * radius / TRUNK_SIDES as f32 * TRUNK_TEXELS)
            .clamp(1.0, 63.0) as u8;
        for step in 0..TRUNK_SIDES {
            let ((ax, az), (bx, bz)) = (rim(step), rim(step + 1));
            let facing = ((ax + bx) * 0.5 / radius * 0.4 + 0.7).clamp(0.3, 1.1);
            let color = lit(facing, base[0] + ax, base[2] + az);
            let point = |x: f32, up: f32, z: f32, uv: (u8, u8)| {
                Point::new(
                    Vec3i16::new(units(x) as i16, -units(up) as i16, units(z) as i16),
                    color,
                    uv,
                )
            };
            let points = [
                point(ax, height, az, (0, 0)),
                point(bx, height, bz, (across, 0)),
                point(ax, 0.0, az, (0, tall)),
                point(bx, 0.0, bz, (across, tall)),
            ];
            renderer.polygon(&points, Surface::textured(bark.texture).tinted(fog), 0, 1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn shaft(
        &self,
        renderer: &mut Renderer,
        track: &Track,
        camera: &Camera,
        lighting: Lighting,
        index: usize,
        top: (f32, f32, f32),
        key: u64,
    ) {
        let sample = track.sample(index);
        let along = (hash_float(key, 2, 0) - 0.5) * SAMPLE;
        let (fx, fz) = sample.forward();
        let (rx, rz) = sample.right();
        let across = (hash_float(key, 3, 0) - 0.5) * SHAFT_SPREAD;
        let girth = 0.6 + hash_float(key, 4, 0) * 0.9;
        let top = (
            top.0 + fx * along + rx * across,
            top.1,
            top.2 + fz * along + rz * across,
        );
        let sun = lighting.sun_direction;
        let drop = top.1 - sample.y;
        let lean = drop / sun[1].abs().max(0.4);
        let bottom = (
            top.0 - sun[0] * lean * 0.5,
            sample.y,
            top.2 - sun[2] * lean * 0.5,
        );
        let middle = (
            (top.0 + bottom.0) * 0.5,
            (top.1 + bottom.1) * 0.5,
            (top.2 + bottom.2) * 0.5,
        );
        let to_camera = (camera.x - middle.0, camera.z - middle.2);
        let length = to_camera.0.hypot(to_camera.1).max(0.1);
        let side = (to_camera.1 / length, -to_camera.0 / length);
        let fade = (1.0 - fog_amount(length)) * lighting.daylight;
        let color = |amount: f32| {
            [0, 1, 2].map(|c| (SHAFT_COLOR[c] * SHAFT_STRENGTH * amount * fade) as u8)
        };
        let origin = world_to_psx(middle.0, middle.1, middle.2);
        renderer.set_object(origin, Mat3Fx12::IDENTITY);
        let local = |(x, y, z): (f32, f32, f32), width: f32, sign: f32| {
            let position = world_to_psx(x + side.0 * width * sign, y, z + side.1 * width * sign);
            Vec3i16::new(
                (position.x - origin.x) as i16,
                (position.y - origin.y) as i16,
                (position.z - origin.z) as i16,
            )
        };
        let points = [
            Point::new(
                local(top, SHAFT_TOP_WIDTH * girth, -1.0),
                color(1.0),
                (0, 0),
            ),
            Point::new(local(top, SHAFT_TOP_WIDTH * girth, 1.0), color(1.0), (0, 0)),
            Point::new(
                local(bottom, SHAFT_BOTTOM_WIDTH * girth, -1.0),
                color(0.35),
                (0, 0),
            ),
            Point::new(
                local(bottom, SHAFT_BOTTOM_WIDTH * girth, 1.0),
                color(0.35),
                (0, 0),
            ),
        ];
        let fog_enabled = renderer.fog_enabled;
        renderer.fog_enabled = false;
        renderer.polygon(&points, Surface::gouraud().blended(BlendMode::Add), -20, 2);
        renderer.fog_enabled = fog_enabled;
    }

    fn draw_tunnels(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        window: (usize, usize),
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let track = kit.track;
        let (start, end) = window;
        for tunnel in &track.tunnels {
            let last = tunnel.end - 1;
            if last < start || tunnel.start > end {
                continue;
            }
            let from = tunnel.start.max(start);
            let to = last.min(end);
            if from >= to {
                continue;
            }
            let path = road_path(track, (from, 0.0), (to, 0.0));
            let caps = (from == tunnel.start, to == last);
            let ground = track.ground_at(tunnel.start);
            let lining = material(&tiled(&art.tunnel_lining(ground)));
            let rock = material(&art.cliff(ground, tunnel.start as u64));
            let concrete = material(&tiled(&art.concrete));
            let stone = material(&tiled(&art.bridge_wall(ground)));
            let key = hash(track.seed ^ 0x70e1, tunnel.start as u64, 0);
            let inner = tunnel_knots(tunnel.style, key);
            let crown = inner.iter().map(|knot| knot.up).fold(0.0, f32::max);
            let dark = scale_rgb([128, 128, 128], TUNNEL_DARK * 2.0);
            if let TunnelStyle::Gallery(open) = tunnel.style {
                self.draw_gallery(
                    renderer,
                    kit,
                    &path,
                    (tunnel.start, last),
                    caps,
                    open,
                    lining,
                    dark,
                );
            } else {
                let width = PORTAL_HALF.max(track.half_width(tunnel.start) + FACADE_WING);
                let outer = facade_knots(&inner, width);
                let (surface, facade) = match tunnel.style {
                    TunnelStyle::Hewn => (rock, rock),
                    TunnelStyle::Arched => (lining, stone),
                    _ => (lining, concrete),
                };
                kit.sweep(
                    renderer,
                    &path,
                    &Sweep::new(
                        Shape::Ring {
                            inner: inner.clone(),
                            outer: outer.clone(),
                        },
                        surface,
                        PORTAL_TEXELS,
                    )
                    .bias(ROAD_BIAS + 40)
                    .tint(dark)
                    .caps(false, false),
                );
                for (open, frame_index, toward) in
                    [(caps.0, 0usize, -1.0f32), (caps.1, path.len() - 1, 1.0)]
                {
                    if !open {
                        continue;
                    }
                    let mouth = &path[frame_index];
                    let (fx, fz) = (-mouth.right.1, mouth.right.0);
                    let floor = mouth.y + crown + ROOF_THICKNESS;
                    let face_ground = |x: f32, z: f32| {
                        let along = (x - mouth.x) * fx + (z - mouth.z) * fz;
                        (kit.ground)(x - fx * along, z - fz * along).max(floor)
                    };
                    let face_kit = Kit {
                        ground: &face_ground,
                        ..*kit
                    };
                    let depth = if tunnel.style == TunnelStyle::Hewn {
                        HEWN_LIP
                    } else {
                        FACADE_DEPTH
                    };
                    let reach = toward * depth;
                    let outside = Frame {
                        x: mouth.x + fx * reach,
                        z: mouth.z + fz * reach,
                        ..*mouth
                    };
                    let mut face = vec![outside, *mouth];
                    if toward > 0.0 {
                        face.reverse();
                    }
                    let mut slab = Sweep::new(
                        Shape::Ring {
                            inner: inner.clone(),
                            outer: outer.clone(),
                        },
                        facade,
                        FACADE_TEXELS,
                    )
                    .bias(ROAD_BIAS + 50)
                    .caps(toward < 0.0, toward > 0.0);
                    slab.outer_faces = true;
                    face_kit.sweep(renderer, &face, &slab);
                    if tunnel.style == TunnelStyle::Hewn {
                        let proud = toward * (depth + HEWN_LIP_PROUD);
                        let front = Frame {
                            x: mouth.x + fx * proud,
                            z: mouth.z + fz * proud,
                            ..*mouth
                        };
                        let mut rim = vec![front, outside];
                        if toward > 0.0 {
                            rim.reverse();
                        }
                        let mut lip = Sweep::new(
                            Shape::Ring {
                                inner: inner.clone(),
                                outer: hewn_lip_knots(&inner),
                            },
                            rock,
                            FACADE_TEXELS,
                        )
                        .bias(ROAD_BIAS + 48)
                        .tint(scale_rgb([128, 128, 128], HEWN_LIP_SHADE))
                        .caps(toward < 0.0, toward > 0.0);
                        lip.outer_faces = true;
                        face_kit.sweep(renderer, &rim, &lip);
                    } else {
                        let cornice = vec![
                            Knot::ground(0.0, -width - CORNICE_OVERHANG, -CORNICE_HEIGHT),
                            Knot::ground(0.0, -width - CORNICE_OVERHANG, CORNICE_HEIGHT),
                            Knot::ground(0.0, width + CORNICE_OVERHANG, CORNICE_HEIGHT),
                            Knot::ground(0.0, width + CORNICE_OVERHANG, -CORNICE_HEIGHT),
                        ];
                        let ledge = Frame {
                            x: mouth.x + fx * toward * (depth + CORNICE_OVERHANG),
                            z: mouth.z + fz * toward * (depth + CORNICE_OVERHANG),
                            road: None,
                            y: mouth.y,
                            ..*mouth
                        };
                        let base = Frame {
                            road: None,
                            ..*mouth
                        };
                        face_kit.sweep(
                            renderer,
                            &[base, ledge],
                            &Sweep::new(Shape::Loop(cornice), facade, FACADE_TEXELS)
                                .bias(ROAD_BIAS + 45),
                        );
                    }
                }
            }
            let lamp = [255, 236, 190];
            for index in
                (from..to).filter(|index| (index - tunnel.start) % LAMP_EVERY == LAMP_EVERY / 2)
            {
                let frame = &road_path(track, (index, 0.0), (index + 1, 0.0))[0];
                let up = match tunnel.style {
                    TunnelStyle::Gallery(_) => TUNNEL_HEIGHT,
                    _ => crown,
                } - LAMP_DROP;
                let base = kit.place(frame, &Knot::road(0.0, 0.0, up));
                let heading = (-frame.right.1).atan2(frame.right.0);
                kit.block(
                    renderer,
                    base,
                    heading,
                    (LAMP_SIZE.0, LAMP_SIZE.1, LAMP_SIZE.2),
                    &Sweep::new(Shape::Strip(Vec::new()), Surface::gouraud(), 1.0)
                        .tint(lamp)
                        .glow()
                        .bias(ROAD_BIAS + 20),
                );
            }
            let roof_ground = |x: f32, z: f32| {
                let floor = track.terrain(x, z).road.map_or(f32::MIN, |road| {
                    track.ground(road.index, road.t, 0.0) + crown + ROOF_THICKNESS
                });
                (kit.ground)(x, z).max(floor)
            };
            let roof_kit = Kit {
                track,
                lighting: kit.lighting,
                eye: kit.eye,
                ground: &roof_ground,
            };
            let span = |edge: f32, offset: f32| Knot::ground(edge, offset, ROOF_LIFT);
            let reach = ROOF_SPREAD;
            let portals: Vec<Vec<Frame>> = [
                (from == tunnel.start, from, (from + ROOF_PORTAL).min(to)),
                (to == last, to.saturating_sub(ROOF_PORTAL).max(from), to),
            ]
            .into_iter()
            .filter(|&(open, first, end)| open && end > first)
            .map(|(_, first, end)| road_path(track, (first, 0.0), (end, 0.0)))
            .collect();
            let knots: Vec<Knot> = match tunnel.style {
                TunnelStyle::Gallery(open) => (0..=ROOF_STEPS)
                    .map(|step| {
                        let t = step as f32 / ROOF_STEPS as f32;
                        span(-open, -open * (STRUCTURE_KERB + GALLERY_BACK + reach * t))
                    })
                    .collect(),
                _ => (0..=ROOF_STEPS * 2)
                    .map(|step| {
                        let t = step as f32 / ROOF_STEPS as f32 - 1.0;
                        span(t.signum(), t * reach + t.signum() * STRUCTURE_KERB)
                    })
                    .collect(),
            };
            let surface = art
                .ground(ground)
                .map(tiled)
                .map_or(rock, |image| material(&image));
            let roof =
                Sweep::new(Shape::Strip(knots), surface, ROOF_TEXELS).bias(LANDSCAPE_BIAS + 20);
            if matches!(tunnel.style, TunnelStyle::Gallery(_)) {
                roof_kit.sweep(renderer, &path, &roof);
            } else {
                for portal in &portals {
                    roof_kit.sweep(renderer, portal, &roof);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_gallery(
        &self,
        renderer: &mut Renderer,
        kit: &Kit,
        path: &[Frame],
        tunnel: (usize, usize),
        caps: (bool, bool),
        open: f32,
        lining: Surface,
        dark: Rgb,
    ) {
        let near = |offset: f32, up: f32| Knot::road(-open, -open * offset, up);
        let far = |offset: f32, up: f32| Knot::road(open, open * offset, up);
        let roof = TUNNEL_HEIGHT + GALLERY_ROOF;
        let lintel = TUNNEL_HEIGHT - GALLERY_LINTEL;
        let (wall, face) = (STRUCTURE_KERB, STRUCTURE_KERB + GALLERY_DEPTH);
        let inner = vec![
            near(wall, 0.0),
            near(wall, TUNNEL_HEIGHT),
            far(wall, TUNNEL_HEIGHT),
        ];
        let outer = vec![
            near(wall + GALLERY_BACK, -1.0),
            near(wall + GALLERY_BACK, roof),
            far(face + GALLERY_EAVE, roof),
        ];
        kit.sweep(
            renderer,
            path,
            &Sweep::new(Shape::Ring { inner, outer }, lining, PORTAL_TEXELS)
                .bias(ROAD_BIAS + 40)
                .tint(scale_rgb(dark, GALLERY_LIGHT))
                .caps(caps.0, caps.1),
        );
        let solid = |knots: Vec<Knot>| {
            Sweep::new(Shape::Loop(knots), lining, PORTAL_TEXELS)
                .bias(ROAD_BIAS + 30)
                .tint(scale_rgb(dark, GALLERY_LIGHT))
                .caps(caps.0, caps.1)
        };
        kit.sweep(
            renderer,
            path,
            &solid(vec![
                far(wall, 0.0),
                far(wall, GALLERY_PARAPET),
                far(face, GALLERY_PARAPET),
                far(face, -GALLERY_FOOTING),
            ]),
        );
        kit.sweep(
            renderer,
            path,
            &solid(vec![
                far(wall, lintel),
                far(wall, TUNNEL_HEIGHT),
                far(face + GALLERY_EAVE, roof),
                far(face + GALLERY_EAVE, roof - GALLERY_EAVE_DEPTH),
                far(face, lintel),
            ]),
        );
        let track = kit.track;
        let (Some((first, _)), Some((last, _))) = (path[0].road, path[path.len() - 1].road) else {
            return;
        };
        for span in gallery_pillars(track, tunnel, (first, last)) {
            let posts = road_path(track, span.0, span.1);
            kit.sweep(
                renderer,
                &posts,
                &solid(vec![
                    far(wall, GALLERY_PARAPET),
                    far(wall, lintel),
                    far(face, lintel),
                    far(face, GALLERY_PARAPET),
                ])
                .caps(true, true),
            );
        }
    }

    fn draw_arches(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        track: &Track,
        window: (usize, usize),
        lighting: Lighting,
        faded: &dyn Fn(&Image, f32, f32) -> Surface,
    ) {
        let (start, end) = window;
        for &arch in &track.arches {
            if arch + 2 < start || arch > end + 2 {
                continue;
            }
            let sample = track.sample(arch);
            let (rx, rz) = sample.right();
            let (fx, fz) = sample.forward();
            let image = art.cliff(Ground::Earth, arch as u64);
            let surface = faded(&image, sample.x, sample.z);
            let inner = track.shoulder(arch) + ARCH_CLEARANCE;
            let outer = inner + ARCH_LEG;
            let key = hash(track.seed ^ 0xa7c4, arch as u64, 1);
            let inner_top = ARCH_RISE * (1.0 + ARCH_VARIETY * hash_float(key, 0, 0));
            let outer_top = inner_top + ARCH_THICKNESS * (0.8 + 0.6 * hash_float(key, 1, 0));
            let foot = [-1.0f32, 1.0].map(|side| {
                let reach = side * (inner + outer) * 0.5;
                track
                    .terrain(sample.x + rx * reach, sample.z + rz * reach)
                    .height
                    .min(sample.y)
                    - sample.y
                    - ARCH_SINK
            });
            let origin = world_to_psx(sample.x, sample.y, sample.z);
            renderer.set_object(origin, Mat3Fx12::IDENTITY);
            let middle = (inner + outer) * 0.5;
            let span_top = (inner_top + outer_top) * 0.5;
            let thickness = (outer - inner) * 0.5;
            let depth = ARCH_DEPTH * 0.85;
            let mut spine: Vec<(f32, f32)> = Vec::new();
            for step in 0..=ARCH_LEG_STEPS {
                let t = step as f32 / ARCH_LEG_STEPS as f32;
                spine.push((-middle, foot[0] * (1.0 - t)));
            }
            for step in 1..ARCH_STEPS {
                let angle = std::f32::consts::PI * (1.0 - step as f32 / ARCH_STEPS as f32);
                spine.push((middle * angle.cos(), span_top * angle.sin()));
            }
            for step in 0..=ARCH_LEG_STEPS {
                let t = step as f32 / ARCH_LEG_STEPS as f32;
                spine.push((middle, foot[1] * t));
            }
            let count = spine.len();
            let mut travelled = vec![0.0f32; count];
            for index in 1..count {
                let (a, b) = (spine[index - 1], spine[index]);
                travelled[index] = travelled[index - 1] + (b.0 - a.0).hypot(b.1 - a.1);
            }
            let ring = |index: usize| {
                let before = spine[index.saturating_sub(1)];
                let after = spine[(index + 1).min(count - 1)];
                let (tx, ty) = (after.0 - before.0, after.1 - before.1);
                let length = tx.hypot(ty).max(1e-3);
                let (nx, ny) = (ty / length, -tx / length);
                let (cx, cy) = spine[index];
                let height = (cy / span_top).clamp(0.0, 1.0);
                let crown = ARCH_FLARE - (ARCH_FLARE - 1.0) * height.sqrt();
                (0..=ARCH_SIDES)
                    .map(|side| {
                        let angle = std::f32::consts::TAU * side as f32 / ARCH_SIDES as f32;
                        let rough = 1.0
                            + ARCH_ROUGH
                                * (hash_float(key, index as u64 + 2, (side % ARCH_SIDES) as u64)
                                    - 0.5);
                        let out = angle.cos() * thickness * crown * rough;
                        let along = angle.sin() * depth * rough;
                        let shade = (0.6 + 0.35 * angle.cos() * ny.signum() * ny.abs().max(0.3)
                            - 0.15 * angle.sin().abs())
                        .clamp(0.25, 1.1);
                        (cx + nx * out, cy + ny * out, along, shade)
                    })
                    .collect::<Vec<_>>()
            };
            let rings: Vec<_> = (0..count).map(ring).collect();
            let around = std::f32::consts::PI * (thickness + depth);
            for index in 1..count {
                for side in 0..ARCH_SIDES {
                    let corners = [
                        (index - 1, side),
                        (index - 1, side + 1),
                        (index, side),
                        (index, side + 1),
                    ];
                    let raw = corners.map(|(row, column)| {
                        (
                            travelled[row] * ARCH_TEXELS,
                            column as f32 / ARCH_SIDES as f32 * around * ARCH_TEXELS,
                        )
                    });
                    let base = |pick: fn(&(f32, f32)) -> f32| {
                        (raw.iter().map(pick).fold(f32::MAX, f32::min) / 64.0).floor() * 64.0
                    };
                    let (base_u, base_v) = (base(|uv| uv.0), base(|uv| uv.1));
                    let points = [0, 1, 2, 3].map(|corner| {
                        let (row, column) = corners[corner];
                        let (lateral, up, along, shade) = rings[row][column];
                        let (x, z) = (
                            sample.x + rx * lateral + fx * along,
                            sample.z + rz * lateral + fz * along,
                        );
                        let position = world_to_psx(x, sample.y + up, z);
                        let light = [0, 1, 2].map(|c| {
                            let light = (lighting.ambient[c] as f32
                                + lighting.sun[c] as f32 * shade)
                                / 255.0;
                            (128.0 * light).clamp(0.0, 255.0) as u8
                        });
                        Point::new(
                            Vec3i16::new(
                                (position.x - origin.x) as i16,
                                (position.y - origin.y) as i16,
                                (position.z - origin.z) as i16,
                            ),
                            lighting.lit_by_beam(light, x, z),
                            (
                                (raw[corner].0 - base_u).clamp(0.0, 255.0) as u8,
                                (raw[corner].1 - base_v).clamp(0.0, 255.0) as u8,
                            ),
                        )
                    });
                    renderer.polygon(&points, surface, 0, 1);
                }
            }
        }
    }

    fn draw_pieces(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        camera: &Camera,
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let track = kit.track;
        let night = (1.0 - kit.lighting.daylight * 2.0).clamp(0.0, 1.0);
        let distance = |piece: &&Piece| (piece.x - camera.x).hypot(piece.z - camera.z);
        let mut pieces: Vec<&Piece> = track
            .pieces
            .iter()
            .filter(|piece| distance(piece) <= PIECE_RANGE)
            .collect();
        pieces.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        for piece in pieces {
            let surface = |image: &Image| material(&tiled(image));
            let (fx, fz) = (piece.heading.sin(), piece.heading.cos());
            let (rx, rz) = (fz, -fx);
            let at = |across: f32, along: f32, up: f32| {
                [
                    piece.x + rx * across + fx * along,
                    piece.y + up,
                    piece.z + rz * across + fz * along,
                ]
            };
            let solid = |surface: Surface| {
                Sweep::new(Shape::Strip(Vec::new()), surface, PIECE_TEXELS).bias(PIECE_BIAS)
            };
            let local = Local::at(renderer, at(0.0, 0.0, PIECE_CENTRE));
            let (dx, dz) = (camera.x - piece.x, camera.z - piece.z);
            let nearest = at(
                (dx * rx + dz * rz).clamp(-piece.width * 0.5, piece.width * 0.5),
                (dx * fx + dz * fz).clamp(-piece.depth * 0.5, piece.depth * 0.5),
                PIECE_CENTRE,
            );
            let depth = renderer.depth_of(local.point(nearest)).max(PIECE_NEAREST);
            renderer.begin_group(depth as u32);
            let eye_along = dx * fx + dz * fz;
            let eye_up = camera.y - piece.y;
            let layer = |step: i32| PIECE_BIAS - PIECE_LAYER * step;
            match piece.kind {
                PieceKind::House { storeys } => {
                    let wall_height = HOUSE_STOREY * storeys as f32;
                    let choice =
                        (hash(piece.key, 1, 0) % (art.house_walls.len() as u64 + 1)) as usize;
                    let walls = surface(art.house_walls.get(choice).unwrap_or(&art.stone_wall));
                    let (half_width, half_depth) = (piece.width * 0.5, piece.depth * 0.5);
                    kit.block(
                        renderer,
                        at(0.0, 0.0, -HOUSE_FOOTING),
                        piece.heading,
                        (half_width, half_depth, wall_height + HOUSE_FOOTING),
                        &solid(walls).bias(layer(2)),
                    );
                    let top = wall_height + HOUSE_SLAB;
                    let ridge = top + HOUSE_PITCH * half_depth;
                    let eave_top = top - HOUSE_PITCH * HOUSE_EAVE;
                    let eave_bottom = eave_top - HOUSE_SLAB;
                    let gable = |across: f32| at(across, 0.0, 0.0);
                    let path = straight_path(
                        gable(-half_width - HOUSE_EAVE),
                        gable(half_width + HOUSE_EAVE),
                        half_depth,
                    );
                    let tile = &art.house_roofs
                        [(hash(piece.key, 2, 0) % art.house_roofs.len() as u64) as usize];
                    let roof = surface(tile);
                    kit.sweep(
                        renderer,
                        &path,
                        &Sweep::new(
                            Shape::Strip(vec![
                                Knot::road(-1.0, -HOUSE_EAVE, eave_bottom),
                                Knot::road(-1.0, 0.0, wall_height),
                                Knot::road(1.0, 0.0, wall_height),
                                Knot::road(1.0, HOUSE_EAVE, eave_bottom),
                            ]),
                            roof,
                            PIECE_TEXELS,
                        )
                        .bias(layer(1)),
                    );
                    kit.sweep(
                        renderer,
                        &path,
                        &Sweep::new(
                            Shape::Shell(vec![
                                Knot::road(-1.0, -HOUSE_EAVE, eave_bottom),
                                Knot::road(-1.0, -HOUSE_EAVE, eave_top),
                                Knot::road(0.0, 0.0, ridge),
                                Knot::road(1.0, HOUSE_EAVE, eave_top),
                                Knot::road(1.0, HOUSE_EAVE, eave_bottom),
                            ]),
                            roof,
                            PIECE_TEXELS,
                        )
                        .bias(layer(4)),
                    );
                    let gables = Shape::Loop(vec![
                        Knot::road(-1.0, 0.0, wall_height),
                        Knot::road(0.0, 0.0, ridge - HOUSE_SLAB),
                        Knot::road(1.0, 0.0, wall_height),
                    ]);
                    let gable_path =
                        straight_path(gable(-half_width), gable(half_width), half_depth);
                    kit.sweep(
                        renderer,
                        &gable_path,
                        &Sweep::new(gables, walls, PIECE_TEXELS).bias(layer(1)),
                    );
                    let chimney = (hash_float(piece.key, 3, 0) - 0.5) * piece.width * 0.6;
                    let chimney_along = half_depth * 0.4;
                    let slope = |along: f32| ridge - HOUSE_PITCH * along.abs();
                    let base = at(chimney, chimney_along, 0.0);
                    let corner = |across: f32, along: f32, up: f32| {
                        let point = at(chimney + across, chimney_along + along, up);
                        [0, 1, 2].map(|axis| point[axis] - base[axis])
                    };
                    let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                        .map(|(a, b)| (a * HOUSE_CHIMNEY, b * HOUSE_CHIMNEY));
                    let bottom = square.map(|(across, along)| {
                        corner(across, along, slope(chimney_along + along) - HOUSE_SLAB)
                    });
                    let crown = square
                        .map(|(across, along)| corner(across, along, ridge + HOUSE_CHIMNEY_RISE));
                    let in_view = eye_along > 0.0 && eye_up > slope(eye_along);
                    kit.prism(
                        renderer,
                        base,
                        &bottom,
                        &crown,
                        &[],
                        &solid(surface(&art.stone_wall)).bias(layer(if in_view { 5 } else { 0 })),
                    );
                    let door = house_door(piece);
                    let front = -half_depth - HOUSE_PROUD;
                    let pick = |family: &Vec<Image>, salt: u64| {
                        family[(hash(piece.key, salt, 0) % family.len() as u64) as usize]
                    };
                    let door_image = pick(&art.doors, 5);
                    let window_image = pick(&art.windows, 6);
                    let glow = lerp_rgb([128, 128, 128], HOUSE_WINDOW_NIGHT, night);
                    let panel = |renderer: &mut Renderer,
                                 across: f32,
                                 up: f32,
                                 size: (f32, f32),
                                 image: &Image,
                                 tint: Rgb,
                                 lit: bool| {
                        let corner = |dx: f32, dy: f32| at(across + dx, front, up + dy);
                        let corners = [
                            corner(-size.0, size.1),
                            corner(size.0, size.1),
                            corner(-size.0, 0.0),
                            corner(size.0, 0.0),
                        ];
                        let local = Local::at(renderer, corners[2]);
                        let (u0, v0) = (image.u, image.v);
                        let (u1, v1) = (u0 + image.width - 1, v0 + image.height - 1);
                        let uvs = [(u0, v0), (u1, v0), (u0, v1), (u1, v1)];
                        let light = if lit {
                            tint
                        } else {
                            kit.lighting.lit_by_beam(
                                structure_lit(&kit.lighting, 0.9, tint),
                                corners[0][0],
                                corners[0][2],
                            )
                        };
                        let points = [0, 1, 2, 3].map(|corner| {
                            Point::new(local.point(corners[corner]), light, uvs[corner])
                        });
                        let distance = (corners[0][0] - camera.x).hypot(corners[0][2] - camera.z);
                        let surface = Surface::textured(
                            band_image(image, fog_band(fog_amount(distance))).texture,
                        )
                        .tinted(light);
                        if !renderer.backface(&points) {
                            renderer.polygon(&points, surface, layer(3), 1);
                        }
                    };
                    panel(
                        renderer,
                        door,
                        0.0,
                        (0.55, 2.1),
                        &door_image,
                        [128, 128, 128],
                        false,
                    );
                    for storey in 0..storeys {
                        for slot in [-1.0f32, 1.0] {
                            let across = slot * piece.width * 0.28;
                            if (across - door).abs() < 1.3 && storey == 0 {
                                continue;
                            }
                            let up = 0.9 + storey as f32 * HOUSE_STOREY;
                            let tint = if night > 0.3 { glow } else { [128, 128, 128] };
                            panel(
                                renderer,
                                across,
                                up,
                                (0.5, 1.2),
                                &window_image,
                                tint,
                                night > 0.3,
                            );
                        }
                    }
                }
                PieceKind::Temple { tiers } => {
                    let stone = surface(&art.temple_stone);
                    let tier_height = TEMPLE_TIER;
                    let tiers = tiers as usize;
                    let count = tiers + 1;
                    let eye = camera.y - piece.y;
                    let in_front =
                        (camera.x - piece.x) * fx + (camera.z - piece.z) * fz < -piece.width * 0.5;
                    let below_eye = (0..count)
                        .filter(|&tier| tier as f32 * tier_height <= eye)
                        .count();
                    let steps = tiers * TEMPLE_STEPS;
                    let base = if in_front { 0 } else { steps + 1 };
                    let stairs = if in_front { 2 * count + 1 } else { 0 };
                    let rank = |tier: usize| base + 2 * stack_rank(tier, count, below_eye);
                    for tier in 0..tiers {
                        let shrink = 1.0 - tier as f32 / tiers as f32 * TEMPLE_TAPER;
                        let half = piece.width * 0.5 * shrink;
                        kit.block(
                            renderer,
                            at(0.0, 0.0, tier as f32 * tier_height - 0.5),
                            piece.heading,
                            (half, half, tier_height + 0.5),
                            &solid(stone).bias(layer(rank(tier) as i32)),
                        );
                    }
                    let top = tiers as f32 * tier_height;
                    let shrine = piece.width * 0.5 * (1.0 - TEMPLE_TAPER) * 0.7;
                    kit.block(
                        renderer,
                        at(0.0, 0.0, top),
                        piece.heading,
                        (shrine, shrine, TEMPLE_SHRINE),
                        &solid(stone).bias(layer(rank(tiers) as i32)),
                    );
                    let door = if in_front {
                        rank(tiers) + 1
                    } else {
                        rank(tiers) - 1
                    };
                    kit.block(
                        renderer,
                        at(0.0, -shrine - 0.05, top),
                        piece.heading,
                        (shrine * 0.35, 0.06, TEMPLE_SHRINE * 0.6),
                        &solid(Surface::gouraud())
                            .tint(TEMPLE_DOOR)
                            .bias(layer(door as i32)),
                    );
                    let stair = piece.width * 0.12;
                    let foot = piece.width * 0.5 + TEMPLE_STAIR_FOOT;
                    let head = piece.width * 0.5 * (1.0 - TEMPLE_TAPER);
                    let tread = (foot - head) / steps as f32;
                    let riser = top / steps as f32;
                    for step in 0..steps {
                        let front = foot - step as f32 * tread;
                        let rise = (step + 1) as f32 * riser;
                        kit.block(
                            renderer,
                            at(0.0, -(front - tread * 0.5), -0.5),
                            piece.heading,
                            (stair, tread * 0.5, rise + 0.5),
                            &solid(stone)
                                .tint(scale_rgb([128, 128, 128], TEMPLE_STAIR_SHADE))
                                .bias(layer((stairs + steps - 1 - step) as i32)),
                        );
                    }
                }
                PieceKind::Hoodoo { height } => {
                    let rock = surface(&art.cliff(Ground::Earth, piece.key));
                    let count = HOODOO_DRUMS + 1;
                    let rise = (height + 1.0) / HOODOO_DRUMS as f32;
                    let bottom_of = |drum: usize| drum as f32 * rise - 1.0;
                    let eye = camera.y - piece.y;
                    let below_eye = (0..count).filter(|&drum| bottom_of(drum) <= eye).count();
                    let ring = |drum: usize, salt: u64, scale: f32, up: f32| -> Vec<[f32; 3]> {
                        let twist = piece.heading + hash_float(piece.key, drum as u64, 2) * 0.6;
                        (0..HOODOO_SIDES)
                            .map(|side| {
                                let angle = twist
                                    + side as f32 / HOODOO_SIDES as f32 * std::f32::consts::TAU;
                                let rough = 1.0
                                    - HOODOO_ROUGH
                                        * hash_float(piece.key, (drum * 16 + side) as u64, salt);
                                [
                                    angle.sin() * piece.width * 0.5 * scale * rough,
                                    up,
                                    angle.cos() * piece.depth * 0.5 * scale * rough,
                                ]
                            })
                            .collect()
                    };
                    for drum in 0..count {
                        let capstone = drum == HOODOO_DRUMS;
                        let t = drum as f32 / HOODOO_DRUMS as f32;
                        let wobble = 0.85 + 0.3 * hash_float(piece.key, drum as u64, 1);
                        let (size, taper, tall) = if capstone {
                            (1.15, 0.8, piece.width * 0.35)
                        } else {
                            ((1.0 - t * 0.55) * wobble, HOODOO_TAPER, rise + 0.05)
                        };
                        kit.prism(
                            renderer,
                            at(0.0, 0.0, bottom_of(drum)),
                            &ring(drum, 3, size, 0.0),
                            &ring(drum, 4, size * taper, tall),
                            &[],
                            &solid(rock).bias(layer(stack_rank(drum, count, below_eye) as i32)),
                        );
                    }
                }
            }
            renderer.end_group();
            if piece.yard > 0.0 {
                let stone = surface(&art.stone_wall);
                self.draw_yard(renderer, kit, camera, piece, depth as u32, stone);
            }
        }
    }

    fn draw_yard(
        &self,
        renderer: &mut Renderer,
        kit: &Kit,
        camera: &Camera,
        piece: &Piece,
        house_depth: u32,
        stone: Surface,
    ) {
        let (fx, fz) = (piece.heading.sin(), piece.heading.cos());
        let (rx, rz) = (fz, -fx);
        let at = |across: f32, along: f32, up: f32| {
            [
                piece.x + rx * across + fx * along,
                piece.y + up,
                piece.z + rz * across + fz * along,
            ]
        };
        let (dx, dz) = (camera.x - piece.x, camera.z - piece.z);
        let (eye_across, eye_along) = (dx * rx + dz * rz, dx * fx + dz * fz);
        let (half_width, half_depth) = (piece.width * 0.5, piece.depth * 0.5);
        let (outer_x, outer_z) = (half_width + piece.yard, half_depth + piece.yard);
        let (inner_x, inner_z) = (outer_x - YARD_WALL_THICKNESS, outer_z - YARD_WALL_THICKNESS);
        let (clear_x, clear_z) = (half_width + HOUSE_EAVE, half_depth + HOUSE_EAVE);
        let door = house_door(piece);
        let (gate_left, gate_right) = (door - YARD_GATE, door + YARD_GATE);
        let walls = [
            (
                vec![
                    (inner_x, -inner_z),
                    (inner_x, inner_z),
                    (outer_x, outer_z),
                    (outer_x, -outer_z),
                ],
                vec![1, 3],
                eye_across > clear_x,
                true,
            ),
            (
                vec![
                    (-inner_x, -inner_z),
                    (-inner_x, inner_z),
                    (-outer_x, outer_z),
                    (-outer_x, -outer_z),
                ],
                vec![1, 3],
                eye_across < -clear_x,
                true,
            ),
            (
                vec![
                    (-inner_x, inner_z),
                    (inner_x, inner_z),
                    (outer_x, outer_z),
                    (-outer_x, outer_z),
                ],
                vec![1, 3],
                eye_along > clear_z,
                true,
            ),
            (
                vec![
                    (-inner_x, -inner_z),
                    (gate_left, -inner_z),
                    (gate_left, -outer_z),
                    (-outer_x, -outer_z),
                ],
                vec![3],
                eye_along < -clear_z,
                gate_left > -inner_x,
            ),
            (
                vec![
                    (gate_right, -inner_z),
                    (inner_x, -inner_z),
                    (outer_x, -outer_z),
                    (gate_right, -outer_z),
                ],
                vec![1],
                eye_along < -clear_z,
                gate_right < inner_x,
            ),
        ];
        let sweep = Sweep::new(Shape::Strip(Vec::new()), stone, PIECE_TEXELS);
        for (corners, hidden, outside, present) in walls {
            if !present {
                continue;
            }
            let count = corners.len() as f32;
            let centre = corners.iter().fold((0.0, 0.0), |sum, corner| {
                (sum.0 + corner.0, sum.1 + corner.1)
            });
            let centre = (centre.0 / count, centre.1 / count);
            let base = at(centre.0, centre.1, -YARD_WALL_SINK);
            let offset = |(across, along): (f32, f32), up: f32| {
                let point = at(across, along, up);
                [0, 1, 2].map(|axis| point[axis] - base[axis])
            };
            let bottom: Vec<[f32; 3]> = corners
                .iter()
                .map(|&corner| offset(corner, -YARD_WALL_SINK))
                .collect();
            let top: Vec<[f32; 3]> = corners
                .iter()
                .map(|&corner| offset(corner, YARD_WALL_HEIGHT))
                .collect();
            let (low, high) = corners.iter().fold(
                ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)),
                |(low, high), corner| {
                    (
                        (low.0.min(corner.0), low.1.min(corner.1)),
                        (high.0.max(corner.0), high.1.max(corner.1)),
                    )
                },
            );
            let nearest = at(
                eye_across.clamp(low.0, high.0),
                eye_along.clamp(low.1, high.1),
                YARD_WALL_HEIGHT * 0.5,
            );
            let local = Local::at(renderer, base);
            let own = renderer.depth_of(local.point(nearest)).max(PIECE_NEAREST) as u32;
            let step = PIECE_LAYER as u32;
            let depth = if outside {
                own.min(house_depth.saturating_sub(step))
            } else {
                own.max(house_depth + step)
            };
            renderer.begin_group(depth);
            kit.prism(renderer, base, &bottom, &top, &hidden, &sweep);
            renderer.end_group();
        }
    }

    fn draw_dams(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        window: (usize, usize),
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let track = kit.track;
        let (start, end) = window;
        let concrete = tiled(&art.concrete);
        for dam in &track.dams {
            if dam.last < start || dam.first > end {
                continue;
            }
            let from = dam.first.max(start);
            let to = dam.last.min(end);
            if from >= to {
                continue;
            }
            let path = road_path(track, (from, 0.0), (to, 0.0));
            let surface = material(&concrete);
            let shoulder = track.shoulder(dam.first) - track.half_width(dam.first);
            let side = dam.side;
            let drop = dam.depth + DAM_FOOT;
            let knot = |offset: f32, up: f32| Knot::road(side, side * offset, up);
            kit.sweep(
                renderer,
                &path,
                &Sweep::new(
                    Shape::Loop(vec![
                        knot(shoulder, -drop),
                        knot(shoulder, 0.0),
                        knot(shoulder + DAM_CREST, 0.0),
                        knot(shoulder + DAM_CREST + drop * DAM_BATTER, -drop),
                    ]),
                    surface,
                    DAM_TEXELS,
                )
                .bias(LANDSCAPE_BIAS - 80)
                .caps(from == dam.first, to == dam.last),
            );
        }
    }

    fn draw_bridges(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        kit: &Kit,
        window: (usize, usize),
        material: &dyn Fn(&Image) -> Surface,
    ) {
        let track = kit.track;
        let (start, end) = window;
        let deck = |index: usize| track.is_deck(index) && track.humpback_at(index).is_none();
        let mut index = start;
        while index < end {
            if !deck(index) {
                index += 1;
                continue;
            }
            let mut last = index;
            while last + 1 < end && deck(last + 1) {
                last += 1;
            }
            let run = (index, last + 1);
            index = last + 1;
            let caps = (
                run.0 == start || !deck(run.0 - 1),
                run.1 >= end || !deck(run.1),
            );
            let ravine = (run.0..=run.1).any(|near| track.spans_ravine(near));
            let facing = tiled(&if ravine {
                art.bridge_wall(track.ground_at(run.0))
            } else if hash(track.seed, run.0 as u64 / 32, 5) & 1 == 0 {
                art.metal_blue
            } else {
                art.metal_red
            });
            let side_surface = material(&facing);
            let concrete = material(&tiled(&art.concrete));
            let path = road_path(track, (run.0, 0.0), (run.1, 0.0));
            for side in [-1.0f32, 1.0] {
                let knot = |offset: f32, up: f32| Knot::road(side, side * offset, up);
                kit.sweep(
                    renderer,
                    &path,
                    &Sweep::new(
                        Shape::Loop(vec![
                            knot(0.0, -FASCIA),
                            knot(0.0, PARAPET),
                            knot(STRUCTURE_KERB + PARAPET_THICKNESS, PARAPET),
                            knot(STRUCTURE_KERB + PARAPET_THICKNESS, -FASCIA),
                        ]),
                        side_surface,
                        STONE_TEXELS,
                    )
                    .bias(ROAD_BIAS + 20)
                    .caps(caps.0, caps.1),
                );
            }
            let underside = Shape::Strip(vec![
                Knot::road(1.0, STRUCTURE_KERB, -FASCIA),
                Knot::road(-1.0, -STRUCTURE_KERB, -FASCIA),
            ]);
            kit.sweep(
                renderer,
                &path,
                &Sweep::new(underside, concrete, STONE_TEXELS)
                    .tint(scale_rgb([128, 128, 128], 0.5))
                    .bias(ROAD_BIAS + 30),
            );
            let pier = if ravine { side_surface } else { concrete };
            for number in (run.0..run.1).filter(|number| number % PIER_SPACING == 0) {
                let frame = &road_path(track, (number, 0.0), (number + 1, 0.0))[0];
                let heading = (-frame.right.1).atan2(frame.right.0);
                for edge in [-0.5f32, 0.5] {
                    let top = kit.place(frame, &Knot::road(edge, 0.0, -FASCIA));
                    let foot = (kit.ground)(top[0], top[2]) - PIER_SINK;
                    if foot >= top[1] {
                        continue;
                    }
                    kit.block(
                        renderer,
                        [top[0], foot, top[2]],
                        heading,
                        (PIER_HALF, PIER_HALF, top[1] - foot),
                        &Sweep::new(Shape::Strip(Vec::new()), pier, PIER_TEXELS)
                            .bias(ROAD_BIAS + 25),
                    );
                }
            }
        }
    }

    fn draw_humpbacks(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        track: &Track,
        window: (usize, usize),
        lighting: Lighting,
        faded: &dyn Fn(&Image, f32, f32) -> Surface,
    ) {
        let (start, end) = window;
        let lit = |shade: f32, x: f32, z: f32| {
            let base = [0, 1, 2].map(|c| {
                let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32 * shade) / 255.0;
                (128.0 * light).clamp(0.0, 255.0) as u8
            });
            lighting.lit_by_beam(base, x, z)
        };
        for hump in &track.humpbacks {
            if hump.last < start || hump.first > end {
                continue;
            }
            let stone = tiled(&art.bridge_wall(track.ground_at(hump.first)));
            let anchor = track.sample(hump.first);
            let origin = world_to_psx(anchor.x, anchor.y, anchor.z);
            renderer.set_object(origin, Mat3Fx12::IDENTITY);
            let local = |x: f32, y: f32, z: f32| {
                let position = world_to_psx(x, y, z);
                Vec3i16::new(
                    (position.x - origin.x) as i16,
                    (position.y - origin.y) as i16,
                    (position.z - origin.z) as i16,
                )
            };
            let arch = |along: f32| {
                let t = (along / hump.span).clamp(-1.0, 1.0);
                hump.spring + (hump.crown - hump.spring) * (1.0 - t * t).sqrt()
            };
            let mut stations = Vec::new();
            for index in hump.first..hump.last {
                for step in 0..HUMP_STEPS {
                    stations.push((index, step as f32 / HUMP_STEPS as f32));
                }
            }
            stations.push((hump.last, 0.0));
            let point = |(index, t): (usize, f32), side: f32, extra: f32| {
                let (a, b) = (track.sample(index), track.sample(index + 1));
                let lerp = |from: f32, to: f32| from + (to - from) * t;
                let (x, z) = (lerp(a.x, b.x), lerp(a.z, b.z));
                let half = track.half_width(index) + STRUCTURE_KERB + extra;
                let (rx, rz) = a.right();
                let (px, pz) = (x + rx * half * side, z + rz * half * side);
                let deck =
                    lerp(a.y, b.y) + track.side_height(index, track.half_width(index) * side);
                let along = (x - hump.x) * hump.forward.0 + (z - hump.z) * hump.forward.1;
                let bottom = if along.abs() < hump.span {
                    arch(along)
                } else {
                    self.landscape.height_at(track, px, pz) - HUMP_FOOTING
                };
                Station {
                    x: px,
                    z: pz,
                    deck,
                    top: deck + PARAPET,
                    bottom: bottom.min(deck),
                    along,
                }
            };
            let v =
                |height: f32| ((hump.crown + 2.0 - height) * HUMP_TEXELS).clamp(0.0, 255.0) as u8;
            let u = |along: f32| ((along + hump.span + 8.0) * HUMP_TEXELS).clamp(0.0, 255.0) as u8;
            let mut face = |corners: [(&Station, f32, u8, u8); 4], shade: f32, bias: i32| {
                let points = corners.map(|(station, y, u, v)| {
                    Point::new(
                        local(station.x, y, station.z),
                        lit(shade, station.x, station.z),
                        (u, v),
                    )
                });
                renderer.polygon(
                    &points,
                    faded(&stone, corners[0].0.x, corners[0].0.z),
                    bias,
                    0,
                );
            };
            let thickness = (HUMP_WALL * HUMP_TEXELS) as u8;
            for (number, pair) in stations.windows(2).enumerate() {
                for side in [-1.0f32, 1.0] {
                    let (inner_a, inner_b) = (point(pair[0], side, 0.0), point(pair[1], side, 0.0));
                    let (outer_a, outer_b) = (
                        point(pair[0], side, HUMP_WALL),
                        point(pair[1], side, HUMP_WALL),
                    );
                    face(
                        [
                            (&outer_a, outer_a.top, u(outer_a.along), v(outer_a.top)),
                            (&outer_b, outer_b.top, u(outer_b.along), v(outer_b.top)),
                            (
                                &outer_a,
                                outer_a.bottom,
                                u(outer_a.along),
                                v(outer_a.bottom),
                            ),
                            (
                                &outer_b,
                                outer_b.bottom,
                                u(outer_b.along),
                                v(outer_b.bottom),
                            ),
                        ],
                        0.75,
                        ROAD_BIAS + 20,
                    );
                    face(
                        [
                            (&inner_a, inner_a.top, u(inner_a.along), v(inner_a.top)),
                            (&inner_b, inner_b.top, u(inner_b.along), v(inner_b.top)),
                            (&inner_a, inner_a.deck, u(inner_a.along), v(inner_a.deck)),
                            (&inner_b, inner_b.deck, u(inner_b.along), v(inner_b.deck)),
                        ],
                        0.9,
                        ROAD_BIAS + 20,
                    );
                    face(
                        [
                            (&inner_a, inner_a.top, u(inner_a.along), 0),
                            (&inner_b, inner_b.top, u(inner_b.along), 0),
                            (&outer_a, outer_a.top, u(outer_a.along), thickness),
                            (&outer_b, outer_b.top, u(outer_b.along), thickness),
                        ],
                        1.0,
                        ROAD_BIAS + 10,
                    );
                    let ends = [
                        (0, &inner_a, &outer_a),
                        (stations.len() - 2, &inner_b, &outer_b),
                    ];
                    for (end, inner, outer) in ends {
                        if number == end {
                            face(
                                [
                                    (inner, inner.top, 0, v(inner.top)),
                                    (outer, outer.top, thickness, v(outer.top)),
                                    (inner, inner.bottom, 0, v(inner.bottom)),
                                    (outer, outer.bottom, thickness, v(outer.bottom)),
                                ],
                                0.6,
                                ROAD_BIAS + 20,
                            );
                        }
                    }
                }
                let (la, lb) = (
                    point(pair[0], -1.0, HUMP_WALL),
                    point(pair[1], -1.0, HUMP_WALL),
                );
                let (ra, rb) = (
                    point(pair[0], 1.0, HUMP_WALL),
                    point(pair[1], 1.0, HUMP_WALL),
                );
                if la.along.abs() < hump.span && lb.along.abs() < hump.span {
                    let width = (HUMP_TEXELS * 6.0) as u8;
                    face(
                        [
                            (&la, la.bottom, 0, u(la.along)),
                            (&ra, ra.bottom, width, u(la.along)),
                            (&lb, lb.bottom, 0, u(lb.along)),
                            (&rb, rb.bottom, width, u(lb.along)),
                        ],
                        0.15,
                        ROAD_BIAS + 40,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_puddles(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        camera: &Camera,
        track: &Track,
        window: (usize, usize),
        lighting: Lighting,
        fog_tint: &dyn Fn(&Image) -> Rgb,
    ) {
        let shine = lerp_rgb(lighting.sky_horizon, lighting.sky_top, 0.3);
        let water = tiled(&art.water);
        let water_tint = lighting.fog;
        let water_at = |x: f32, z: f32| {
            let band = fog_band(fog_amount((x - camera.x).hypot(z - camera.z)));
            Surface::textured(band_image(&water, band).texture)
                .tinted(water_tint)
                .blended(BlendMode::AddQuarter)
        };
        let time = self.time;
        let ice = tiled(&art.ice);
        let ice_surface = Surface::textured(ice.texture).tinted(fog_tint(&ice));
        let ice_tint = [0, 1, 2].map(|c| {
            let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32 * 0.9) / 255.0;
            (128.0 * light * ICE_SHADE[c]).clamp(0.0, 255.0) as u8
        });
        let puddle_tint = scale_rgb(shine, PUDDLE_SHEEN);
        let ripple = (time * PUDDLE_DRIFT).rem_euclid(64.0);
        let puddle_uv = |x: f32, z: f32| {
            (
                (48.0 + ripple + x * PUDDLE_TEXELS).clamp(0.0, 255.0) as u8,
                (48.0 + z * PUDDLE_TEXELS).clamp(0.0, 255.0) as u8,
            )
        };
        let (start, end) = window;
        for index in start..end {
            let Some(puddle) = track.puddle(index) else {
                continue;
            };
            renderer.set_object(
                world_to_psx(puddle.x, puddle.y + 0.03, puddle.z),
                Mat3Fx12::IDENTITY,
            );
            let (look, tint) = if puddle.frozen {
                (ice_surface, ice_tint)
            } else {
                (water_at(puddle.x, puddle.z), puddle_tint)
            };
            let (sin, cos) = puddle.heading.sin_cos();
            let rim = |step: usize| {
                let angle = step as f32 / 8.0 * std::f32::consts::TAU;
                let along = angle.cos() * puddle.radius * 1.4;
                let across = angle.sin() * puddle.radius;
                let x = sin * along + cos * across;
                let z = cos * along - sin * across;
                Point::new(
                    Vec3i16::new(units(x) as i16, 0, units(z) as i16),
                    lighting.lit_by_beam(tint, puddle.x + x, puddle.z + z),
                    puddle_uv(x, z),
                )
            };
            let centre = Point::new(
                Vec3i16::new(0, 0, 0),
                lighting.lit_by_beam(tint, puddle.x, puddle.z),
                puddle_uv(0.0, 0.0),
            );
            for step in 0..8 {
                renderer.polygon(&[centre, rim(step + 1), rim(step)], look, WATER_BIAS, 0);
            }
        }
    }

    fn draw_sky(
        &self,
        renderer: &mut Renderer,
        art: &Art,
        track: &Track,
        camera: &Camera,
        distance: f32,
        lighting: Lighting,
    ) {
        let biomes = &track.biomes;
        let top = lighting.sky_top;
        let horizon_color = lighting.sky_horizon;
        let fog = lighting.fog;
        let horizon =
            (SCREEN_HEIGHT as f32 / 2.0 - camera.pitch.tan() * PROJECTION_H as f32) as i16;
        let horizon = horizon.clamp(-200, 400);
        let back = OT_SIZE - 1;
        if lighting.daylight < 0.6 {
            draw_stars(
                renderer,
                track.seed,
                camera,
                horizon,
                1.0 - lighting.daylight / 0.6,
            );
        }
        let ground = lerp_rgb(
            biomes.color(distance, |b| b.ground_dark),
            biomes.color(distance, |b| b.ground_light),
            0.5,
        );
        let ground = scale_rgb(ground, lighting.shade());
        let far_ground = lerp_rgb(fog, ground, 0.45);
        let near_ground = scale_rgb(ground, 0.8);
        let band = 20;
        renderer.ot.add_at(
            back,
            screen_quad(
                0,
                horizon,
                SCREEN_WIDTH as i16,
                band,
                [fog, fog, far_ground, far_ground],
                None,
            ),
        );
        let lower = horizon + band;
        if lower < SCREEN_HEIGHT as i16 {
            renderer.ot.add_at(
                back,
                screen_quad(
                    0,
                    lower,
                    SCREEN_WIDTH as i16,
                    SCREEN_HEIGHT as i16 - lower + 2,
                    [far_ground, far_ground, near_ground, near_ground],
                    None,
                ),
            );
        }
        if horizon > 0 {
            renderer.ot.add_at(
                back,
                screen_quad(
                    0,
                    -2,
                    SCREEN_WIDTH as i16,
                    horizon + 2,
                    [top, top, horizon_color, horizon_color],
                    None,
                ),
            );
        }

        let (biome_a, biome_b, blend) = biomes.at(distance);
        let biome_index = if blend < 0.5 { biome_a } else { biome_b };
        if let Some(backdrop) = art.backdrop(biome_index) {
            let tint = scale_rgb(
                lerp_rgb([128, 128, 128], BACKDROP_DUSK, lighting.warmth),
                lighting.shade(),
            );
            draw_backdrop(renderer, &backdrop, tint, backdrop_band());
            return;
        }
        let (style_a, style_b, t) = biomes.mix(distance, |b| b.horizon);
        let silhouette_color = biomes.color(distance, |b| b.horizon_color);
        let far = lerp_rgb(silhouette_color, fog, 0.35);
        let base = lerp_rgb(silhouette_color, fog, 0.75);
        renderer.set_sky_object(Mat3Fx12::IDENTITY);
        renderer.force_bucket = Some(OT_SIZE - 2);
        let fog_enabled = renderer.fog_enabled;
        renderer.fog_enabled = false;
        let segments = 64;
        let radius = 28000.0;
        let height_at = |style: Horizon, segment: usize| -> f32 {
            let position = segment as f32 / segments as f32 * 16.0;
            let seed = track.seed ^ 0x40a1;
            match style {
                Horizon::Hills => {
                    700.0
                        + value_noise(seed, position) * 1600.0
                        + value_noise(seed ^ 9, position * 3.0) * 500.0
                }
                Horizon::Peaks => {
                    let ridge = value_noise(seed, position * 1.5);
                    600.0 + ridge * ridge * 4200.0 + hash_float(seed, segment as u64, 1) * 700.0
                }
                Horizon::Mesas => {
                    let plateau = value_noise(seed, position * 0.8);
                    if plateau > 0.5 {
                        2200.0 + hash_float(seed, segment as u64 / 3, 2) * 300.0
                    } else {
                        400.0 + plateau * 400.0
                    }
                }
                Horizon::Flat => 250.0 + value_noise(seed, position * 4.0) * 350.0,
            }
        };
        let ground_level = 1400i16;
        for segment in 0..segments {
            let corner = |index: usize| {
                let theta = index as f32 / segments as f32 * std::f32::consts::TAU;
                let height = height_at(style_a, index % segments) * (1.0 - t)
                    + height_at(style_b, index % segments) * t;
                (
                    (theta.sin() * radius) as i16,
                    (theta.cos() * radius) as i16,
                    -(height as i16) + ground_level / 4,
                )
            };
            let (ax, az, ay) = corner(segment);
            let (bx, bz, by) = corner(segment + 1);
            let snowy = |height: i16| {
                if height < -3000 {
                    lerp_rgb(far, [235, 240, 250], 0.7)
                } else {
                    far
                }
            };
            let points = [
                Point::new(Vec3i16::new(bx, by, bz), snowy(by), (0, 0)),
                Point::new(Vec3i16::new(ax, ay, az), snowy(ay), (0, 0)),
                Point::new(Vec3i16::new(bx, ground_level, bz), base, (0, 0)),
                Point::new(Vec3i16::new(ax, ground_level, az), base, (0, 0)),
            ];
            renderer.polygon(&points, Surface::gouraud(), 0, 0);
        }
        renderer.fog_enabled = fog_enabled;
        renderer.force_bucket = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ground(
        &self,
        renderer: &mut Renderer,
        vram: &Vram,
        atlas: &Atlas,
        art: &Art,
        track: &Track,
        from_index: usize,
        window: (usize, usize),
        lighting: Lighting,
        waters: &Waters,
    ) {
        let (start, end) = window;
        let light = |base: f32| -> Rgb {
            let sun = lighting.sun.map(|c| c as f32 / 255.0);
            let ambient = lighting.ambient.map(|c| c as f32 / 255.0);
            [0, 1, 2].map(|c| ((ambient[c] + sun[c] * base) * 128.0).clamp(0.0, 255.0) as u8)
        };
        let mut averages: Vec<((u8, u8, u8, u8), Rgb)> = Vec::new();
        let mut average_of = |image: &Image| -> Rgb {
            let key = (image.texture.page.x, image.texture.page.y, image.u, image.v);
            if let Some((_, average)) = averages.iter().find(|(entry, _)| *entry == key) {
                return *average;
            }
            let average = atlas.average(vram, image);
            averages.push((key, average));
            average
        };

        let mut chunk_start = start;
        while chunk_start < end {
            let chunk_end = (chunk_start + CHUNK).min(end);
            let anchor = track.sample(chunk_start);
            let origin = world_to_psx(anchor.x, anchor.y, anchor.z);
            renderer.set_object(origin, Mat3Fx12::IDENTITY);
            let local = |x: f32, y: f32, z: f32| {
                let position = world_to_psx(x, y, z);
                Vec3i16::new(
                    (position.x - origin.x) as i16,
                    (position.y - origin.y) as i16,
                    (position.z - origin.z) as i16,
                )
            };
            let mut sections: Vec<Vec<RibbonVertex>> = Vec::with_capacity(CHUNK + 1);
            let mut laterals: Vec<Vec<f32>> = Vec::with_capacity(CHUNK + 1);
            let mut centres: Vec<u16> = Vec::with_capacity(CHUNK + 1);
            let mut wets: Vec<Vec<Corner>> = Vec::with_capacity(CHUNK + 1);
            for index in chunk_start..=chunk_end {
                let sample = track.sample(index);
                let (rx, rz) = sample.right();
                let half = track.half_width(index);
                let deck = track.is_structure(index);
                let dam = track.dam_at(index).is_some();
                let outer = [if deck {
                    half + STRUCTURE_KERB
                } else {
                    track.shoulder(index)
                }];
                let mut offsets: Vec<f32> = outer.iter().rev().map(|offset| -offset).collect();
                offsets.extend(track.surface_nodes(index));
                offsets.extend(outer);
                let slope_light = 0.75 + sample.curvature.abs().min(0.05) * 2.0;
                let mut row = Vec::with_capacity(offsets.len());
                let mut row_laterals = Vec::with_capacity(offsets.len());
                let mut row_wets = Vec::with_capacity(offsets.len());
                for &offset in &offsets {
                    let lateral = track.drawn_lateral(index, offset);
                    let x = sample.x + rx * lateral;
                    let z = sample.z + rz * lateral;
                    let height = if deck && offset.abs() > half + 0.01 {
                        track.side_height(index, half * lateral.signum())
                    } else if dam {
                        track.side_height(index, lateral)
                    } else if offset.abs() > half + 0.01 {
                        self.landscape.height_at(track, x, z) - sample.y + 0.05
                    } else {
                        track.side_height(index, lateral)
                    };
                    let outward = lateral + lateral.signum();
                    let bank = track.side_height(index, outward) + sample.sink(outward) - height;
                    let along = if offset.abs() <= half + 0.01 && index > 0 {
                        let level =
                            |near: usize| track.sample(near).y + track.side_height(near, offset);
                        (level(index + 1) - level(index - 1)) / (2.0 * SAMPLE)
                    } else {
                        0.0
                    };
                    let (fx, fz) = sample.forward();
                    let toward_sun =
                        lighting.sun_direction[0] * fx + lighting.sun_direction[2] * fz;
                    let shade = (slope_light - bank * 0.35 - along * toward_sun * ALONG_SHADE)
                        .clamp(0.35, 1.1);
                    row.push((local(x, sample.y + height, z), shade, height, x, z));
                    row_laterals.push(lateral);
                    row_wets.push(Corner {
                        x,
                        z,
                        ground: sample.y + height,
                        water: track.water_surface(
                            x,
                            z,
                            Some(RoadPoint {
                                index,
                                t: 0.0,
                                along: 0.0,
                                lateral,
                                distance: lateral.abs(),
                                overshoot: 0.0,
                            }),
                        ),
                    });
                }
                centres.push(renderer.depth_of(local(sample.x, sample.y, sample.z)));
                sections.push(row);
                laterals.push(row_laterals);
                wets.push(row_wets);
            }
            for row in 0..chunk_end - chunk_start {
                let index = chunk_start + row;
                if track.is_gap(index) {
                    continue;
                }
                let textured = index.abs_diff(from_index) < TEXTURED_SAMPLES;
                let near_row = index.abs_diff(from_index) <= 3;
                let row_depth = (centres[row] as u32 + centres[row + 1] as u32) / 2;
                let darkness = if track.is_tunnel(index) {
                    TUNNEL_DARK
                } else {
                    1.0
                };
                let (a, b, t) = track.biomes.at(Track::distance(index));
                let key = hash_float(track.seed ^ 0x90ad, index as u64 / 2, 0);
                let pick = |kind: Kind, first: Image, second: Image, tile: bool| match art
                    .blends
                    .choose(kind, (a, b), t, key)
                {
                    Choice::First => first,
                    Choice::Second => second,
                    Choice::Mix(mix) if tile => tiled(&mix),
                    Choice::Mix(mix) => mix,
                };
                let (first, second) = (&BIOMES[a], &BIOMES[b]);
                let biome = if t > 0.5 { second } else { first };
                let narrow = track.half_width(index) < SINGLE_TRACK_HALF;
                let variant = if biome.road == Road::Snow {
                    let wear =
                        value_noise(track.seed ^ 0x5e0, Track::distance(index) / SNOW_WEAR_RUN)
                            + if narrow { SNOW_NARROW_WEAR } else { 0.0 };
                    (wear * 3.0).clamp(0.0, 2.0) as u64
                } else {
                    hash(track.seed, index as u64 / 2, 77)
                };
                let softness = track.softness(index);
                let single_track = match biome.road {
                    Road::Gravel | Road::Mud if narrow => Some(art.road_single),
                    _ => None,
                };
                let slab = track.ford_slab(index) || track.ford_slab(index + 1);
                let road_image = if slab {
                    tiled(&art.concrete)
                } else if track.paved(index) {
                    *art.road(Road::Tarmac, variant)
                } else if let Some(single) = single_track {
                    single
                } else {
                    pick(
                        Kind::Road,
                        *art.road(first.road, variant),
                        *art.road(second.road, variant),
                        false,
                    )
                };
                let grassy_verge = matches!(biome.ground, Ground::Grass | Ground::Leaves);
                let ground_image = match (art.ground(first.ground), art.ground(second.ground)) {
                    (Some(from), Some(to)) => {
                        Some(pick(Kind::Ground, tiled(from), tiled(to), true))
                    }
                    _ => None,
                };
                let cliff_image = pick(
                    Kind::Cliff,
                    art.cliff(first.ground, index as u64),
                    art.cliff(second.ground, index as u64),
                    true,
                );
                let strips = sections[row].len() - 1;
                let (road_from, road_to) = (1, strips - 1);
                for strip in 0..strips {
                    let is_road = (road_from..road_to).contains(&strip);
                    let is_verge = strip + 1 == road_from || strip == road_to;
                    let width = (laterals[row][strip + 1] - laterals[row][strip])
                        .abs()
                        .max(0.01);
                    let rise = (sections[row][strip + 1].2 - sections[row][strip].2).abs();
                    let steep = !is_road && rise / width > 0.8;
                    let (image, windowed, faded, bias, shade_scale) = if is_road {
                        (
                            road_image,
                            slab,
                            true,
                            ROAD_BIAS,
                            1.0 - SOFT_SHADE * softness,
                        )
                    } else if steep {
                        (cliff_image, true, true, STRIP_BIAS, 0.95)
                    } else if is_verge && grassy_verge {
                        (tiled(&art.verge_dirt), true, true, ROAD_BIAS, 0.9)
                    } else if let Some(ground) = ground_image {
                        (
                            ground,
                            true,
                            true,
                            if is_verge { ROAD_BIAS } else { STRIP_BIAS },
                            if is_verge { 0.8 } else { 1.0 },
                        )
                    } else {
                        (
                            atlas.ground,
                            false,
                            false,
                            if is_verge { ROAD_BIAS } else { STRIP_BIAS },
                            if is_verge { 0.85 } else { 1.0 },
                        )
                    };
                    let average = average_of(&image);
                    let (u0, u1, v0) = if windowed {
                        let span = ((width * 8.0) as u32).clamp(4, 255) as u8;
                        (
                            0u8,
                            span - 1,
                            if index.is_multiple_of(2) { 0u8 } else { 32 },
                        )
                    } else {
                        (
                            image.u,
                            image.u.wrapping_add(image.width).wrapping_sub(1),
                            image.v + if index.is_multiple_of(2) { 0 } else { 32 },
                        )
                    };
                    let (u0, u1) = if is_road && !windowed {
                        let nodes = track.surface_nodes(index);
                        let across = |node: usize| {
                            let fraction = (nodes[node] - nodes[0]) / (nodes[4] - nodes[0]);
                            u0 + (fraction * (u1 - u0) as f32).round() as u8
                        };
                        let first = strip - road_from;
                        (across(first), across(first + 1))
                    } else if is_road {
                        let nodes = track.surface_nodes(index);
                        let first = strip - road_from;
                        let at = |node: usize| {
                            ((nodes[node] - nodes[0]) * 8.0).round().clamp(0.0, 255.0) as u8
                        };
                        (at(first), at(first + 1))
                    } else {
                        (u0, u1)
                    };
                    let v1 = v0 + 31;
                    let corner = |r: usize, s: usize, u: u8, v: u8| {
                        let (position, shade, _, x, z) = sections[r][s];
                        let lit = lighting.lit_by_beam(
                            scale_rgb(light(shade * shade_scale), darkness),
                            x,
                            z,
                        );
                        let color = if textured {
                            lit
                        } else {
                            [0, 1, 2]
                                .map(|k| ((average[k] as u32 * lit[k] as u32) / 128).min(255) as u8)
                        };
                        Point::new(position, color, (u, v))
                    };
                    let points = if steep {
                        let height = |r: usize, s: usize| -sections[r][s].2 * CLIFF_TEXELS;
                        let rises = [
                            height(row + 1, strip),
                            height(row + 1, strip + 1),
                            height(row, strip),
                            height(row, strip + 1),
                        ];
                        let lowest = rises.iter().copied().fold(f32::MAX, f32::min);
                        let base = (lowest / CLIFF_TILE).floor() * CLIFF_TILE;
                        let v = |rise: f32| (rise - base).clamp(0.0, 255.0) as u8;
                        let along = ((index % 2) as f32 * SAMPLE * CLIFF_TEXELS) as u8;
                        let next = along + (SAMPLE * CLIFF_TEXELS) as u8 - 1;
                        [
                            corner(row + 1, strip, next, v(rises[0])),
                            corner(row + 1, strip + 1, next, v(rises[1])),
                            corner(row, strip, along, v(rises[2])),
                            corner(row, strip + 1, along, v(rises[3])),
                        ]
                    } else {
                        [
                            corner(row + 1, strip, u0, v0),
                            corner(row + 1, strip + 1, u1, v0),
                            corner(row, strip, u0, v1),
                            corner(row, strip + 1, u1, v1),
                        ]
                    };
                    let surface = if textured && faded {
                        let distance = index.abs_diff(from_index) as f32 * SAMPLE;
                        let band = fog_band(fog_amount(distance));
                        Surface::textured(band_image(&image, band).texture).tinted(lighting.fog)
                    } else if textured {
                        Surface::textured(image.texture)
                            .tinted(fog_tint_from(average, lighting.fog))
                    } else {
                        Surface::gouraud()
                    };
                    let subdivide = if near_row {
                        3
                    } else if textured {
                        1
                    } else {
                        0
                    };
                    let lateral_push = if is_road { 0 } else { 6 };
                    let depth = if is_road {
                        row_depth
                    } else {
                        [
                            (row, strip),
                            (row, strip + 1),
                            (row + 1, strip),
                            (row + 1, strip + 1),
                        ]
                        .iter()
                        .map(|&(r, k)| renderer.depth_of(sections[r][k].0) as u32)
                        .sum::<u32>()
                            / 4
                    };
                    renderer.force_otz = Some(depth);
                    renderer.polygon(&points, surface, bias + lateral_push, subdivide);
                    let quad = [
                        wets[row + 1][strip],
                        wets[row + 1][strip + 1],
                        wets[row][strip],
                        wets[row][strip + 1],
                    ];
                    if Waters::wet(&quad) {
                        for triangle in [[0, 1, 2], [1, 2, 3]] {
                            waters.triangle(
                                renderer,
                                triangle.map(|corner| quad[corner]),
                                (anchor.x, anchor.y, anchor.z),
                                textured,
                                bias + lateral_push + WATER_LIFT,
                                subdivide,
                            );
                        }
                    }
                    renderer.force_otz = None;
                }
            }
            chunk_start = chunk_end;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_props(
        &self,
        renderer: &mut Renderer,
        atlas: &Atlas,
        art: &Art,
        track: &Track,
        camera: &Camera,
        window: (usize, usize),
        lighting: Lighting,
    ) {
        let (start, end) = window;
        let right = (camera.yaw.cos(), -camera.yaw.sin());
        let lit = lerp_rgb(lighting.ambient, lighting.sun, 0.8)
            .map(|c| ((c as u32 * 128) / 200).min(255) as u8);
        let notes: Vec<_> = track
            .upcoming_notes(start, 24)
            .filter(|note| {
                matches!(
                    note.kind,
                    NoteKind::Turn {
                        severity: 0..=3,
                        ..
                    }
                )
            })
            .copied()
            .collect();
        let band_at = |x: f32, z: f32| {
            let distance = ((x - camera.x).powi(2) + (z - camera.z).powi(2)).sqrt();
            fog_band(fog_amount(distance))
        };

        for index in start..end {
            if track.is_structure(index) || track.near_gap(index, 2) {
                continue;
            }
            let sample = track.sample(index);
            let distance = Track::distance(index);
            let (a, b, t) = track.biomes.at(distance);
            let character = track.character(index);
            renderer.set_object(
                world_to_psx(sample.x, sample.y, sample.z),
                Mat3Fx12::IDENTITY,
            );
            let row_depth = renderer.depth_of(Vec3i16::default()) as u32;
            for side in [-1.0f32, 1.0] {
                let side_key = hash(track.seed, index as u64, side as i64 as u64);
                let biome = if hash_float(side_key, 1, 0) < t {
                    &BIOMES[b]
                } else {
                    &BIOMES[a]
                };
                let boundary = track.boundary(index, side);
                let drop_side = character.ledge != 0.0 && character.ledge.signum() != side
                    || character.ridge > 0.5;
                let density = (biome.density
                    * (1.0 + character.forest * 1.3)
                    * (1.0 - character.open * 0.65))
                    .min(0.97);
                let count = 1 + (character.forest * 2.6 * hash_float(side_key, 5, 0)) as usize;
                for slot in 0..count {
                    let key = hash(side_key, slot as u64, 11);
                    if hash_float(key, 2, 0) >= density {
                        continue;
                    }
                    let crowded = slot > 0 || character.forest > 0.5;
                    let options: Vec<(Prop, f32)> = biome
                        .props
                        .iter()
                        .copied()
                        .filter(|(prop, _)| {
                            matches!(prop, Prop::Spectator | Prop::FencePost | Prop::HayBale)
                        })
                        .filter(|_| !crowded)
                        .collect();
                    if options.is_empty() {
                        continue;
                    }
                    let weights: Vec<f32> = options.iter().map(|(_, weight)| *weight).collect();
                    let mut chooser = Rng::new(key);
                    let prop = options[chooser.pick_weighted(&weights)].0;
                    if drop_side && matches!(prop, Prop::Spectator | Prop::FencePost) {
                        continue;
                    }
                    if prop == Prop::FencePost && track.obstacle(index, side).is_some() {
                        continue;
                    }
                    let spread = if crowded { 12.0 } else { 30.0 };
                    let lateral = match prop {
                        Prop::FencePost => side * (boundary + 0.5),
                        Prop::Spectator => side * (boundary + 1.0 + hash_float(key, 3, 0) * 3.0),
                        _ => {
                            side * (boundary
                                + 1.0
                                + hash_float(key, 3, 0).powi(2) * spread
                                + slot as f32 * 3.0)
                        }
                    };
                    if track.in_forest(index, lateral) {
                        continue;
                    }
                    if lateral.abs() > sample.clearance(lateral).min(sample.fold(lateral)) - 1.5 {
                        continue;
                    }
                    let along =
                        (hash_float(key, 6, 0) - 0.5) * SAMPLE * if crowded { 1.0 } else { 0.0 };
                    let scale = if prop == Prop::Spectator {
                        SPECTATOR_SCALE.0
                            + hash_float(key, 4, 0) * (SPECTATOR_SCALE.1 - SPECTATOR_SCALE.0)
                    } else {
                        0.8 + hash_float(key, 4, 0) * 0.5
                    };
                    let (fx, fz) = sample.forward();
                    let (x, z) = sample.offset(lateral);
                    let (x, z) = (x + fx * along, z + fz * along);
                    if track.riverbed(x, z)
                        || self.landscape.slope_at(track, x, z) > prop.max_slope()
                    {
                        continue;
                    }
                    let y = self.landscape.height_at(track, x, z);
                    let band = band_at(x, z);
                    renderer.set_object(world_to_psx(x, y, z), Mat3Fx12::IDENTITY);
                    renderer.force_otz = Some(renderer.depth_of(Vec3i16::default()) as u32);
                    if prop == Prop::Boulder {
                        self.boulder(
                            renderer,
                            &atlas.stone.in_fog_band(band),
                            [x, y, z],
                            scale * 1.4,
                            key,
                            lighting,
                        );
                        continue;
                    }
                    let (image, width, height, photo) = self.prop_image(atlas, art, prop, key);
                    let image = if photo {
                        band_image(&image, band)
                    } else {
                        image.in_fog_band(band)
                    };
                    self.billboard(
                        renderer,
                        &image,
                        [x, y, z],
                        width * scale,
                        height * scale,
                        right,
                        lighting.lit_by_beam(lit, x, z),
                        lighting.lit_by_beam(lit, x, z),
                    );
                }
            }
            renderer.force_otz = Some(row_depth + 20);
            if let Some(note) = notes.iter().find(|note| {
                index >= note.start && index < note.end && (index - note.start) % 3 == 0
            }) {
                if let NoteKind::Turn {
                    direction,
                    severity: 0..=CHEVRON_SEVERITY,
                } = note.kind
                {
                    let outside = -direction.sign();
                    let lateral = outside * (track.shoulder(index) + CHEVRON_SETBACK);
                    let (x, z) = sample.offset(lateral);
                    let y = self.landscape.height_at(track, x, z);
                    let road =
                        sample.y + track.side_height(index, track.half_width(index) * outside);
                    let level = (y - road).abs() < CHEVRON_LEVEL;
                    if level
                        && !track.riverbed(x, z)
                        && track
                            .obstacle(index, outside)
                            .is_none_or(|obstacle| obstacle.barrier || obstacle.trees)
                    {
                        let glow = lighting.reflection(x, z);
                        let band = (band_at(x, z) as f32 * (1.0 - glow)).round() as u8;
                        let mirror = direction.sign() > 0.0;
                        self.chevron(
                            renderer,
                            &atlas.chevron.in_fog_band(band),
                            track,
                            index,
                            mirror,
                            [x, y, z],
                            lerp_rgb(lighting.lit_by_beam(lit, x, z), REFLECT_COLOR, glow),
                            lighting.lit_by_beam(lit, x, z),
                        );
                    }
                }
            }
            if let Some(sign) = road_sign(track, index) {
                let lateral = -(track.shoulder(index) + SIGN_SETBACK)
                    .min(sample.clearance(-1.0) - SIGN_SETBACK);
                let (x, z) = sample.offset(lateral);
                if !track.riverbed(x, z) {
                    let y = self.landscape.height_at(track, x, z);
                    let glow = lighting.reflection(x, z);
                    let band = (band_at(x, z) as f32 * (1.0 - glow)).round() as u8;
                    let image = band_image(&art.sign(sign.kind), band);
                    self.sign(
                        renderer,
                        &image,
                        &sample,
                        sign.mirror,
                        [x, y, z],
                        right,
                        lerp_rgb(lighting.lit_by_beam(lit, x, z), REFLECT_COLOR, glow),
                        lighting.lit_by_beam(lit, x, z),
                    );
                }
            }
            if let Some(split) = self.splits.iter().position(|&split| split == index) {
                let sample = track.sample(index);
                for side in [-1.0f32, 1.0] {
                    let lateral = side * (track.shoulder(index) + SIGN_SETBACK);
                    let (x, z) = sample.offset(lateral);
                    if track.riverbed(x, z) {
                        continue;
                    }
                    let y = self.landscape.height_at(track, x, z);
                    let glow = lighting.reflection(x, z);
                    let band = (band_at(x, z) as f32 * (1.0 - glow)).round() as u8;
                    let image = atlas.split_boards[split.min(2)].in_fog_band(band);
                    self.a_frame(
                        renderer,
                        &image,
                        &sample,
                        [x, y, z],
                        lerp_rgb(lighting.lit_by_beam(lit, x, z), REFLECT_COLOR, glow),
                    );
                }
            }
            if let Some((start, finish)) = self.sprint {
                let gate_at = [start + GATE_AHEAD, finish];
                for (gate, banner) in gate_at
                    .iter()
                    .zip([atlas.start_banner, atlas.finish_banner])
                {
                    if *gate == index {
                        let sample = track.sample(index);
                        renderer.force_otz = Some(row_depth);
                        let band = band_at(sample.x, sample.z);
                        self.gate(renderer, &banner, track, index, lit, band);
                    }
                }
                if gate_at
                    .iter()
                    .any(|&gate| gate.abs_diff(index) <= ENCLOSURE)
                {
                    self.enclosure(renderer, atlas, art, track, index, right, lit, &band_at);
                }
            }
            renderer.force_otz = Some(row_depth);
            if self.sprint.is_none() && (Track::is_checkpoint(index) || index == 8) {
                let sample = track.sample(index);
                self.gate(
                    renderer,
                    &atlas.banner,
                    track,
                    index,
                    lit,
                    band_at(sample.x, sample.z),
                );
            }
        }
        renderer.force_otz = None;
    }

    fn boulder(
        &self,
        renderer: &mut Renderer,
        image: &Image,
        base: [f32; 3],
        scale: f32,
        key: u64,
        lighting: Lighting,
    ) {
        const SIDES: usize = 7;
        let mut rng = Rng::new(key ^ 0xb0u64);
        let radius = units(rng.range(0.9, 1.7) * scale) as f32;
        let height = units(rng.range(0.7, 1.5) * scale) as f32;
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let ring = |rng: &mut Rng, level: f32, spread: f32, twist: f32| -> Vec<Vec3i16> {
            (0..SIDES)
                .map(|side| {
                    let theta = (side as f32 + twist) / SIDES as f32 * std::f32::consts::TAU;
                    let r = radius * spread * rng.range(0.75, 1.1);
                    Vec3i16::new(
                        (theta.sin() * r) as i16,
                        (-level * rng.range(0.85, 1.1)) as i16,
                        (theta.cos() * r) as i16,
                    )
                })
                .collect()
        };
        let low = ring(&mut rng, -height * 0.15, 1.0, 0.0);
        let middle = ring(&mut rng, height * 0.6, 0.85, 0.5);
        let top = Vec3i16::new(
            (rng.range(-0.2, 0.2) * radius) as i16,
            -height as i16,
            (rng.range(-0.2, 0.2) * radius) as i16,
        );
        let rotation = Mat3Fx12::rotation_y(crate::render::angle(yaw));
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), rotation);
        renderer.set_lighting(
            rotation,
            lighting.sun_direction,
            lighting.sun,
            lighting.ambient,
        );
        let fog_enabled = renderer.fog_enabled;
        renderer.fog_enabled = false;
        let step = (image.width / SIDES as u8).max(1);
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            let (u0, u1) = (
                image.u + side as u8 * step,
                image.u + side as u8 * step + step,
            );
            let (v0, v1, v2) = (
                image.v,
                image.v + image.height / 2,
                image.v.wrapping_add(image.height).wrapping_sub(1),
            );
            let mut faces: Vec<BoulderFace> = vec![
                (
                    vec![middle[side], middle[next], low[side], low[next]],
                    vec![(u0, v1), (u1, v1), (u0, v2), (u1, v2)],
                ),
                (
                    vec![top, middle[side], middle[next]],
                    vec![
                        (((u0 as u16 + u1 as u16) / 2) as u8, v0),
                        (u0, v1),
                        (u1, v1),
                    ],
                ),
            ];
            for (points, uvs) in &mut faces {
                let outward = {
                    let count = points.len() as i32;
                    let sum = points.iter().fold((0, 0, 0), |acc, p| {
                        (
                            acc.0 + p.x as i32,
                            acc.1 + p.y as i32 + (height as i32) / 2,
                            acc.2 + p.z as i32,
                        )
                    });
                    (sum.0 / count, sum.1 / count, sum.2 / count)
                };
                let normal = crate::car::normal(points);
                let facing = normal.x as i32 * outward.0
                    + normal.y as i32 * outward.1
                    + normal.z as i32 * outward.2;
                if facing < 0 {
                    points.swap(0, 1);
                    uvs.swap(0, 1);
                    if points.len() == 4 {
                        points.swap(2, 3);
                        uvs.swap(2, 3);
                    }
                }
                let normal = crate::car::normal(points);
                renderer.gte.rgbc = [128, 128, 128, 0];
                let lit = renderer.gte.nccs(normal);
                let corners: Vec<Point> = points
                    .iter()
                    .zip(uvs.iter())
                    .map(|(&p, &uv)| Point::new(p, lit, uv))
                    .collect();
                if renderer.backface(&corners) {
                    continue;
                }
                renderer.polygon(&corners, Surface::textured(image.texture), 0, 1);
            }
        }
        renderer.fog_enabled = fog_enabled;
    }

    fn prop_image(
        &self,
        atlas: &Atlas,
        art: &Art,
        prop: Prop,
        key: u64,
    ) -> (Image, f32, f32, bool) {
        let pick = |family: &Vec<Image>| family[(key % family.len() as u64) as usize];
        match prop {
            Prop::Fir => (pick(&art.fir), 4.5, 9.0, true),
            Prop::Pine => (pick(&art.pine), 5.5, 11.0, true),
            Prop::SnowFir => (pick(&art.snow_fir), 4.5, 9.0, true),
            Prop::Broadleaf => (pick(&art.broadleaf), 7.0, 14.0, true),
            Prop::Kapok => (pick(&art.kapok), 9.0, 18.0, true),
            Prop::Rainforest => (
                pick(&art.rainforest),
                RAINFOREST_SIZE.0,
                RAINFOREST_SIZE.1,
                true,
            ),
            Prop::AutumnTree => (pick(&art.autumn), 7.0, 14.0, true),
            Prop::BareTree => (pick(&art.bare), 7.0, 14.0, true),
            Prop::Joshua => (pick(&art.joshua), 4.0, 8.0, true),
            Prop::Cactus => (pick(&art.cactus), 1.8, 3.6, true),
            Prop::Rock => (pick(&art.rock), 2.6, 2.6, true),
            Prop::SnowRock => (pick(&art.snow_rock), 2.6, 2.6, true),
            Prop::SmallRock => (pick(&art.small_rock), 0.9, 0.9, true),
            Prop::Bush => (pick(&art.bush), 3.0, 2.25, true),
            Prop::Scrub => (pick(&art.scrub), 2.6, 1.95, true),
            Prop::Boulder => (atlas.stone, 2.0, 2.0, false),
            Prop::HayBale => (pick(&art.hay), 1.9, 1.4, true),
            Prop::FencePost => (atlas.post, 0.5, 1.4, false),
            Prop::Spectator => (atlas.spectators[(key % 4) as usize], 0.8, 1.75, false),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn billboard(
        &self,
        renderer: &mut Renderer,
        image: &Image,
        base: [f32; 3],
        width: f32,
        height: f32,
        right: (f32, f32),
        color: Rgb,
        tint: Rgb,
    ) {
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), Mat3Fx12::IDENTITY);
        let half = width * 0.5;
        let (dx, dz) = (units(right.0 * half) as i16, units(right.1 * half) as i16);
        let top = -units(height) as i16;
        let (u0, u1) = (image.u, image.u.wrapping_add(image.width.saturating_sub(1)));
        let (v0, v1) = (image.v, image.v.wrapping_add(image.height).wrapping_sub(1));
        let points = [
            Point::new(Vec3i16::new(-dx, top, -dz), color, (u0, v0)),
            Point::new(Vec3i16::new(dx, top, dz), color, (u1, v0)),
            Point::new(Vec3i16::new(-dx, 0, -dz), color, (u0, v1)),
            Point::new(Vec3i16::new(dx, 0, dz), color, (u1, v1)),
        ];
        renderer.polygon(&points, Surface::textured(image.texture).tinted(tint), 0, 1);
    }

    #[allow(clippy::too_many_arguments)]
    fn chevron(
        &self,
        renderer: &mut Renderer,
        image: &Image,
        track: &Track,
        index: usize,
        mirror: bool,
        base: [f32; 3],
        color: Rgb,
        tint: Rgb,
    ) {
        let sample = track.sample(index);
        let (rx, rz) = sample.right();
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), Mat3Fx12::IDENTITY);
        let half = 1.1;
        let (dx, dz) = (units(rx * half) as i16, units(rz * half) as i16);
        let top = -units(2.2) as i16;
        let (u0, u1) = if mirror {
            (image.u + 31, image.u)
        } else {
            (image.u, image.u + 31)
        };
        let points = [
            Point::new(Vec3i16::new(-dx, top, -dz), color, (u0, image.v)),
            Point::new(Vec3i16::new(dx, top, dz), color, (u1, image.v)),
            Point::new(Vec3i16::new(-dx, 0, -dz), color, (u0, image.v + 31)),
            Point::new(Vec3i16::new(dx, 0, dz), color, (u1, image.v + 31)),
        ];
        renderer.polygon(&points, Surface::textured(image.texture).tinted(tint), 0, 1);
    }

    #[allow(clippy::too_many_arguments)]
    fn sign(
        &self,
        renderer: &mut Renderer,
        image: &Image,
        sample: &crate::track::Sample,
        mirror: bool,
        base: [f32; 3],
        camera_right: (f32, f32),
        color: Rgb,
        post_color: Rgb,
    ) {
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), Mat3Fx12::IDENTITY);
        renderer.force_otz = Some(renderer.depth_of(Vec3i16::default()) as u32);
        let (rx, rz) = sample.right();
        let width = SIGN_WIDTH * image.width as f32 / SIGN_TEXELS;
        let height = width * image.height as f32 / image.width as f32;
        let (dx, dz) = (
            units(rx * width * 0.5) as i16,
            units(rz * width * 0.5) as i16,
        );
        let (bottom, top) = (
            -units(SIGN_MOUNT) as i16,
            -units(SIGN_MOUNT + height) as i16,
        );
        let (u_last, v_last) = (image.u + image.width - 1, image.v + image.height - 1);
        let (u0, u1) = if mirror {
            (u_last, image.u)
        } else {
            (image.u, u_last)
        };
        let points = [
            Point::new(Vec3i16::new(-dx, top, -dz), color, (u0, image.v)),
            Point::new(Vec3i16::new(dx, top, dz), color, (u1, image.v)),
            Point::new(Vec3i16::new(-dx, bottom, -dz), color, (u0, v_last)),
            Point::new(Vec3i16::new(dx, bottom, dz), color, (u1, v_last)),
        ];
        renderer.polygon(
            &points,
            Surface::textured(image.texture).tinted(color),
            0,
            0,
        );
        let post = units(SIGN_POST * 0.5);
        let (px, pz) = (
            (camera_right.0 * post as f32) as i16,
            (camera_right.1 * post as f32) as i16,
        );
        let post_top = -units(SIGN_MOUNT + height * 0.5) as i16;
        let grey = scale_rgb(post_color, 0.55);
        let points = [
            Point::new(Vec3i16::new(-px, post_top, -pz), grey, (0, 0)),
            Point::new(Vec3i16::new(px, post_top, pz), grey, (0, 0)),
            Point::new(Vec3i16::new(-px, 0, -pz), grey, (0, 0)),
            Point::new(Vec3i16::new(px, 0, pz), grey, (0, 0)),
        ];
        renderer.polygon(&points, Surface::flat(), 1, 0);
        renderer.force_otz = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn gate(
        &self,
        renderer: &mut Renderer,
        banner: &Image,
        track: &Track,
        index: usize,
        color: Rgb,
        band: u8,
    ) {
        let sample = track.sample(index);
        let origin = world_to_psx(sample.x, sample.y, sample.z);
        renderer.set_object(origin, Mat3Fx12::IDENTITY);
        let (rx, rz) = sample.right();
        let span = ROAD_HALF + 1.5;
        let at = |lateral: f32, height: f32| {
            Vec3i16::new(
                units(rx * lateral) as i16,
                -units(height) as i16,
                units(rz * lateral) as i16,
            )
        };
        let banner = banner.in_fog_band(band);
        let tint = color;
        let points = [
            Point::new(at(-span, 6.4), color, (banner.u, banner.v)),
            Point::new(at(span, 6.4), color, (banner.u + 127, banner.v)),
            Point::new(at(-span, 4.8), color, (banner.u, banner.v + 15)),
            Point::new(at(span, 4.8), color, (banner.u + 127, banner.v + 15)),
        ];
        renderer.polygon(
            &points,
            Surface::textured(banner.texture).tinted(tint),
            -40,
            2,
        );
        for side in [-1.0f32, 1.0] {
            let lateral = side * span;
            let (fx, fz) = sample.forward();
            let post = |dl: f32, df: f32, height: f32| {
                Vec3i16::new(
                    units(rx * (lateral + dl) + fx * df) as i16,
                    -units(height) as i16,
                    units(rz * (lateral + dl) + fz * df) as i16,
                )
            };
            let dark = [60, 60, 70];
            for (a, b) in [
                ((-0.2, -0.2), (0.2, -0.2)),
                ((0.2, -0.2), (0.2, 0.2)),
                ((0.2, 0.2), (-0.2, 0.2)),
                ((-0.2, 0.2), (-0.2, -0.2)),
            ] {
                let points = [
                    Point::new(post(a.0, a.1, 6.5), dark, (0, 0)),
                    Point::new(post(b.0, b.1, 6.5), dark, (0, 0)),
                    Point::new(post(a.0, a.1, 0.0), color, (0, 0)),
                    Point::new(post(b.0, b.1, 0.0), color, (0, 0)),
                ];
                if !renderer.backface(&points) {
                    renderer.polygon(&points, Surface::gouraud(), -20, 1);
                }
            }
        }
    }

    pub fn sprint_fences(
        &self,
        track: &Track,
        position: (f32, f32),
        index: usize,
        reach: f32,
    ) -> Vec<(f32, f32, f32)> {
        let Some((start, finish)) = self.sprint else {
            return Vec::new();
        };
        let mut solids = Vec::new();
        for gate in [start + GATE_AHEAD, finish] {
            if gate.abs_diff(index) > ENCLOSURE + FENCE_REACH {
                continue;
            }
            for sample_index in gate.saturating_sub(ENCLOSURE)..=gate + ENCLOSURE {
                let (here, next) = (track.sample(sample_index), track.sample(sample_index + 1));
                for side in [-1.0f32, 1.0] {
                    let (x0, z0) =
                        here.offset(side * (track.shoulder(sample_index) + FENCE_SETBACK));
                    let (x1, z1) =
                        next.offset(side * (track.shoulder(sample_index + 1) + FENCE_SETBACK));
                    for step in 0..FENCE_POSTS {
                        let t = step as f32 / FENCE_POSTS as f32;
                        let (x, z) = (x0 + (x1 - x0) * t, z0 + (z1 - z0) * t);
                        if (x - position.0).hypot(z - position.1) < reach {
                            solids.push((x, z, FENCE_RADIUS));
                        }
                    }
                }
            }
        }
        solids
    }

    fn a_frame(
        &self,
        renderer: &mut Renderer,
        image: &Image,
        sample: &crate::track::Sample,
        base: [f32; 3],
        color: Rgb,
    ) {
        renderer.set_object(world_to_psx(base[0], base[1], base[2]), Mat3Fx12::IDENTITY);
        renderer.force_otz = Some(renderer.depth_of(Vec3i16::default()) as u32);
        let (rx, rz) = sample.right();
        let (fx, fz) = sample.forward();
        let point = |across: f32, ahead: f32, up: f32| {
            Vec3i16::new(
                units(rx * across + fx * ahead) as i16,
                -units(up) as i16,
                units(rz * across + fz * ahead) as i16,
            )
        };
        let half = A_FRAME_WIDTH * 0.5;
        let (u0, u1) = (image.u, image.u + image.width - 1);
        let (v0, v1) = (image.v, image.v + image.height - 1);
        let front = [
            Point::new(point(-half, 0.0, A_FRAME_HEIGHT), color, (u0, v0)),
            Point::new(point(half, 0.0, A_FRAME_HEIGHT), color, (u1, v0)),
            Point::new(point(-half, -A_FRAME_SPLAY, 0.0), color, (u0, v1)),
            Point::new(point(half, -A_FRAME_SPLAY, 0.0), color, (u1, v1)),
        ];
        renderer.polygon(&front, Surface::textured(image.texture).tinted(color), 0, 1);
        let back = scale_rgb(color, A_FRAME_BACK);
        let rear = [
            Point::new(point(-half, 0.0, A_FRAME_HEIGHT), back, (0, 0)),
            Point::new(point(half, 0.0, A_FRAME_HEIGHT), back, (0, 0)),
            Point::new(point(-half, A_FRAME_SPLAY, 0.0), back, (0, 0)),
            Point::new(point(half, A_FRAME_SPLAY, 0.0), back, (0, 0)),
        ];
        renderer.polygon(&rear, Surface::flat(), 2, 1);
        renderer.force_otz = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn enclosure(
        &self,
        renderer: &mut Renderer,
        atlas: &Atlas,
        art: &Art,
        track: &Track,
        index: usize,
        right: (f32, f32),
        lit: Rgb,
        band_at: &dyn Fn(f32, f32) -> u8,
    ) {
        let sample = track.sample(index);
        let next = track.sample(index + 1);
        for side in [-1.0f32, 1.0] {
            let setback = track.shoulder(index) + FENCE_SETBACK;
            let lateral = side * setback;
            let (x0, z0) = sample.offset(lateral);
            let (x1, z1) = next.offset(side * (track.shoulder(index + 1) + FENCE_SETBACK));
            let y0 = self.landscape.height_at(track, x0, z0);
            let y1 = self.landscape.height_at(track, x1, z1);
            renderer.set_object(world_to_psx(x0, y0, z0), Mat3Fx12::IDENTITY);
            let point = |x: f32, y: f32, z: f32| {
                Vec3i16::new(
                    units(x - x0) as i16,
                    -units(y - y0) as i16,
                    units(z - z0) as i16,
                )
            };
            let tape = if index.is_multiple_of(2) {
                FENCE_RED
            } else {
                FENCE_WHITE
            };
            let tape = scale_rgb(tape, lit[0] as f32 / 128.0);
            let points = [
                Point::new(point(x0, y0 + FENCE_TOP, z0), tape, (0, 0)),
                Point::new(point(x1, y1 + FENCE_TOP, z1), tape, (0, 0)),
                Point::new(point(x0, y0 + FENCE_BOTTOM, z0), tape, (0, 0)),
                Point::new(point(x1, y1 + FENCE_BOTTOM, z1), tape, (0, 0)),
            ];
            renderer.force_otz = Some(renderer.depth_of(Vec3i16::default()) as u32);
            renderer.polygon(&points, Surface::flat(), 0, 1);
            let post = scale_rgb(FENCE_POST, lit[0] as f32 / 128.0);
            let (rx, rz) = sample.right();
            let width = FENCE_POST_WIDTH * 0.5;
            let points = [
                Point::new(
                    point(x0 - rx * width, y0 + FENCE_TOP + 0.1, z0 - rz * width),
                    post,
                    (0, 0),
                ),
                Point::new(
                    point(x0 + rx * width, y0 + FENCE_TOP + 0.1, z0 + rz * width),
                    post,
                    (0, 0),
                ),
                Point::new(point(x0 - rx * width, y0, z0 - rz * width), post, (0, 0)),
                Point::new(point(x0 + rx * width, y0, z0 + rz * width), post, (0, 0)),
            ];
            renderer.polygon(&points, Surface::flat(), -4, 1);
            for slot in 0..CROWD_ROWS {
                let key = hash(
                    track.seed ^ CROWD_SALT,
                    index as u64,
                    (side as i64 + 2) as u64 * 16 + slot as u64,
                );
                let lateral = side
                    * (setback
                        + CROWD_GAP
                        + slot as f32 * CROWD_SPACING
                        + hash_float(key, 1, 0) * CROWD_JITTER);
                let along = (hash_float(key, 2, 0) - 0.5) * SAMPLE;
                let (fx, fz) = sample.forward();
                let (x, z) = sample.offset(lateral);
                let (x, z) = (x + fx * along, z + fz * along);
                let y = self.landscape.height_at(track, x, z);
                let (image, width, height, _) = self.prop_image(atlas, art, Prop::Spectator, key);
                let image = image.in_fog_band(band_at(x, z));
                let scale = SPECTATOR_SCALE.0
                    + hash_float(key, 3, 0) * (SPECTATOR_SCALE.1 - SPECTATOR_SCALE.0);
                renderer.set_object(world_to_psx(x, y, z), Mat3Fx12::IDENTITY);
                renderer.force_otz = Some(renderer.depth_of(Vec3i16::default()) as u32);
                self.billboard(
                    renderer,
                    &image,
                    [x, y, z],
                    width * scale,
                    height * scale,
                    right,
                    lit,
                    lit,
                );
            }
        }
        renderer.force_otz = None;
    }

    fn draw_particles(
        &self,
        renderer: &mut Renderer,
        atlas: &Atlas,
        camera: &Camera,
        lighting: Lighting,
    ) {
        let right = (camera.yaw.cos(), -camera.yaw.sin());
        for clod in &self.clods {
            let color = lighting.lit_by_beam(
                scale_rgb(clod.color, lighting.shade()),
                clod.position[0],
                clod.position[2],
            );
            renderer.set_object(
                world_to_psx(clod.position[0], clod.position[1], clod.position[2]),
                Mat3Fx12::IDENTITY,
            );
            let half = clod.size * 0.5;
            let (dx, dz) = (units(right.0 * half) as i16, units(right.1 * half) as i16);
            let h = units(half) as i16;
            let points = [
                Point::new(Vec3i16::new(-dx, -h, -dz), color, (0, 0)),
                Point::new(Vec3i16::new(dx, -h, dz), color, (0, 0)),
                Point::new(Vec3i16::new(-dx, h, -dz), color, (0, 0)),
                Point::new(Vec3i16::new(dx, h, dz), color, (0, 0)),
            ];
            renderer.polygon(&points, Surface::flat(), -380, 0);
        }
        let puffs = self.particles.iter().map(|particle| (particle, false));
        let gusts = self.gusts.iter().map(|particle| (particle, true));
        for (particle, gust) in puffs.chain(gusts) {
            let color = if gust {
                scale_rgb(
                    lerp_rgb(particle.color, lighting.fog, 0.3),
                    GUST_GLOW * lighting.shade() * particle.life.min(1.0),
                )
            } else {
                scale_rgb(
                    lerp_rgb(particle.color, lighting.fog, 0.2),
                    0.55 * lighting.shade(),
                )
            };
            let color = lighting.lit_by_beam(color, particle.position[0], particle.position[2]);
            let image = atlas.puff;
            renderer.set_object(
                world_to_psx(
                    particle.position[0],
                    particle.position[1],
                    particle.position[2],
                ),
                Mat3Fx12::IDENTITY,
            );
            let half = particle.size * 0.5;
            let (dx, dz) = (units(right.0 * half) as i16, units(right.1 * half) as i16);
            let (top, bottom) = (-units(half) as i16, units(half) as i16);
            let points = [
                Point::new(Vec3i16::new(-dx, top, -dz), color, (image.u, image.v)),
                Point::new(Vec3i16::new(dx, top, dz), color, (image.u + 15, image.v)),
                Point::new(
                    Vec3i16::new(-dx, bottom, -dz),
                    color,
                    (image.u, image.v + 15),
                ),
                Point::new(
                    Vec3i16::new(dx, bottom, dz),
                    color,
                    (image.u + 15, image.v + 15),
                ),
            ];
            let fog_enabled = renderer.fog_enabled;
            renderer.fog_enabled = false;
            let blend = if gust {
                BlendMode::AddQuarter
            } else {
                BlendMode::Half
            };
            renderer.polygon(
                &points,
                Surface::textured(image.texture).blended(blend),
                -380,
                0,
            );
            renderer.fog_enabled = fog_enabled;
        }
    }

    pub fn update_precipitation(
        &mut self,
        dt: f32,
        weather: Weather,
        intensity: f32,
        storm: f32,
        camera: &Camera,
        dust: Rgb,
    ) {
        self.update_gusts(dt, weather, intensity, storm, camera, dust);
        let heavy = PRECIPITATION_DROPS as f32 * (intensity + STORM_DROPS * storm);
        let (target, fall) = match weather {
            Weather::Rain => (heavy as usize, RAIN_FALL + STORM_FALL * storm),
            Weather::Snow => ((heavy * 0.8) as usize, 1.3 + storm * 1.5),
            _ => (0, 0.0),
        };
        self.storm = storm;
        let forward = (camera.yaw.sin(), camera.yaw.cos());
        let center = (camera.x + forward.0 * 12.0, camera.z + forward.1 * 12.0);
        let rng = &mut self.rng;
        let spawn = |rng: &mut Rng, top: bool| {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let radius = PRECIPITATION_RADIUS * rng.float().sqrt();
            let height = if top {
                rng.range(6.0, 12.0)
            } else {
                rng.range(-3.0, 12.0)
            };
            [
                center.0 + angle.sin() * radius,
                camera.y + height,
                center.1 + angle.cos() * radius,
                rng.range(0.0, std::f32::consts::TAU),
            ]
        };
        self.drops.truncate(target);
        while self.drops.len() < target {
            let drop = spawn(rng, false);
            self.drops.push(drop);
        }
        for drop in &mut self.drops {
            drop[1] -= fall * dt;
            if weather == Weather::Snow {
                drop[3] += dt * 1.7;
                drop[0] += drop[3].sin() * 0.6 * dt;
                drop[2] += drop[3].cos() * 0.6 * dt;
            }
            let (dx, dz) = (drop[0] - center.0, drop[2] - center.1);
            let outside = dx * dx + dz * dz > PRECIPITATION_RADIUS * PRECIPITATION_RADIUS;
            if drop[1] < camera.y - 4.0 || outside {
                *drop = spawn(rng, !outside);
            }
        }
    }

    fn update_gusts(
        &mut self,
        dt: f32,
        weather: Weather,
        intensity: f32,
        storm: f32,
        camera: &Camera,
        dust: Rgb,
    ) {
        let strength = GUST_BASE + GUST_STORM * storm;
        let wind = (GUST_WIND.0 * strength, GUST_WIND.1 * strength);
        for gust in &mut self.gusts {
            for axis in 0..3 {
                gust.position[axis] += gust.velocity[axis] * dt;
            }
            gust.size += dt * GUST_GROWTH;
            gust.life -= dt;
        }
        self.gusts.retain(|gust| gust.life > 0.0);
        if weather != Weather::Dust {
            return;
        }
        let target = (GUST_COUNT as f32 * intensity * (0.2 + storm)) as usize;
        let forward = (camera.yaw.sin(), camera.yaw.cos());
        let upwind = (-wind.0, -wind.1);
        let length = upwind.0.hypot(upwind.1).max(1e-3);
        while self.gusts.len() < target {
            let rng = &mut self.rng;
            let ahead = rng.range(4.0, GUST_RADIUS);
            let across = rng.range(-GUST_RADIUS, GUST_RADIUS) * 0.7;
            let (rx, rz) = (forward.1, -forward.0);
            let back = rng.range(0.0, GUST_RADIUS * 0.5);
            self.gusts.push(Particle {
                position: [
                    camera.x + forward.0 * ahead + rx * across + upwind.0 / length * back,
                    camera.y + rng.range(-2.5, 2.0),
                    camera.z + forward.1 * ahead + rz * across + upwind.1 / length * back,
                ],
                velocity: [
                    wind.0 * rng.range(0.7, 1.2),
                    rng.range(-0.3, 0.4),
                    wind.1 * rng.range(0.7, 1.2),
                ],
                life: rng.range(1.5, 3.0),
                size: rng.range(2.5, 5.0),
                color: dust,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_precipitation(
        &self,
        renderer: &mut Renderer,
        weather: Weather,
        velocity: (f32, f32),
        fog: Rgb,
    ) {
        let storm = self.storm;
        let fall = if weather == Weather::Snow {
            1.3
        } else {
            RAIN_FALL + STORM_FALL * storm
        };
        let streak = 0.018 + 0.012 * storm;
        let longest = 14.0 + 12.0 * storm;
        let tail = Vec3i16::new(
            units(-velocity.0 * streak) as i16,
            units(fall * streak) as i16,
            units(-velocity.1 * streak) as i16,
        );
        for drop in &self.drops {
            renderer.set_object(world_to_psx(drop[0], drop[1], drop[2]), Mat3Fx12::IDENTITY);
            let head = renderer.gte.rtps(Vec3i16::default());
            if head.sz < crate::render::NEAR_Z
                || head.sx < -8
                || head.sx > SCREEN_WIDTH as i16 + 8
                || head.sy < -16
                || head.sy > SCREEN_HEIGHT as i16 + 8
            {
                continue;
            }
            let distance = head.sz as f32 / UNITS_PER_METER;
            let haze = fog_amount(distance);
            match weather {
                Weather::Snow => {
                    let size =
                        ((PROJECTION_H as f32 * 4.0) / head.sz as f32).clamp(1.0, 6.0) as u16;
                    let color = lerp_rgb([245, 245, 250], fog, haze);
                    renderer.ot.add(
                        (head.sz as u32).saturating_sub(350),
                        Primitive::Sprite {
                            x: head.sx - size as i16 / 2,
                            y: head.sy - size as i16 / 2,
                            width: size,
                            height: size,
                            u: 0,
                            v: 0,
                            color,
                            texture: None,
                            blend: None,
                        },
                    );
                }
                _ => {
                    let mut end = renderer.gte.rtps(tail);
                    let (dx, dy) = (
                        end.sx as i32 - head.sx as i32,
                        end.sy as i32 - head.sy as i32,
                    );
                    let length = ((dx * dx + dy * dy) as f32).sqrt();
                    if length > longest {
                        let scale = longest / length;
                        end.sx = head.sx + (dx as f32 * scale) as i16;
                        end.sy = head.sy + (dy as f32 * scale) as i16;
                    }
                    let brightness = (1.0 - haze * 0.85) * (1.0 + storm * 0.4);
                    let bright = scale_rgb([120, 130, 150], brightness);
                    let dim = scale_rgb([40, 45, 55], brightness);
                    let mut push = |offset: i16| {
                        renderer.ot.add(
                            (head.sz as u32).saturating_sub(350),
                            Primitive::Line {
                                vertices: [
                                    Vertex::new(head.sx + offset, head.sy).with_color(dim),
                                    Vertex::new(end.sx + offset, end.sy).with_color(bright),
                                ],
                                gouraud: true,
                                blend: Some(BlendMode::Add),
                            },
                        );
                    };
                    push(0);
                    if distance < 5.0 + storm * 7.0 {
                        push(1);
                    }
                }
            }
        }
    }

    pub fn draw_weather(&self, overlay: &mut Vec<Primitive>, weather: Weather, intensity: f32) {
        if intensity <= 0.05 {
            return;
        }
        if weather == Weather::Dust {
            let haze = (intensity * 40.0 + self.storm * DUST_STORM_HAZE) as u8;
            overlay.insert(
                0,
                screen_quad(
                    0,
                    0,
                    SCREEN_WIDTH as i16,
                    SCREEN_HEIGHT as i16,
                    [[haze, (haze as f32 * 0.75) as u8, (haze as f32 * 0.45) as u8]; 4],
                    Some(BlendMode::AddQuarter),
                ),
            );
        }
    }
}

fn shaft_cluster(seed: u64, index: usize) -> f32 {
    let patch = value_noise(seed ^ 0x5af7, index as f32 / SHAFT_PATCH);
    ((patch - SHAFT_PATCH_EDGE) / (1.0 - SHAFT_PATCH_EDGE)).clamp(0.0, 1.0) * 2.0
}

fn tunnel_knots(style: TunnelStyle, key: u64) -> Vec<Knot> {
    let kerb = STRUCTURE_KERB;
    let arch = |spring: f32, crown: f32, jitter: f32| {
        let mut knots = vec![
            Knot::road(-1.0, -kerb, 0.0),
            Knot::road(-1.0, -kerb, spring),
        ];
        for step in 1..ARCH_SEGMENTS {
            let angle = std::f32::consts::PI * (1.0 - step as f32 / ARCH_SEGMENTS as f32);
            let rough = |salt: u64| (hash_float(key, step as u64, salt) - 0.5) * jitter;
            knots.push(Knot::road(
                angle.cos(),
                angle.cos() * kerb + rough(0),
                spring + (crown - spring) * angle.sin() + rough(1),
            ));
        }
        knots.extend([Knot::road(1.0, kerb, spring), Knot::road(1.0, kerb, 0.0)]);
        knots
    };
    match style {
        TunnelStyle::Square => vec![
            Knot::road(-1.0, -kerb, 0.0),
            Knot::road(-1.0, -kerb, TUNNEL_HEIGHT),
            Knot::road(1.0, kerb, TUNNEL_HEIGHT),
            Knot::road(1.0, kerb, 0.0),
        ],
        TunnelStyle::Arched => arch(ARCH_SPRING, ARCH_CROWN, 0.0),
        TunnelStyle::Hewn => arch(HEWN_SPRING, HEWN_CROWN, HEWN_JITTER),
        TunnelStyle::Gallery(open) => vec![
            Knot::road(-open, -open * kerb, 0.0),
            Knot::road(-open, -open * kerb, TUNNEL_HEIGHT),
            Knot::road(open, open * kerb, TUNNEL_HEIGHT),
        ],
    }
}

fn house_door(piece: &Piece) -> f32 {
    (hash_float(piece.key, 4, 0) - 0.5) * (piece.width - 2.0)
}

fn facade_knots(inner: &[Knot], width: f32) -> Vec<Knot> {
    inner
        .iter()
        .map(|knot| {
            let side = if knot.edge < 0.0 { -1.0 } else { 1.0 };
            if knot.up <= 0.01 {
                Knot::road(0.0, side * width, -1.0)
            } else {
                Knot::ground(0.0, side * width * knot.edge.abs().powf(0.5), 0.0)
            }
        })
        .collect()
}

fn hewn_lip_knots(inner: &[Knot]) -> Vec<Knot> {
    inner
        .iter()
        .map(|knot| {
            let side = if knot.edge < 0.0 { -1.0 } else { 1.0 };
            let lift = if knot.up > 0.01 { HEWN_LIP_WIDTH } else { -1.0 };
            Knot {
                offset: knot.offset + side * HEWN_LIP_WIDTH * knot.edge.abs().max(0.3),
                up: knot.up + lift,
                ..*knot
            }
        })
        .collect()
}

pub fn fog_tint_from(average: Rgb, fog: Rgb) -> Rgb {
    [0, 1, 2].map(|c| ((fog[c] as u32 * 128) / (average[c] as u32).max(16)).min(255) as u8)
}

type RoadAt = (usize, f32);

fn gallery_pillars(
    track: &Track,
    tunnel: (usize, usize),
    window: (usize, usize),
) -> Vec<(RoadAt, RoadAt)> {
    let (first, last) = window;
    let length = (tunnel.1 - tunnel.0) as f32 * SAMPLE;
    let pillars = (length / GALLERY_PILLAR_SPACING).round().max(1.0) as usize;
    let clear = |metres: f32| {
        let at = along(track, tunnel.0, metres.clamp(0.0, length));
        if at.0 < first {
            (first, 0.0)
        } else if at.0 >= last {
            (last, 0.0)
        } else {
            at
        }
    };
    (0..=pillars)
        .map(|pillar| {
            let centre = length * pillar as f32 / pillars as f32;
            (
                clear(centre - GALLERY_PILLAR * 0.5),
                clear(centre + GALLERY_PILLAR * 0.5),
            )
        })
        .filter(|span| span.0 < span.1)
        .collect()
}

fn view_window(track: &Track, camera: &Camera, from_index: usize) -> (usize, usize) {
    let forward = (camera.yaw.sin(), camera.yaw.cos());
    let visible = |index: usize| {
        let sample = track.sample(index);
        let (dx, dz) = (sample.x - camera.x, sample.z - camera.z);
        let ahead = dx * forward.0 + dz * forward.1;
        let side = dx * forward.1 - dz * forward.0;
        ahead > -VIEW_MARGIN && side.abs() < ahead.max(0.0) * 1.15 + VIEW_MARGIN * 1.5
    };
    let last = track.samples.len() - 2;
    let near_start = from_index.saturating_sub(BEHIND_SAMPLES);
    let near_end = (from_index + BEHIND_SAMPLES).min(last);
    let start = (from_index.saturating_sub(VIEW_SAMPLES)..near_start)
        .find(|&index| visible(index))
        .unwrap_or(near_start);
    let end = (near_end + 1..=(from_index + VIEW_SAMPLES).min(last))
        .rev()
        .find(|&index| visible(index))
        .unwrap_or(near_end);
    (start, end)
}

fn backdrop_band() -> u8 {
    (BACKDROP_BAND + (1.0 - crate::render::fog_scale()) * BACKDROP_STORM_BANDS)
        .round()
        .min(4.0) as u8
}

fn draw_backdrop(renderer: &mut Renderer, image: &Image, tint: Rgb, band: u8) {
    const COPIES: usize = 8;
    const PANELS: usize = 8;
    const RADIUS: f32 = 28000.0;
    let ground_level = 1400i16;
    let top = ground_level
        - (RADIUS * std::f32::consts::TAU / COPIES as f32 * image.height as f32 / 256.0) as i16;
    let texture = band_image(image, band).texture;
    renderer.set_sky_object(Mat3Fx12::IDENTITY);
    renderer.force_bucket = Some(OT_SIZE - 2);
    let fog_enabled = renderer.fog_enabled;
    renderer.fog_enabled = false;
    let segments = COPIES * PANELS;
    let step = (256 / PANELS) as u8;
    for segment in 0..segments {
        let at = |index: usize| {
            let theta = index as f32 / segments as f32 * std::f32::consts::TAU;
            ((theta.sin() * RADIUS) as i16, (theta.cos() * RADIUS) as i16)
        };
        let ((ax, az), (bx, bz)) = (at(segment), at(segment + 1));
        let panel = (segment % PANELS) as u8;
        let mirrored = (segment / PANELS) % 2 == 1;
        let start = panel as u16 * step as u16;
        let end = (start + step as u16 - 1) as u8;
        let start = start as u8;
        let (ua, ub) = if mirrored {
            (255 - start, 255 - end)
        } else {
            (start, end)
        };
        let (v0, v1) = (image.v, image.v + image.height - 1);
        let color = tint;
        let points = [
            Point::new(Vec3i16::new(bx, top, bz), color, (ub, v0)),
            Point::new(Vec3i16::new(ax, top, az), color, (ua, v0)),
            Point::new(Vec3i16::new(bx, ground_level, bz), color, (ub, v1)),
            Point::new(Vec3i16::new(ax, ground_level, az), color, (ua, v1)),
        ];
        renderer.polygon(&points, Surface::textured(texture), 0, 0);
    }
    renderer.fog_enabled = fog_enabled;
    renderer.force_bucket = None;
}

fn draw_stars(renderer: &mut Renderer, seed: u64, camera: &Camera, horizon: i16, amount: f32) {
    let field = std::f32::consts::TAU;
    let pixels_per_radian = PROJECTION_H as f32;
    for star in 0..120u64 {
        let azimuth = hash_float(seed ^ 0x57a5, star, 0) * field;
        let altitude = 0.05 + hash_float(seed ^ 0x57a5, star, 1).powi(2) * 0.9;
        let mut relative = azimuth - camera.yaw;
        while relative > std::f32::consts::PI {
            relative -= field;
        }
        while relative < -std::f32::consts::PI {
            relative += field;
        }
        if relative.abs() > 0.8 {
            continue;
        }
        let x = SCREEN_WIDTH as f32 / 2.0 + relative.tan() * pixels_per_radian;
        let y = horizon as f32 - altitude.tan() * pixels_per_radian;
        if y < 0.0 || y >= horizon as f32 {
            continue;
        }
        let brightness = (hash_float(seed ^ 0x57a5, star, 2) * 0.7 + 0.3) * amount;
        let value = (brightness * 230.0) as u8;
        renderer.ot.add_at(
            OT_SIZE - 1,
            Primitive::Sprite {
                x: x as i16,
                y: y as i16,
                width: 1,
                height: 1,
                u: 0,
                v: 0,
                color: [value, value, value.saturating_add(20)],
                texture: None,
                blend: Some(BlendMode::Add),
            },
        );
    }
}

type RibbonVertex = (Vec3i16, f32, f32, f32, f32);

type BoulderFace = (Vec<Vec3i16>, Vec<(u8, u8)>);

pub fn sun_direction_at(heading_offset: f32, elevation: f32) -> [f32; 3] {
    [
        heading_offset.sin() * elevation.cos(),
        elevation.sin(),
        heading_offset.cos() * elevation.cos(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_pillars_stay_put_as_the_view_moves() {
        let mut checked = 0;
        for seed in 0..8u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for tunnel in track.tunnels.clone() {
                if !matches!(tunnel.style, TunnelStyle::Gallery(_)) {
                    continue;
                }
                let whole = (tunnel.start, tunnel.end - 1);
                let full = gallery_pillars(&track, whole, whole);
                for first in whole.0..whole.1 - 1 {
                    for last in first + 1..=whole.1 {
                        let inside =
                            |span: &(RoadAt, RoadAt)| span.0 .0 > first && span.1 .0 < last;
                        let clipped = gallery_pillars(&track, whole, (first, last));
                        let expected: Vec<_> = full.iter().filter(|span| inside(span)).collect();
                        let found: Vec<_> = clipped.iter().filter(|span| inside(span)).collect();
                        assert_eq!(expected, found, "seed {seed} window {first}..{last}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 100, "{checked}");
    }

    #[test]
    fn cutting_a_hairpin_keeps_the_exit_in_view() {
        for seed in 1..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            let hairpins: Vec<_> = track
                .notes
                .iter()
                .filter(|note| {
                    matches!(note.kind, NoteKind::Turn { severity: 0, .. }) && note.start > 20
                })
                .copied()
                .collect();
            assert!(!hairpins.is_empty(), "seed {seed}");
            for note in hairpins {
                let (entry, exit) = (track.sample(note.start), track.sample(note.end));
                let (x, z) = (
                    entry.x + (exit.x - entry.x) * 0.3,
                    entry.z + (exit.z - entry.z) * 0.3,
                );
                let aim = track.sample(note.end + 6);
                let camera = Camera {
                    x,
                    y: entry.y + 2.0,
                    z,
                    yaw: (aim.x - x).atan2(aim.z - z),
                    pitch: 0.0,
                    roll: 0.0,
                };
                let from_index = track.locate(x, z, note.start.saturating_sub(3)).0;
                let (start, end) = view_window(&track, &camera, from_index);
                assert!(
                    start <= note.end && end >= note.end + 20,
                    "seed {seed} hairpin {}..{} from {from_index}: window {start}..{end}",
                    note.start,
                    note.end
                );
            }
        }
    }
}
