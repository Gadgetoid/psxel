use psxel_math::{Mat3Fx12, Vec3i16, Vec3i32};

use crate::biome::{lerp_rgb, Rgb};
use crate::render::{fog_amount, world_to_psx, Point, Renderer, Surface};
use crate::textures::fog_band;
use crate::track::{Track, SAMPLE};
use crate::world::{Lighting, REFLECT_COLOR};

pub const TILE: f32 = 64.0;
pub const CLIFF_TILE: f32 = TILE;
pub const CLIFF_TEXELS: f32 = 8.0;
const NEAR_SUBDIVIDE: f32 = 24.0;
const CLOSE_SUBDIVIDE: f32 = 8.0;
const SHADE_AMBIENT: f32 = 0.45;
const SHADE_SUN: f32 = 0.75;

pub fn stack_rank(item: usize, count: usize, below_eye: usize) -> usize {
    if item >= below_eye {
        count - 1 - item
    } else {
        count - below_eye + item
    }
}

pub fn rebase(values: &[(f32, f32)]) -> Vec<(u8, u8)> {
    let base = |pick: fn(&(f32, f32)) -> f32| {
        (values.iter().map(pick).fold(f32::MAX, f32::min) / TILE).floor() * TILE
    };
    let (u, v) = (base(|uv| uv.0), base(|uv| uv.1));
    values
        .iter()
        .map(|&(a, b)| {
            (
                (a - u).clamp(0.0, 255.0) as u8,
                (b - v).clamp(0.0, 255.0) as u8,
            )
        })
        .collect()
}

pub fn lit(lighting: &Lighting, shade: f32, tint: Rgb) -> Rgb {
    [0, 1, 2].map(|c| {
        let light = (lighting.ambient[c] as f32 + lighting.sun[c] as f32 * shade) / 255.0;
        (tint[c] as f32 * light).clamp(0.0, 255.0) as u8
    })
}

pub struct Local {
    origin: Vec3i32,
}

impl Local {
    pub fn at(renderer: &mut Renderer, point: [f32; 3]) -> Self {
        let origin = world_to_psx(point[0], point[1], point[2]);
        renderer.set_object(origin, Mat3Fx12::IDENTITY);
        Self { origin }
    }

    pub fn point(&self, point: [f32; 3]) -> Vec3i16 {
        let position = world_to_psx(point[0], point[1], point[2]);
        Vec3i16::new(
            (position.x - self.origin.x) as i16,
            (position.y - self.origin.y) as i16,
            (position.z - self.origin.z) as i16,
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Knot {
    pub edge: f32,
    pub offset: f32,
    pub up: f32,
    pub on_ground: bool,
}

impl Knot {
    pub fn road(edge: f32, offset: f32, up: f32) -> Self {
        Self {
            edge,
            offset,
            up,
            on_ground: false,
        }
    }

    pub fn ground(edge: f32, offset: f32, up: f32) -> Self {
        Self {
            edge,
            offset,
            up,
            on_ground: true,
        }
    }
}

pub enum Shape {
    Strip(Vec<Knot>),
    Loop(Vec<Knot>),
    Shell(Vec<Knot>),
    Ring { inner: Vec<Knot>, outer: Vec<Knot> },
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub right: (f32, f32),
    pub half: f32,
    pub road: Option<(usize, f32)>,
}

#[derive(Clone, Copy)]
pub struct Kit<'a> {
    pub track: &'a Track,
    pub lighting: Lighting,
    pub eye: [f32; 3],
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

pub struct Sweep {
    pub shape: Shape,
    pub texels: f32,
    pub tint: Rgb,
    pub surface: Surface,
    pub bias: i32,
    pub caps: (bool, bool),
    pub outer_faces: bool,
    pub both_sides: bool,
    pub glow: bool,
    pub reflective: bool,
    pub lumps: Option<(u64, f32)>,
    pub fades: Option<u16>,
}

impl Sweep {
    pub fn new(shape: Shape, surface: Surface, texels: f32) -> Self {
        Self {
            shape,
            texels,
            tint: [128, 128, 128],
            surface,
            bias: 0,
            caps: (true, true),
            outer_faces: false,
            both_sides: false,
            glow: false,
            reflective: false,
            lumps: None,
            fades: surface.texture.map(|texture| texture.clut.y),
        }
    }

    pub fn lumpy(mut self, seed: u64, amount: f32) -> Self {
        self.lumps = Some((seed, amount));
        self
    }

    pub fn reflective(mut self) -> Self {
        self.reflective = true;
        self
    }

    pub fn glow(mut self) -> Self {
        self.glow = true;
        self
    }

    pub fn bias(mut self, bias: i32) -> Self {
        self.bias = bias;
        self
    }

    pub fn caps(mut self, start: bool, end: bool) -> Self {
        self.caps = (start, end);
        self
    }

    pub fn tint(mut self, tint: Rgb) -> Self {
        self.tint = tint;
        self
    }

    pub fn both_sides(mut self) -> Self {
        self.both_sides = true;
        self
    }
}

pub fn road_path(track: &Track, from: (usize, f32), to: (usize, f32)) -> Vec<Frame> {
    let mut stations = vec![from];
    for index in from.0 + 1..=to.0 {
        if (index, 0.0) != to {
            stations.push((index, 0.0));
        }
    }
    if stations.last() != Some(&to) {
        stations.push(to);
    }
    stations
        .into_iter()
        .map(|(index, t)| {
            let (a, b) = (track.sample(index), track.sample(index + 1));
            let mix = |p: f32, q: f32| p + (q - p) * t;
            let (ar, br) = (a.right(), b.right());
            let right = (mix(ar.0, br.0), mix(ar.1, br.1));
            let length = right.0.hypot(right.1).max(1e-6);
            Frame {
                x: mix(a.x, b.x),
                y: mix(a.y, b.y),
                z: mix(a.z, b.z),
                right: (right.0 / length, right.1 / length),
                half: mix(track.half_width(index), track.half_width(index + 1)),
                road: Some((index, t)),
            }
        })
        .collect()
}

pub fn straight_path(start: [f32; 3], end: [f32; 3], half: f32) -> Vec<Frame> {
    let (dx, dz) = (end[0] - start[0], end[2] - start[2]);
    let length = dx.hypot(dz).max(1e-6);
    let right = (dz / length, -dx / length);
    [start, end]
        .map(|point| Frame {
            x: point[0],
            y: point[1],
            z: point[2],
            right,
            half,
            road: None,
        })
        .to_vec()
}

fn face_uv(point: [f32; 3], outward: [f32; 3], texels: f32) -> (f32, f32) {
    let length = outward[0].hypot(outward[2]).max(f32::EPSILON);
    let across = (point[0] * outward[2] - point[2] * outward[0]) / length;
    (across * texels, -point[1] * texels)
}

pub fn along(track: &Track, index: usize, metres: f32) -> (usize, f32) {
    let steps = metres / SAMPLE;
    let whole = steps.floor();
    let index = (index as f32 + whole).max(0.0) as usize;
    (
        index.min(track.samples.len().saturating_sub(2)),
        steps - whole,
    )
}

impl Kit<'_> {
    pub fn place(&self, frame: &Frame, knot: &Knot) -> [f32; 3] {
        let lateral = knot.edge * frame.half + knot.offset;
        let (x, z) = (
            frame.x + frame.right.0 * lateral,
            frame.z + frame.right.1 * lateral,
        );
        let base = if knot.on_ground {
            (self.ground)(x, z)
        } else {
            match frame.road {
                Some((index, t)) => {
                    let clamp = |index: usize| {
                        let half = self.track.half_width(index);
                        self.track.side_height(index, lateral.clamp(-half, half))
                    };
                    let (a, b) = (clamp(index), clamp(index + 1));
                    frame.y + a + (b - a) * t
                }
                None => frame.y,
            }
        };
        [x, base + knot.up, z]
    }

    fn shade(&self, quad: &[[f32; 3]; 4]) -> Option<(f32, [f32; 3])> {
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (u, v) = (sub(quad[1], quad[0]), sub(quad[2], quad[0]));
        let (u2, v2) = (sub(quad[3], quad[1]), sub(quad[3], quad[2]));
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let (n1, n2) = (cross(u, v), cross(v2, u2));
        let normal = [n1[0] + n2[0], n1[1] + n2[1], n1[2] + n2[2]];
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if length < 1e-6 {
            return None;
        }
        let normal = normal.map(|value| value / length);
        let sun = self.lighting.sun_direction;
        let facing = normal[0] * sun[0] + normal[1] * sun[1] + normal[2] * sun[2];
        Some((SHADE_AMBIENT + SHADE_SUN * facing.max(0.0), normal))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn quad(
        &self,
        renderer: &mut Renderer,
        local: &Local,
        quad: [[f32; 3]; 4],
        uv: [(f32, f32); 4],
        hint: Option<[f32; 3]>,
        sweep: &Sweep,
    ) {
        let Some((_, normal)) = self.shade(&quad) else {
            return;
        };
        let flipped = hint.is_some_and(|hint| {
            hint[0] * normal[0] + hint[1] * normal[1] + hint[2] * normal[2] < 0.0
        });
        let (quad, uv) = if flipped {
            (
                [quad[1], quad[0], quad[3], quad[2]],
                [uv[1], uv[0], uv[3], uv[2]],
            )
        } else {
            (quad, uv)
        };
        let Some((shade, normal)) = self.shade(&quad) else {
            return;
        };
        let centre = [0, 1, 2].map(|axis| quad.iter().map(|p| p[axis]).sum::<f32>() * 0.25);
        let toward = [0, 1, 2].map(|axis| self.eye[axis] - centre[axis]);
        let facing = toward[0] * normal[0] + toward[1] * normal[1] + toward[2] * normal[2];
        if facing < 0.0 && !sweep.both_sides && hint.is_some() {
            return;
        }
        let distance =
            (toward[0] * toward[0] + toward[1] * toward[1] + toward[2] * toward[2]).sqrt();
        let subdivide = if distance < CLOSE_SUBDIVIDE {
            3
        } else if distance < NEAR_SUBDIVIDE {
            2
        } else {
            1
        };
        let uvs = rebase(&uv);
        let points = [0, 1, 2, 3].map(|corner| {
            let [x, _, z] = quad[corner];
            let color = if sweep.glow {
                sweep.tint
            } else {
                self.lighting
                    .lit_by_beam(lit(&self.lighting, shade, sweep.tint), x, z)
            };
            let color = if sweep.reflective {
                lerp_rgb(color, REFLECT_COLOR, self.lighting.reflection(x, z))
            } else {
                color
            };
            Point::new(local.point(quad[corner]), color, uvs[corner])
        });
        let mut surface = sweep.surface;
        if let (Some(base), Some(texture)) = (sweep.fades, surface.texture.as_mut()) {
            let band = f32::from(fog_band(fog_amount(distance)));
            let shine = if sweep.reflective {
                self.lighting.reflection(quad[0][0], quad[0][2])
            } else {
                0.0
            };
            texture.clut.y = base + (band * (1.0 - shine)).round() as u16;
        }
        renderer.polygon(&points, surface, sweep.bias, subdivide);
    }

    fn perimeter(ring: &[[f32; 3]], closed: bool) -> Vec<f32> {
        let mut travelled = vec![0.0];
        let count = ring.len() + usize::from(closed);
        for index in 1..count {
            let (a, b) = (ring[index - 1], ring[index % ring.len()]);
            let step =
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            travelled.push(travelled[index - 1] + step);
        }
        travelled
    }

    #[allow(clippy::too_many_arguments)]
    fn band(
        &self,
        renderer: &mut Renderer,
        local: &Local,
        rings: &[Vec<[f32; 3]>],
        closed: bool,
        inward: bool,
        oriented: bool,
        sweep: &Sweep,
    ) {
        let count = rings[0].len();
        if count < 2 {
            return;
        }
        let edges = if closed { count } else { count - 1 };
        let mut lengths = vec![0.0f32; count];
        for station in 0..rings.len() {
            let around = Self::perimeter(&rings[station], closed);
            if station > 0 {
                for knot in 0..count {
                    let (a, b) = (rings[station - 1][knot], rings[station][knot]);
                    lengths[knot] += (b[0] - a[0]).hypot(b[2] - a[2]).hypot(b[1] - a[1]);
                }
            }
            if station + 1 == rings.len() {
                break;
            }
            let next_around = Self::perimeter(&rings[station + 1], closed);
            let mut next_lengths = lengths.clone();
            for knot in 0..count {
                let (a, b) = (rings[station][knot], rings[station + 1][knot]);
                next_lengths[knot] += (b[0] - a[0]).hypot(b[2] - a[2]).hypot(b[1] - a[1]);
            }
            for edge in 0..edges {
                let (from, to) = (edge, (edge + 1) % count);
                let (from, to) = if inward { (to, from) } else { (from, to) };
                let to_v = |around: &Vec<f32>, knot: usize| {
                    if knot == 0 && closed && (from == count - 1 || to == count - 1) {
                        around[count]
                    } else {
                        around[knot]
                    }
                };
                let quad = [
                    rings[station][from],
                    rings[station + 1][from],
                    rings[station][to],
                    rings[station + 1][to],
                ];
                let hint = oriented.then(|| {
                    let centroid = |ring: &Vec<[f32; 3]>| {
                        [0, 1, 2].map(|axis| {
                            ring.iter().map(|p| p[axis]).sum::<f32>() / ring.len() as f32
                        })
                    };
                    let (a, b) = (centroid(&rings[station]), centroid(&rings[station + 1]));
                    let middle =
                        [0, 1, 2].map(|axis| quad.iter().map(|p| p[axis]).sum::<f32>() * 0.25);
                    let sign = if inward { -1.0 } else { 1.0 };
                    [0, 1, 2].map(|axis| (middle[axis] - (a[axis] + b[axis]) * 0.5) * sign)
                });
                let uv = [
                    (
                        lengths[from] * sweep.texels,
                        to_v(&around, from) * sweep.texels,
                    ),
                    (
                        next_lengths[from] * sweep.texels,
                        to_v(&next_around, from) * sweep.texels,
                    ),
                    (lengths[to] * sweep.texels, to_v(&around, to) * sweep.texels),
                    (
                        next_lengths[to] * sweep.texels,
                        to_v(&next_around, to) * sweep.texels,
                    ),
                ];
                self.quad(renderer, local, quad, uv, hint, sweep);
            }
        }
    }

    fn cap(
        &self,
        renderer: &mut Renderer,
        local: &Local,
        ring: &[[f32; 3]],
        outward: [f32; 3],
        sweep: &Sweep,
    ) {
        for index in 1..ring.len().saturating_sub(1) {
            let (a, b, c) = (ring[0], ring[index], ring[index + 1]);
            let level = outward[1].abs() > outward[0].abs().max(outward[2].abs());
            let uv = [a, b, c, c].map(|point| {
                if level {
                    (point[0] * sweep.texels, point[2] * sweep.texels)
                } else {
                    face_uv(point, outward, sweep.texels)
                }
            });
            self.quad(renderer, local, [a, b, c, c], uv, Some(outward), sweep);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ring_cap(
        &self,
        renderer: &mut Renderer,
        local: &Local,
        inner: &[[f32; 3]],
        outer: &[[f32; 3]],
        outward: [f32; 3],
        sweep: &Sweep,
    ) {
        for index in 0..inner.len().min(outer.len()) - 1 {
            let quad = [
                outer[index],
                outer[index + 1],
                inner[index],
                inner[index + 1],
            ];
            let uv = quad.map(|point| face_uv(point, outward, sweep.texels));
            self.quad(renderer, local, quad, uv, Some(outward), sweep);
        }
    }

    pub fn sweep(&self, renderer: &mut Renderer, path: &[Frame], sweep: &Sweep) {
        if path.len() < 2 {
            return;
        }
        let first = &path[0];
        let local = Local::at(renderer, [first.x, first.y, first.z]);
        let heading = |a: &Frame, b: &Frame| [b.x - a.x, b.y - a.y, b.z - a.z];
        let last = path.len() - 1;
        let backward = heading(&path[1], &path[0]);
        let forward = heading(&path[last - 1], &path[last]);
        let rings = |knots: &[Knot]| -> Vec<Vec<[f32; 3]>> {
            let top = knots.iter().map(|knot| knot.up).fold(0.0, f32::max);
            path.iter()
                .map(|frame| {
                    let lump = Self::lump(sweep, frame);
                    knots
                        .iter()
                        .map(|knot| {
                            let rise = if top > 0.0 {
                                knot.up.max(0.0) / top
                            } else {
                                0.0
                            };
                            let mut point = self.place(frame, knot);
                            point[1] += lump * rise * rise;
                            point
                        })
                        .collect()
                })
                .collect()
        };
        match &sweep.shape {
            Shape::Strip(knots) => {
                let rings = rings(knots);
                self.band(renderer, &local, &rings, false, false, false, sweep);
            }
            Shape::Loop(knots) | Shape::Shell(knots) => {
                let rings = rings(knots);
                let closed = matches!(sweep.shape, Shape::Loop(_));
                self.band(renderer, &local, &rings, closed, false, true, sweep);
                if sweep.caps.0 {
                    self.cap(renderer, &local, &rings[0], backward, sweep);
                }
                if sweep.caps.1 {
                    self.cap(renderer, &local, &rings[last], forward, sweep);
                }
            }
            Shape::Ring { inner, outer } => {
                let (inside, outside) = (rings(inner), rings(outer));
                self.band(renderer, &local, &inside, false, true, true, sweep);
                if sweep.outer_faces {
                    self.band(renderer, &local, &outside, false, false, true, sweep);
                }
                if sweep.caps.0 {
                    self.ring_cap(renderer, &local, &inside[0], &outside[0], backward, sweep);
                }
                if sweep.caps.1 {
                    self.ring_cap(
                        renderer,
                        &local,
                        &inside[last],
                        &outside[last],
                        forward,
                        sweep,
                    );
                }
            }
        }
    }

    fn lump(sweep: &Sweep, frame: &Frame) -> f32 {
        let (Some((seed, amount)), Some((index, t))) = (sweep.lumps, frame.road) else {
            return 0.0;
        };
        let along = index as f32 + t;
        let broad = crate::rng::value_noise(seed, along / 1.7) - 0.5;
        let fine = crate::rng::value_noise(seed ^ 0x1u64, along / 0.6) - 0.5;
        (broad + fine * 0.5) * amount
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prism(
        &self,
        renderer: &mut Renderer,
        base: [f32; 3],
        bottom: &[[f32; 3]],
        top: &[[f32; 3]],
        hidden: &[usize],
        sweep: &Sweep,
    ) {
        let local = Local::at(renderer, base);
        let ring = |offsets: &[[f32; 3]]| -> Vec<[f32; 3]> {
            offsets
                .iter()
                .map(|offset| [0, 1, 2].map(|axis| base[axis] + offset[axis]))
                .collect()
        };
        let (low, high) = (ring(bottom), ring(top));
        let count = low.len();
        let mut along = 0.0;
        for index in 0..count {
            let next = (index + 1) % count;
            let width = (low[next][0] - low[index][0]).hypot(low[next][2] - low[index][2]);
            let (u0, u1) = (along * sweep.texels, (along + width) * sweep.texels);
            along += width;
            if hidden.contains(&index) {
                continue;
            }
            let outward = [
                (bottom[index][0] + bottom[next][0]) * 0.5,
                0.0,
                (bottom[index][2] + bottom[next][2]) * 0.5,
            ];
            let height = high[index][1] - low[index][1];
            self.quad(
                renderer,
                &local,
                [high[index], high[next], low[index], low[next]],
                [
                    (u0, 0.0),
                    (u1, 0.0),
                    (u0, height * sweep.texels),
                    (u1, height * sweep.texels),
                ],
                Some(outward),
                sweep,
            );
        }
        self.cap(renderer, &local, &high, [0.0, 1.0, 0.0], sweep);
    }

    pub fn block(
        &self,
        renderer: &mut Renderer,
        base: [f32; 3],
        heading: f32,
        size: (f32, f32, f32),
        sweep: &Sweep,
    ) {
        let (forward, right) = (
            (heading.sin(), heading.cos()),
            (heading.cos(), -heading.sin()),
        );
        let (half_width, half_depth, height) = size;
        let start = [
            base[0] - forward.0 * half_depth,
            base[1],
            base[2] - forward.1 * half_depth,
        ];
        let end = [
            base[0] + forward.0 * half_depth,
            base[1],
            base[2] + forward.1 * half_depth,
        ];
        let mut path = straight_path(start, end, half_width);
        for frame in &mut path {
            frame.right = right;
        }
        let knots = vec![
            Knot::road(-1.0, 0.0, 0.0),
            Knot::road(-1.0, 0.0, height),
            Knot::road(1.0, 0.0, height),
            Knot::road(1.0, 0.0, 0.0),
        ];
        let block = Sweep {
            shape: Shape::Loop(knots),
            texels: sweep.texels,
            tint: sweep.tint,
            surface: sweep.surface,
            bias: sweep.bias,
            caps: (true, true),
            outer_faces: false,
            both_sides: sweep.both_sides,
            glow: sweep.glow,
            reflective: sweep.reflective,
            lumps: None,
            fades: sweep.fades,
        };
        self.sweep(renderer, &path, &block);
    }
}

impl Clone for Shape {
    fn clone(&self) -> Self {
        match self {
            Shape::Strip(knots) => Shape::Strip(knots.clone()),
            Shape::Loop(knots) => Shape::Loop(knots.clone()),
            Shape::Shell(knots) => Shape::Shell(knots.clone()),
            Shape::Ring { inner, outer } => Shape::Ring {
                inner: inner.clone(),
                outer: outer.clone(),
            },
        }
    }
}
