use psxel_math::{Mat3Fx12, Vec3i16};

use crate::biome::Rgb;
use crate::render::{world_to_psx, Point, Renderer, Surface};
use crate::track::{Track, SAMPLE};

const TILE: f32 = 64.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Face {
    Inner,
    Outer,
    Top,
    Bottom,
    Start,
    End,
}

#[derive(Clone, Copy)]
pub struct Section {
    pub side: f32,
    pub inner: f32,
    pub outer: f32,
    pub inner_bottom: f32,
    pub outer_bottom: f32,
    pub top: f32,
}

impl Section {
    pub fn block(side: f32, inner: f32, outer: f32, bottom: f32, top: f32) -> Self {
        Self {
            side,
            inner,
            outer,
            inner_bottom: bottom,
            outer_bottom: bottom,
            top,
        }
    }

    fn corners(&self) -> [(f32, f32); 4] {
        [
            (self.inner, self.inner_bottom),
            (self.inner, self.top),
            (self.outer, self.top),
            (self.outer, self.outer_bottom),
        ]
    }
}

pub struct Extruder<'a> {
    pub track: &'a Track,
    pub texels: f32,
    pub light: &'a dyn Fn(f32, f32, f32) -> Rgb,
}

impl Extruder<'_> {
    fn position(&self, (index, t): (usize, f32), side: f32, offset: f32, up: f32) -> [f32; 3] {
        let spot = |index: usize| {
            let sample = self.track.sample(index);
            let half = self.track.half_width(index);
            let (x, z) = sample.offset(side * (half + offset));
            [
                x,
                sample.y + self.track.side_height(index, half * side) + up,
                z,
            ]
        };
        let (a, b) = (spot(index), spot(index + 1));
        [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * t)
    }

    fn stations(from: (usize, f32), to: (usize, f32)) -> Vec<(usize, f32)> {
        let mut stations = vec![from];
        for index in from.0 + 1..=to.0 {
            if (index, 0.0) != to {
                stations.push((index, 0.0));
            }
        }
        stations.push(to);
        stations
    }

    pub fn extrude(
        &self,
        renderer: &mut Renderer,
        span: ((usize, f32), (usize, f32)),
        section: Section,
        faces: &[Face],
        surface: Surface,
        bias: i32,
    ) {
        let stations = Self::stations(span.0, span.1);
        let origin = self.position(stations[0], section.side, 0.0, 0.0);
        let anchor = world_to_psx(origin[0], origin[1], origin[2]);
        renderer.set_object(anchor, Mat3Fx12::IDENTITY);
        let local = |point: [f32; 3]| {
            let position = world_to_psx(point[0], point[1], point[2]);
            Vec3i16::new(
                (position.x - anchor.x) as i16,
                (position.y - anchor.y) as i16,
                (position.z - anchor.z) as i16,
            )
        };
        let corners = section.corners();
        let ring = |station: (usize, f32)| {
            corners.map(|(offset, up)| self.position(station, section.side, offset, up))
        };
        let shades = [0.7, 1.1, 0.95, 0.45];
        let sides = [
            (Face::Inner, 0usize, 1usize),
            (Face::Top, 1, 2),
            (Face::Outer, 2, 3),
            (Face::Bottom, 3, 0),
        ];
        let mut emit = |quad: [[f32; 3]; 4], uv: [(f32, f32); 4], shade: f32| {
            let base_u = (uv.iter().map(|c| c.0).fold(f32::MAX, f32::min) / TILE).floor() * TILE;
            let base_v = (uv.iter().map(|c| c.1).fold(f32::MAX, f32::min) / TILE).floor() * TILE;
            let points = [0, 1, 2, 3].map(|corner| {
                let [x, _, z] = quad[corner];
                Point::new(
                    local(quad[corner]),
                    (self.light)(x, z, shade),
                    (
                        (uv[corner].0 - base_u).clamp(0.0, 255.0) as u8,
                        (uv[corner].1 - base_v).clamp(0.0, 255.0) as u8,
                    ),
                )
            });
            renderer.polygon(&points, surface, bias, 1);
        };
        let mut travelled = 0.0;
        for pair in stations.windows(2) {
            let (a, b) = (ring(pair[0]), ring(pair[1]));
            let run = {
                let (p, q) = (a[0], b[0]);
                (q[0] - p[0]).hypot(q[2] - p[2])
            };
            let (u0, u1) = (travelled * self.texels, (travelled + run) * self.texels);
            travelled += run;
            for (number, &(face, from, to)) in sides.iter().enumerate() {
                if !faces.contains(&face) {
                    continue;
                }
                let across = |corner: usize| {
                    let (offset, up) = corners[corner];
                    match face {
                        Face::Top | Face::Bottom => offset * self.texels,
                        _ => -up * self.texels,
                    }
                };
                emit(
                    [a[from], b[from], a[to], b[to]],
                    [
                        (u0, across(from)),
                        (u1, across(from)),
                        (u0, across(to)),
                        (u1, across(to)),
                    ],
                    shades[number],
                );
            }
        }
        for (face, station) in [
            (Face::Start, stations[0]),
            (Face::End, stations[stations.len() - 1]),
        ] {
            if !faces.contains(&face) {
                continue;
            }
            let cap = ring(station);
            let uv = corners.map(|(offset, up)| (offset * self.texels, -up * self.texels));
            emit(
                [cap[1], cap[2], cap[0], cap[3]],
                [uv[1], uv[2], uv[0], uv[3]],
                0.8,
            );
        }
    }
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
