use psxel_math::{Mat3Fx12, Vec3i16};
use psxel_prim::BlendMode;

use crate::art::{tiled, Art};
use crate::biome::{lerp_rgb, scale_rgb, Rgb};
use crate::render::{fog_amount, units, world_to_psx, Point, Renderer, Surface, OT_SHIFT};
use crate::rng::value_noise_2d;
use crate::sprites::band_image;
use crate::textures::{fog_band, Image};
use crate::track::{Fall, WaterPoint};
use crate::world::{fog_tint_from, Lighting};

pub const WATER_LIFT: i32 = -(1 << OT_SHIFT);
const STREAM_TEXELS: f32 = 6.0;
const STREAM_FLOW: f32 = 1.1;
const LAKE_TEXELS: f32 = 3.0;
const ICE_TEXELS: f32 = 12.0;
const TILE: f32 = 64.0;
const DEEP: f32 = 1.8;
const WATER_SHADE: f32 = 0.65;
const SHALLOW_WATER: Rgb = [70, 110, 105];
const MUDDY_WATER: Rgb = [92, 80, 62];
const MUDDY_SHINE: f32 = 0.45;
const DEEP_WATER: Rgb = [16, 44, 66];
const FOAM: Rgb = [250, 252, 250];
const FOAM_GLOW: f32 = 1.5;
const SKY_SHINE: f32 = 0.3;
const SHIMMER: f32 = 0.5;
const SHIMMER_SCALE: f32 = 14.0;
const ICE_SHADE: [f32; 3] = [0.62, 0.78, 1.0];
const BED_TINT: [f32; 3] = [0.3, 0.42, 0.55];
const BED_SHADE_DEPTH: f32 = 1.5;
const FALL_COLUMNS: usize = 4;
const FALL_FLOW: f32 = 3.5;
const FALL_BULGE: f32 = 0.35;
const FALL_RANGE: f32 = 140.0;

#[derive(Clone, Copy)]
pub struct Corner {
    pub x: f32,
    pub z: f32,
    pub ground: f32,
    pub water: Option<WaterPoint>,
}

impl Corner {
    pub fn depth(&self) -> f32 {
        self.water.map_or(-1.0, |water| water.level - self.ground)
    }

    pub fn shade_bed(&self, color: Rgb) -> Rgb {
        let depth = (self.depth() / BED_SHADE_DEPTH).clamp(0.0, 1.0);
        if depth <= 0.0 {
            return color;
        }
        let shaded = [0, 1, 2].map(|c| (color[c] as f32 * BED_TINT[c]) as u8);
        lerp_rgb(color, shaded, depth)
    }
}

pub struct Waters {
    water: Image,
    ice: Image,
    water_tint: Rgb,
    ice_tint: Rgb,
    water_average: Rgb,
    shallow: Rgb,
    muddy: Rgb,
    deep: Rgb,
    foam: Rgb,
    ice_color: Rgb,
    flow: f32,
    drift: (f32, f32),
    camera: (f32, f32),
    lighting: Lighting,
}

impl Waters {
    pub fn new(
        art: &Art,
        average: &dyn Fn(&Image) -> Rgb,
        lighting: Lighting,
        time: f32,
        drift: (f32, f32),
        camera: (f32, f32),
    ) -> Self {
        let water = tiled(&art.water);
        let ice = tiled(&art.ice);
        let water_average = average(&water);
        let shine = lerp_rgb(lighting.sky_horizon, lighting.sky_top, 0.3);
        let tone = |color: Rgb| scale_rgb(lerp_rgb(color, shine, SKY_SHINE), WATER_SHADE);
        let ice_color = [0, 1, 2].map(|c| {
            let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32 * 0.9) / 255.0;
            (128.0 * light * ICE_SHADE[c]).clamp(0.0, 255.0) as u8
        });
        let foam = [0, 1, 2].map(|c| {
            let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32) / 255.0;
            (FOAM[c] as f32 * light.min(1.0) * FOAM_GLOW * 0.5).min(255.0) as u8
        });
        Self {
            water_tint: lighting.fog,
            ice_tint: fog_tint_from(average(&ice), lighting.fog),
            water,
            ice,
            water_average,
            shallow: tone(SHALLOW_WATER),
            muddy: scale_rgb(lerp_rgb(MUDDY_WATER, shine, MUDDY_SHINE), WATER_SHADE),
            deep: tone(DEEP_WATER),
            foam,
            ice_color,
            flow: time * STREAM_FLOW,
            drift: (drift.0 * LAKE_TEXELS, drift.1 * LAKE_TEXELS),
            camera,
            lighting,
        }
    }

    pub fn wet(corners: &[Corner]) -> bool {
        corners.iter().any(|corner| corner.depth() > 0.0)
    }

    pub fn triangle(
        &self,
        renderer: &mut Renderer,
        corners: [Corner; 3],
        origin: (f32, f32, f32),
        textured: bool,
        bias: i32,
        subdivide: u8,
    ) {
        let mut wet: Vec<(Corner, f32)> = Vec::with_capacity(4);
        for index in 0..3 {
            let (a, b) = (corners[index], corners[(index + 1) % 3]);
            let (depth_a, depth_b) = (a.depth(), b.depth());
            if depth_a > 0.0 {
                wet.push((a, depth_a));
            }
            if (depth_a > 0.0) != (depth_b > 0.0) {
                let t = depth_a / (depth_a - depth_b);
                let mix = |from: f32, to: f32| from + (to - from) * t;
                let ground = mix(a.ground, b.ground);
                let water = match (a.water, b.water) {
                    (Some(from), Some(to)) => WaterPoint {
                        level: ground,
                        along: mix(from.along, to.along),
                        across: mix(from.across, to.across),
                        rush: mix(from.rush, to.rush),
                        ..from
                    },
                    (Some(only), None) | (None, Some(only)) => WaterPoint {
                        level: ground,
                        ..only
                    },
                    (None, None) => continue,
                };
                let edge = Corner {
                    x: mix(a.x, b.x),
                    z: mix(a.z, b.z),
                    ground,
                    water: Some(water),
                };
                wet.push((edge, 0.0));
            }
        }
        if wet.len() < 3 {
            return;
        }
        let Some(kind) = wet.iter().find_map(|(corner, _)| corner.water) else {
            return;
        };
        let raw: Vec<(f32, f32)> = wet
            .iter()
            .map(|(corner, _)| {
                let water = corner.water.unwrap_or(kind);
                if kind.frozen {
                    (corner.x * ICE_TEXELS, corner.z * ICE_TEXELS)
                } else if kind.still {
                    (
                        corner.x * LAKE_TEXELS + self.drift.0,
                        corner.z * LAKE_TEXELS + self.drift.1,
                    )
                } else {
                    (
                        water.across * STREAM_TEXELS,
                        (water.along - self.flow) * STREAM_TEXELS,
                    )
                }
            })
            .collect();
        let base = |pick: fn(&(f32, f32)) -> f32| {
            (raw.iter().map(pick).fold(f32::MAX, f32::min) / TILE).floor() * TILE
        };
        let (base_u, base_v) = (base(|uv| uv.0), base(|uv| uv.1));
        let points: Vec<Point> = wet
            .iter()
            .zip(&raw)
            .map(|((corner, depth), (u, v))| {
                let water = corner.water.unwrap_or(kind);
                let color = if kind.frozen {
                    self.ice_color
                } else {
                    self.liquid_color(corner, water, *depth)
                };
                let color = self.lighting.lit_by_beam(color, corner.x, corner.z);
                let color = if textured || kind.frozen {
                    color
                } else {
                    [0, 1, 2].map(|c| {
                        ((self.water_average[c] as u32 * color[c] as u32) / 128).min(255) as u8
                    })
                };
                Point::new(
                    Vec3i16::new(
                        units(corner.x - origin.0) as i16,
                        -units(water.level - origin.1) as i16,
                        units(corner.z - origin.2) as i16,
                    ),
                    color,
                    (
                        (u - base_u).clamp(0.0, 255.0) as u8,
                        (v - base_v).clamp(0.0, 255.0) as u8,
                    ),
                )
            })
            .collect();
        let surface = if kind.frozen {
            Surface::textured(self.ice.texture).tinted(self.ice_tint)
        } else if textured {
            let first = &wet[0].0;
            let distance = (first.x - self.camera.0).hypot(first.z - self.camera.1);
            Surface::textured(band_image(&self.water, fog_band(fog_amount(distance))).texture)
                .tinted(self.water_tint)
                .blended(BlendMode::Half)
        } else {
            Surface::gouraud().blended(BlendMode::Half)
        };
        let quad = if points.len() == 4 {
            [points[0], points[1], points[3], points[2]]
        } else {
            [points[0], points[1], points[2], points[2]]
        };
        renderer.polygon(&quad, surface, bias, subdivide);
    }

    pub fn fall(&self, renderer: &mut Renderer, fall: &Fall, frozen: bool, bias: i32) {
        let distance = (fall.x - self.camera.0).hypot(fall.z - self.camera.1);
        if distance > FALL_RANGE {
            return;
        }
        renderer.set_object(world_to_psx(fall.x, fall.top, fall.z), Mat3Fx12::IDENTITY);
        let (fx, fz) = (fall.heading.sin(), fall.heading.cos());
        let (rx, rz) = (fz, -fx);
        let height = fall.top - fall.bottom;
        let scroll = if frozen {
            0.0
        } else {
            self.flow * FALL_FLOW * STREAM_TEXELS
        };
        let rows = [0.0, 0.5, 1.0];
        let grid: Vec<Vec<(Point, (f32, f32))>> = rows
            .iter()
            .map(|&down| {
                (0..=FALL_COLUMNS)
                    .map(|column| {
                        let side = column as f32 / FALL_COLUMNS as f32 * 2.0 - 1.0;
                        let across = side * fall.width;
                        let forward = fall.run * down + FALL_BULGE * down * (1.0 - down) * 4.0;
                        let (x, z) = (rx * across + fx * forward, rz * across + fz * forward);
                        let color = if frozen {
                            self.ice_color
                        } else {
                            lerp_rgb(self.foam, self.shallow, down * 0.4)
                        };
                        let point = Point::new(
                            Vec3i16::new(
                                units(x) as i16,
                                units(down * height) as i16,
                                units(z) as i16,
                            ),
                            self.lighting.lit_by_beam(color, fall.x + x, fall.z + z),
                            (0, 0),
                        );
                        let uv = (
                            (across + fall.width) * STREAM_TEXELS,
                            down * height * STREAM_TEXELS * 2.0 - scroll,
                        );
                        (point, uv)
                    })
                    .collect()
            })
            .collect();
        let surface = if frozen {
            Surface::textured(self.ice.texture).tinted(self.ice_tint)
        } else {
            Surface::textured(band_image(&self.water, fog_band(fog_amount(distance))).texture)
                .tinted(self.water_tint)
                .blended(BlendMode::Half)
        };
        for row in 0..rows.len() - 1 {
            for column in 0..FALL_COLUMNS {
                let mut quad = [
                    grid[row][column],
                    grid[row][column + 1],
                    grid[row + 1][column],
                    grid[row + 1][column + 1],
                ];
                let base = |pick: fn(&(Point, (f32, f32))) -> f32| {
                    (quad.iter().map(pick).fold(f32::MAX, f32::min) / TILE).floor() * TILE
                };
                let (base_u, base_v) = (base(|entry| entry.1 .0), base(|entry| entry.1 .1));
                for entry in &mut quad {
                    entry.0.uv = (
                        (entry.1 .0 - base_u).clamp(0.0, 255.0) as u8,
                        (entry.1 .1 - base_v).clamp(0.0, 255.0) as u8,
                    );
                }
                renderer.polygon(&quad.map(|entry| entry.0), surface, bias, 1);
            }
        }
    }

    fn liquid_color(&self, corner: &Corner, water: WaterPoint, depth: f32) -> Rgb {
        let color = if water.muddy {
            self.muddy
        } else {
            lerp_rgb(self.shallow, self.deep, (depth / DEEP).clamp(0.0, 1.0))
        };
        let color = if water.still {
            let swell = value_noise_2d(
                0x5717,
                corner.x / SHIMMER_SCALE + self.drift.0 / LAKE_TEXELS / SHIMMER_SCALE,
                corner.z / SHIMMER_SCALE + self.drift.1 / LAKE_TEXELS / SHIMMER_SCALE,
            );
            scale_rgb(color, 1.0 + SHIMMER * (swell - 0.5))
        } else {
            color
        };
        lerp_rgb(color, self.foam, water.rush.clamp(0.0, 1.0))
    }
}
