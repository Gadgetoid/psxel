use super::*;

pub(super) const RIVERBED_MARGIN: f32 = 2.0;
pub(super) const LAKE_DEPTH: f32 = 2.5;
pub(super) const LAKE_SHELF: f32 = 8.0;
pub(super) const LAKE_BANK: f32 = 22.0;
pub(super) const LAKE_LEVEE: f32 = 4.0;
const LAKE_EDGE: f32 = 0.05;
const LAKE_BEACH: f32 = 0.15;
const LAKE_BANK_SLOPE: f32 = 0.45;
const LAKE_RAGGED: f32 = 5.0;
const LAKE_RAGGED_SCALE: f32 = 22.0;
const LAKE_BED_NOISE: f32 = 0.8;
pub(super) const FORD_WATER: f32 = 0.18;
const FORD_APRON: f32 = 0.6;
const STREAM_WIDTH: (f32, f32) = (2.5, 4.5);
const STREAM_DEPTH: (f32, f32) = (1.2, 2.0);
const STREAM_STEP: f32 = 3.0;
const STREAM_STEPS: usize = 80;
const STREAM_RUN_OUT: f32 = 6.0;
const STREAM_KEEP: f32 = 8.0;
const STREAM_SINK: f32 = 0.6;
const STREAM_CUT: f32 = 6.0;
const STREAM_DIP: f32 = 1.6;
const PERCH: f32 = 0.3;
const STREAM_STEER: f32 = 0.06;
const STREAM_SOURCE: f32 = 0.35;
const STREAM_MOUTH: usize = 5;
const RIVERSIDE_SHORE: f32 = 3.0;
const RIVERSIDE_SWAY: f32 = 6.0;
const RIVERSIDE_FLARE: f32 = 10.0;
const RIVERSIDE_EASE: f32 = 30.0;
const RIVERSIDE_DROP: f32 = 1.4;
const RIVERSIDE_HOLD: f32 = 2.0;
const RIVERSIDE_PART: f32 = 0.6;
const RIVERSIDE_BANK_MAX: f32 = 2.5;
const BRIDGE_CLEAR: f32 = 2.2;
const BRIDGE_OWN: usize = 20;
const BRIDGE_LONGEST: usize = 8;
const BRIDGE_ARCH: f32 = 0.8;
const BRIDGE_WATER_REACH: f32 = 12.0;
const BRIDGE_LOOKAHEAD: f32 = 8.0;
const BRIDGE_LIFT_MAX: f32 = 3.5;
const BRIDGE_RAMP_REACH: f32 = 2.5;
pub(super) const HUMP_WIDTH: f32 = 7.0;
const WADES_MAX: usize = 2;
const CUT_BACK: usize = 4;
const POND_RADIUS: (f32, f32) = (8.0, 15.0);
const POND_CLEARANCE: f32 = 8.0;
const POND_STRETCH: f32 = 0.3;
const POND_PROBES: usize = 12;
const POND_RIM: f32 = 2.0;
const POND_SPILL: f32 = 0.8;
const MEANDER_WAVE: (f32, f32) = (40.0, 65.0);
const MEANDER_SWING: (f32, f32) = (0.45, 0.85);
const MEANDER_EASE: f32 = 14.0;
const BEND_RADIUS: f32 = 14.0;
const BEND_WIDEN: f32 = 0.5;
const BEND_DEEPEN: f32 = 0.45;
const THALWEG_SHIFT: f32 = 0.5;
const STREAM_EDGE: f32 = 0.05;
const STREAM_LEVEE: f32 = 2.0;
const STREAM_RIM: f32 = 0.4;
pub(super) const STREAM_BANK: f32 = 9.0;
const STREAM_BANK_SLOPE: f32 = 0.6;
const RAPIDS: (f32, f32) = (0.03, 0.08);
const SPEED_RANGE: (f32, f32) = (0.5, 3.0);
const SPEED_SLOPE: f32 = 12.0;
const FORD_SLAB_MARGIN: f32 = 1.0;
const FORD_SLAB_REACH: f32 = 15.0;
const CORRIDOR_MARGIN: f32 = 1.0;
const STREAM_OWN_REACH: f32 = 30.0;
const FORD_DRIFT: f32 = 0.05;
const FORD_SMOOTH: usize = 3;
pub(super) const HUMP_RISE: f32 = 1.3;
const HUMP_CLEAR: f32 = 1.6;
const HUMP_ABUTMENT: f32 = 0.8;
const HUMP_SPRING: f32 = 0.3;
const HUMP_DECK: f32 = 0.7;
const CULVERT_ABOVE: f32 = 4.0;
const CHUNK_SEGMENTS: usize = 8;
const RAVINE_RIVER_STEP: f32 = 6.0;
const RAVINE_RIVER_REACH: i32 = 20;
const RAVINE_RIVER_FALL: f32 = 0.004;
const RAVINE_RIVER_SINK: f32 = 0.2;
const STREAM_VEER: f32 = 1.0;
const STREAM_OWN_ROAD: usize = 10;
const STREAM_POOL: f32 = 6.0;
const STREAM_MIN_UP: usize = 6;
const STREAM_MIN_DOWN: usize = 15;
const STREAM_SPRING: usize = 3;
const RIFFLE: f32 = 0.2;
const FALL_MIN: f32 = 0.8;
const FALL_MAX: f32 = 3.0;
const FALL_RUN: f32 = 0.8;
const FALL_SHOW: f32 = 0.3;
const PLUNGE: f32 = 1.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct StreamPoint {
    pub x: f32,
    pub z: f32,
    pub surface: f32,
    pub width: f32,
    pub depth: f32,
    pub bend: f32,
    pub phase: f32,
    pub rush: f32,
}

impl StreamPoint {
    pub fn at(x: f32, z: f32, width: f32) -> Self {
        Self {
            x,
            z,
            width,
            ..Self::default()
        }
    }

    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let mix = |from: f32, to: f32| from + (to - from) * t;
        Self {
            x: mix(a.x, b.x),
            z: mix(a.z, b.z),
            surface: mix(a.surface, b.surface),
            width: mix(a.width, b.width),
            depth: mix(a.depth, b.depth),
            bend: mix(a.bend, b.bend),
            phase: mix(a.phase, b.phase),
            rush: mix(a.rush, b.rush),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Stream {
    pub crossing: usize,
    pub(super) index: usize,
    anchor: (f32, f32),
    pub frozen: bool,
    pub path: Vec<StreamPoint>,
    pub falls: Vec<Fall>,
    pond: Option<Pond>,
    wades: Vec<(f32, f32)>,
    pub bounds: (f32, f32, f32, f32),
    chunks: Vec<(usize, (f32, f32, f32, f32))>,
}

#[derive(Clone, Debug)]
pub struct Lake {
    pub path: Vec<StreamPoint>,
    pub level: f32,
    pub frozen: bool,
    pub bounds: (f32, f32, f32, f32),
    pub(super) shore: (usize, usize),
    pub(super) end: usize,
    key: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterPoint {
    pub level: f32,
    pub along: f32,
    pub across: f32,
    pub rush: f32,
    pub still: bool,
    pub frozen: bool,
    pub muddy: bool,
}

struct TracePoint {
    x: f32,
    z: f32,
    surface: f32,
    ground: f32,
    plunge: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bridging {
    first: usize,
    last: usize,
    surface: f32,
    width: f32,
    road: f32,
    closest: (f32, usize),
}

#[derive(Clone, Copy, Debug)]
struct Pond {
    x: f32,
    z: f32,
    forward: (f32, f32),
    radius: f32,
    level: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Humpback {
    pub first: usize,
    pub last: usize,
    pub x: f32,
    pub z: f32,
    pub forward: (f32, f32),
    pub span: f32,
    pub spring: f32,
    pub crown: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Fall {
    pub x: f32,
    pub z: f32,
    pub heading: f32,
    pub top: f32,
    pub bottom: f32,
    pub width: f32,
    pub run: f32,
}

pub(super) struct StreamHit {
    segment: usize,
    pub(super) distance: f32,
    lateral: f32,
    pub(super) point: StreamPoint,
}

pub(super) struct LakeHit {
    pub(super) beyond: f32,
}

fn padded_bounds(points: &[StreamPoint]) -> (f32, f32, f32, f32) {
    points.iter().fold(
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
        |(min_x, min_z, max_x, max_z), point| {
            (
                min_x.min(point.x - point.width),
                min_z.min(point.z - point.width),
                max_x.max(point.x + point.width),
                max_z.max(point.z + point.width),
            )
        },
    )
}

fn outside(
    (min_x, min_z, max_x, max_z): (f32, f32, f32, f32),
    x: f32,
    z: f32,
    margin: f32,
) -> bool {
    x < min_x - margin || x > max_x + margin || z < min_z - margin || z > max_z + margin
}

impl Stream {
    fn new(
        index: usize,
        anchor: (f32, f32),
        crossing: usize,
        frozen: bool,
        path: Vec<StreamPoint>,
    ) -> Self {
        let chunks = (0..path.len().saturating_sub(1))
            .step_by(CHUNK_SEGMENTS)
            .map(|first| {
                let last = (first + CHUNK_SEGMENTS).min(path.len() - 1);
                (first, padded_bounds(&path[first..=last]))
            })
            .collect();
        let falls = Self::falls_of(&path);
        Self {
            crossing,
            pond: None,
            wades: Vec::new(),
            index,
            anchor,
            frozen,
            falls,
            bounds: padded_bounds(&path),
            path,
            chunks,
        }
    }

    fn shape(&self, x: f32, z: f32, margin: f32) -> Option<(f32, f32, f32)> {
        if outside(self.bounds, x, z, margin) {
            return None;
        }
        let mut shape: Option<(f32, f32, f32)> = None;
        for &(first, bounds) in &self.chunks {
            if outside(bounds, x, z, margin) {
                continue;
            }
            let last = (first + CHUNK_SEGMENTS).min(self.path.len() - 1);
            for index in first..last {
                let (a, b) = (&self.path[index], &self.path[index + 1]);
                let (sx, sz) = (b.x - a.x, b.z - a.z);
                let length = (sx * sx + sz * sz).sqrt().max(1e-6);
                let t = (((x - a.x) * sx + (z - a.z) * sz) / (length * length)).clamp(0.0, 1.0);
                let distance = (x - a.x - sx * t).hypot(z - a.z - sz * t);
                let point = StreamPoint::lerp(a, b, t);
                if distance >= point.width + margin {
                    continue;
                }
                let side = ((x - a.x) * sz - (z - a.z) * sx) / length;
                let hit = StreamHit {
                    segment: index,
                    distance,
                    lateral: if side < 0.0 { -distance } else { distance },
                    point,
                };
                let (bed, beyond) = (Self::bed(&hit), distance - point.width);
                shape = Some(match shape {
                    None => (bed, beyond, point.surface),
                    Some((low, edge, surface)) => (
                        low.min(bed),
                        edge.min(beyond),
                        if bed < low { point.surface } else { surface },
                    ),
                });
            }
        }
        shape
    }

    pub(super) fn hit(&self, x: f32, z: f32, margin: f32) -> Option<StreamHit> {
        if outside(self.bounds, x, z, margin) {
            return None;
        }
        let mut best: Option<StreamHit> = None;
        for &(first, bounds) in &self.chunks {
            if outside(bounds, x, z, margin) {
                continue;
            }
            let last = (first + CHUNK_SEGMENTS).min(self.path.len() - 1);
            for index in first..last {
                let (a, b) = (&self.path[index], &self.path[index + 1]);
                let (sx, sz) = (b.x - a.x, b.z - a.z);
                let length = (sx * sx + sz * sz).sqrt().max(1e-6);
                let t = (((x - a.x) * sx + (z - a.z) * sz) / (length * length)).clamp(0.0, 1.0);
                let distance = (x - a.x - sx * t).hypot(z - a.z - sz * t);
                if best.as_ref().is_none_or(|hit| distance < hit.distance) {
                    let side = ((x - a.x) * sz - (z - a.z) * sx) / length;
                    best = Some(StreamHit {
                        segment: index,
                        distance,
                        lateral: if side < 0.0 { -distance } else { distance },
                        point: StreamPoint::lerp(a, b, t),
                    });
                }
            }
        }
        best.filter(|hit| hit.distance < hit.point.width + margin)
    }

    pub(super) fn clearance(&self, x: f32, z: f32, reach: f32, road_y: f32) -> f32 {
        if outside(self.bounds, x, z, reach) {
            return f32::MAX;
        }
        self.path
            .iter()
            .filter(|point| {
                (point.x - self.anchor.0).hypot(point.z - self.anchor.1) > STREAM_OWN_REACH
                    && point.surface > road_y - BRIDGE_CLEAR
                    && point.surface - point.depth < road_y + CULVERT_ABOVE
            })
            .map(|point| (point.x - x).hypot(point.z - z) - point.width - STREAM_LEVEE)
            .fold(f32::MAX, f32::min)
    }

    fn near_crossing(&self, x: f32, z: f32) -> bool {
        self.path
            .get(self.crossing)
            .map(|ford| (ford.x, ford.z))
            .into_iter()
            .chain(self.wades.iter().copied())
            .any(|(fx, fz)| (fx - x).hypot(fz - z) < FORD_SLAB_REACH)
    }

    fn falls_of(path: &[StreamPoint]) -> Vec<Fall> {
        path.windows(2)
            .filter_map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let run = (b.x - a.x).hypot(b.z - a.z);
                (a.surface - b.surface > FALL_SHOW && run < FALL_RUN * 2.0).then_some(Fall {
                    x: a.x,
                    z: a.z,
                    heading: (b.x - a.x).atan2(b.z - a.z),
                    top: a.surface,
                    bottom: b.surface,
                    width: a.width.min(b.width),
                    run,
                })
            })
            .collect()
    }

    fn bed(hit: &StreamHit) -> f32 {
        let point = &hit.point;
        if hit.distance >= point.width {
            return point.surface - STREAM_EDGE + (hit.distance - point.width) * STREAM_BANK_SLOPE;
        }
        let thalweg = -point.bend * THALWEG_SHIFT * point.width;
        let span = if hit.lateral >= thalweg {
            point.width - thalweg
        } else {
            point.width + thalweg
        };
        let across = ((hit.lateral - thalweg).abs() / span.max(0.5)).min(1.0);
        point.surface - STREAM_EDGE - (point.depth - STREAM_EDGE).max(0.0) * (1.0 - across * across)
    }
}

impl Lake {
    pub(super) fn new(
        path: Vec<StreamPoint>,
        level: f32,
        frozen: bool,
        shore: (usize, usize),
        end: usize,
        key: u64,
    ) -> Self {
        let mut path = path;
        for point in &mut path {
            point.surface = level;
        }
        Self {
            bounds: padded_bounds(&path),
            path,
            level,
            frozen,
            shore,
            end,
            key,
        }
    }

    pub(super) fn pond(&self) -> bool {
        self.shore == (0, 0)
    }

    fn ragged(&self, x: f32, z: f32) -> f32 {
        value_noise_2d(self.key, x / LAKE_RAGGED_SCALE, z / LAKE_RAGGED_SCALE) * LAKE_RAGGED
    }

    pub(super) fn hit(&self, x: f32, z: f32, margin: f32) -> Option<LakeHit> {
        if outside(self.bounds, x, z, margin) {
            return None;
        }
        let beyond = self
            .path
            .windows(2)
            .map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let (sx, sz) = (b.x - a.x, b.z - a.z);
                let length = sx * sx + sz * sz;
                let t = (((x - a.x) * sx + (z - a.z) * sz) / length.max(1e-6)).clamp(0.0, 1.0);
                (x - a.x - sx * t).hypot(z - a.z - sz * t) - (a.width + (b.width - a.width) * t)
            })
            .fold(f32::MAX, f32::min);
        (beyond < margin).then(|| LakeHit {
            beyond: beyond + self.ragged(x, z),
        })
    }

    fn bed(&self, hit: &LakeHit, x: f32, z: f32) -> f32 {
        let shelf = smooth(-hit.beyond / LAKE_SHELF);
        let noise = (value_noise_2d(self.key ^ 0xbed, x / 9.0, z / 9.0) - 0.5) * LAKE_BED_NOISE;
        self.level - LAKE_EDGE - (LAKE_DEPTH - LAKE_EDGE + noise) * shelf
    }

    pub(super) fn relevel(&mut self, level: f32) {
        self.level = level;
        for point in &mut self.path {
            point.surface = level;
        }
    }
}

impl Track {
    pub(super) fn carve_water(&self, terrain: &mut Terrain, x: f32, z: f32, road_guard: f32) {
        for stream in self.fords.iter().chain(&self.rivers) {
            let Some((bed, edge, surface)) = stream.shape(x, z, STREAM_LEVEE + STREAM_BANK) else {
                continue;
            };
            let target = if terrain.height > bed {
                bed
            } else {
                terrain.height.max(bed.min(surface + STREAM_RIM))
            };
            let beyond = (edge - STREAM_LEVEE) / STREAM_BANK;
            terrain.height += (target - terrain.height) * (1.0 - smooth(beyond)) * road_guard;
        }
    }

    pub(super) fn cut_channels(&self, terrain: &mut Terrain, x: f32, z: f32, road_guard: f32) {
        for stream in self.fords.iter().chain(&self.rivers) {
            if let Some((bed, edge, _)) = stream.shape(x, z, STREAM_LEVEE) {
                let channel = 1.0 - smooth(edge / STREAM_LEVEE);
                let lowest = terrain.height.min(bed);
                terrain.height += (lowest - terrain.height) * channel * road_guard;
            }
        }
    }

    pub(super) fn carve_lakes(&self, terrain: &mut Terrain, x: f32, z: f32, road_guard: f32) {
        let hits: Vec<(&Lake, LakeHit)> = self
            .lakes
            .iter()
            .filter_map(|lake| {
                lake.hit(x, z, LAKE_LEVEE + LAKE_BANK + LAKE_RAGGED)
                    .map(|hit| (lake, hit))
            })
            .collect();
        if hits.is_empty() {
            return;
        }
        let channel = self
            .fords
            .iter()
            .chain(&self.rivers)
            .filter_map(|stream| stream.hit(x, z, STREAM_LEVEE))
            .map(|hit| 1.0 - smooth((hit.distance - hit.point.width) / STREAM_LEVEE))
            .fold(0.0, f32::max);
        let keep_channel =
            |target: f32, height: f32| target + (target.min(height) - target) * channel;
        if let Some(bed) = hits
            .iter()
            .filter(|(_, hit)| hit.beyond <= 0.0)
            .map(|(lake, hit)| lake.bed(hit, x, z))
            .reduce(f32::min)
        {
            let bed = keep_channel(bed, terrain.height);
            terrain.height += (bed - terrain.height) * road_guard;
            return;
        }
        for (lake, hit) in &hits {
            let beyond = hit.beyond.max(0.0);
            let low = lake.level - LAKE_EDGE + beyond * LAKE_BEACH;
            let high = lake.level - LAKE_EDGE + beyond * LAKE_BANK_SLOPE;
            let target = keep_channel(terrain.height.clamp(low, high.max(low)), terrain.height);
            let weight = 1.0 - smooth((beyond - LAKE_LEVEE) / LAKE_BANK);
            terrain.height += (target - terrain.height) * weight * road_guard;
        }
    }

    pub fn water_surface(&self, x: f32, z: f32, road: Option<RoadPoint>) -> Option<WaterPoint> {
        let pool = road
            .filter(|road| road.distance <= self.half_width(road.index))
            .and_then(|road| self.mud_pool(road.index, road.t));
        if let Some(level) = pool {
            return Some(WaterPoint {
                level,
                along: z,
                across: x,
                rush: 0.0,
                still: true,
                frozen: false,
                muddy: true,
            });
        }
        let corridor = road
            .is_some_and(|road| road.distance < self.shoulder(road.index) + CORRIDOR_MARGIN)
            && !self
                .humpbacks
                .iter()
                .any(|hump| (hump.x - x).hypot(hump.z - z) < hump.span + BRIDGE_WATER_REACH);
        let stream = self
            .fords
            .iter()
            .chain(&self.rivers)
            .filter(|stream| !corridor || stream.near_crossing(x, z))
            .filter_map(|stream| stream.hit(x, z, STREAM_LEVEE).map(|hit| (stream, hit)))
            .min_by(|a, b| {
                (a.1.distance - a.1.point.width).total_cmp(&(b.1.distance - b.1.point.width))
            });
        if let Some((stream, hit)) = stream {
            let in_lake = self
                .lakes
                .iter()
                .any(|lake| lake.hit(hit.point.x, hit.point.z, LAKE_LEVEE).is_some());
            let level = if in_lake {
                hit.point.surface
            } else {
                let floor = self.terrain(hit.point.x, hit.point.z).height;
                hit.point.surface.min(floor + hit.point.depth + PERCH)
            };
            return Some(WaterPoint {
                level,
                along: hit.point.phase,
                across: hit.lateral,
                rush: hit.point.rush,
                still: false,
                frozen: stream.frozen,
                muddy: false,
            });
        }
        self.lakes
            .iter()
            .find(|lake| {
                lake.hit(x, z, LAKE_LEVEE)
                    .is_some_and(|hit| hit.beyond < LAKE_LEVEE)
            })
            .map(|lake| WaterPoint {
                level: lake.level,
                along: z,
                across: x,
                rush: 0.0,
                still: true,
                frozen: lake.frozen,
                muddy: false,
            })
    }

    fn surface_of(&self, x: f32, z: f32, frozen: bool) -> Option<f32> {
        let terrain = self.terrain(x, z);
        self.water_surface(x, z, terrain.road)
            .filter(|water| water.frozen == frozen && terrain.height < water.level)
            .map(|water| water.level)
    }

    pub fn water_at(&self, x: f32, z: f32) -> Option<f32> {
        self.surface_of(x, z, false)
    }

    pub fn ice_at(&self, x: f32, z: f32) -> Option<f32> {
        self.surface_of(x, z, true)
    }

    pub fn riverbed(&self, x: f32, z: f32) -> bool {
        self.fords
            .iter()
            .chain(&self.rivers)
            .any(|stream| stream.hit(x, z, RIVERBED_MARGIN).is_some())
            || self.lakes.iter().any(|lake| {
                lake.hit(x, z, RIVERBED_MARGIN)
                    .is_some_and(|hit| hit.beyond < RIVERBED_MARGIN)
            })
    }

    #[cfg(test)]
    pub fn in_stream(&self, x: f32, z: f32) -> bool {
        self.fords
            .iter()
            .chain(&self.rivers)
            .any(|stream| stream.hit(x, z, STREAM_LEVEE).is_some())
    }

    #[cfg(test)]
    pub fn in_lake(&self, x: f32, z: f32) -> bool {
        self.lakes
            .iter()
            .any(|lake| lake.hit(x, z, 0.0).is_some_and(|hit| hit.beyond < 0.0))
    }

    pub fn ford_slab(&self, index: usize) -> bool {
        let sample = self.sample(index);
        self.fords.iter().any(|stream| {
            stream.near_crossing(sample.x, sample.z)
                && stream.hit(sample.x, sample.z, FORD_SLAB_MARGIN).is_some()
        })
    }

    pub fn nearest_water(&self, x: f32, z: f32, reach: f32) -> Option<(f32, f32, f32)> {
        self.fords
            .iter()
            .chain(&self.rivers)
            .filter(|stream| !stream.frozen && !outside(stream.bounds, x, z, reach))
            .flat_map(|stream| stream.path.iter())
            .map(|point| ((point.x - x).hypot(point.z - z), point.x, point.z))
            .filter(|&(distance, _, _)| distance < reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(super) fn stream_above(&self, index: usize, margin: f32) -> Option<f32> {
        let sample = self.samples[index];
        self.fords
            .iter()
            .chain(&self.rivers)
            .filter_map(|stream| {
                stream
                    .hit(sample.x, sample.z, margin)
                    .map(|hit| hit.point.surface - hit.point.depth - sample.y)
            })
            .reduce(f32::max)
    }

    pub(super) fn add_ford(&mut self, center: usize) -> bool {
        let frozen = self.ground_at(center) == crate::art::Ground::Snow;
        let level = self.samples[center].y + FORD_WATER;
        let Some(stream) = self.build_stream(center, self.fords.len(), frozen, level, true) else {
            return false;
        };
        self.touch(stream.bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
        self.add_pond(
            &stream,
            crate::rng::hash(self.seed ^ 0x90d, center as u64, 0),
        );
        self.fords.push(stream);
        let last = (center + FORD_SMOOTH).min(self.samples.len() - 1);
        for sample in &mut self.samples[center.saturating_sub(FORD_SMOOTH)..=last] {
            sample.smooth = true;
        }
        true
    }

    pub(super) fn unford(&mut self, from: usize) {
        let samples = &self.samples;
        let (kept, lifted): (Vec<Stream>, Vec<Stream>) = std::mem::take(&mut self.fords)
            .into_iter()
            .partition(|stream| {
                stream.index < from
                    || (samples[stream.index].y + FORD_WATER - stream.path[stream.crossing].surface)
                        .abs()
                        < FORD_DRIFT
            });
        self.fords = kept;
        for stream in lifted {
            self.touch(stream.bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
            self.notes.retain(|note| {
                !(matches!(note.kind, NoteKind::Ford | NoteKind::Ice) && note.end == stream.index)
            });
        }
    }

    pub fn humpback_at(&self, index: usize) -> Option<&Humpback> {
        self.humpbacks
            .iter()
            .find(|hump| (hump.first.saturating_sub(1)..=hump.last).contains(&index))
    }

    pub(super) fn add_riverside(&mut self, first: usize, last: usize) -> bool {
        let last = last.min(self.samples.len() - 1);
        let distance = Self::distance(first);
        let character = self.character((first + last) / 2);
        if self.biomes.mix(distance, |biome| biome.weather).0 == crate::biome::Weather::Dust
            || character.ridge + character.gorge + character.ledge.abs() > 0.05
            || (first..=last).any(|index| {
                let sample = self.samples[index];
                sample.deck || sample.tunnel || sample.gap
            })
        {
            return false;
        }
        let key = crate::rng::hash(self.seed ^ 0x5157, first as u64, 1);
        let pick = |salt: u64, (low, high): (f32, f32)| {
            low + (high - low) * crate::rng::hash_float(key, salt, 0)
        };
        let side = if pick(0, (0.0, 1.0)) < 0.5 { -1.0 } else { 1.0 };
        let width = pick(1, STREAM_WIDTH);
        let depth = pick(2, STREAM_DEPTH);
        let wave = pick(3, MEANDER_WAVE);
        let offset = pick(4, (0.0, std::f32::consts::TAU));
        let downhill = self.samples[last].y <= self.samples[first].y;
        let order: Vec<usize> = if downhill {
            (first..=last).collect()
        } else {
            (first..=last).rev().collect()
        };
        let mut surface = f32::MAX;
        let mut path = Vec::with_capacity(order.len());
        for (step, &index) in order.iter().enumerate() {
            let sample = self.samples[index];
            let travelled = step as f32 * SAMPLE;
            let ease = smooth(travelled / RIVERSIDE_EASE)
                * smooth((order.len() - 1 - step) as f32 * SAMPLE / RIVERSIDE_EASE);
            let sway = 0.5 + 0.5 * (std::f32::consts::TAU * travelled / wave + offset).sin();
            let lateral = side
                * (self.shoulder(index)
                    + RIVERSIDE_SHORE
                    + width
                    + RIVERSIDE_SWAY * sway
                    + RIVERSIDE_FLARE * (1.0 - ease));
            let (x, z) = sample.offset(lateral);
            surface = surface.min(sample.y - RIVERSIDE_DROP);
            if sample.y - RIVERSIDE_DROP - surface > RIVERSIDE_HOLD {
                return false;
            }
            let terrain = self.terrain(x, z);
            if terrain.height > surface + RIVERSIDE_BANK_MAX {
                return false;
            }
            if terrain.road.is_some_and(|road| {
                road.index.abs_diff(index) > STREAM_OWN_ROAD
                    && road.distance < self.shoulder(road.index) + width + STREAM_KEEP
            }) || self.water_surface(x, z, None).is_some()
                || self.near_piece(x, z, width + STREAM_LEVEE)
            {
                return false;
            }
            path.push(StreamPoint {
                surface,
                depth,
                ..StreamPoint::at(x, z, width)
            });
        }
        let away = |from: &StreamPoint, toward: &StreamPoint| {
            let (dx, dz) = (toward.x - from.x, toward.z - from.z);
            let along = dx.atan2(dz);
            along + side * RIVERSIDE_PART
        };
        let anchor = order[0];
        let (head, tail) = (path[0], path[path.len() - 1]);
        let upstream_heading = away(&path[1], &head);
        let (upstream, _) = self.trace_stream(
            anchor,
            (head.x, head.z),
            upstream_heading,
            true,
            key,
            head.surface,
        );
        let downstream_heading = away(&path[path.len() - 2], &tail);
        let (downstream, _) = self.trace_stream(
            order[order.len() - 1],
            (tail.x, tail.z),
            downstream_heading,
            false,
            key,
            tail.surface,
        );
        let reach = |point: &TracePoint| StreamPoint {
            surface: point.surface,
            depth: if point.plunge { depth * PLUNGE } else { depth },
            ..StreamPoint::at(point.x, point.z, width)
        };
        let mut full: Vec<StreamPoint> = upstream.iter().rev().map(reach).collect();
        full.extend(path);
        full.extend(downstream.iter().map(reach));
        for index in 1..full.len() {
            full[index].surface = full[index].surface.min(full[index - 1].surface);
        }
        Self::finish_stream(&mut full, width, depth, usize::MAX);
        let frozen = self.ground_at(first) == crate::art::Ground::Snow;
        let middle = self.samples[(first + last) / 2];
        let stream = Stream::new(first, (middle.x, middle.z), usize::MAX, frozen, full);
        self.touch(stream.bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
        self.rivers.push(stream);
        self.riversides.push((first, last));
        true
    }

    pub(super) fn stream_near(&self, first: usize, last: usize, reach: f32) -> bool {
        (first..=last).step_by(2).any(|index| {
            let sample = self.samples[index];
            self.fords
                .iter()
                .chain(&self.rivers)
                .any(|stream| stream.hit(sample.x, sample.z, reach).is_some())
        })
    }

    pub(super) fn track_bridging(&mut self, index: usize) {
        if self.bridging.is_none() {
            self.lift_over_stream(index);
        }
        let sample = self.samples[index];
        let over = self
            .fords
            .iter()
            .chain(&self.rivers)
            .filter(|stream| stream.index.abs_diff(index) > BRIDGE_OWN)
            .filter_map(|stream| stream.hit(sample.x, sample.z, STREAM_LEVEE))
            .find(|hit| sample.y - hit.point.surface >= BRIDGE_CLEAR);
        let free = !sample.deck && !sample.tunnel && !sample.gap;
        match (over.filter(|_| free), self.bridging) {
            (Some(hit), None) => {
                self.bridging = Some(Bridging {
                    first: index,
                    last: index,
                    surface: hit.point.surface,
                    width: hit.point.width,
                    road: sample.y,
                    closest: (hit.distance, index),
                });
            }
            (Some(hit), Some(span)) => {
                self.bridging = Some(Bridging {
                    last: index,
                    surface: span.surface.max(hit.point.surface),
                    width: span.width.max(hit.point.width),
                    road: span.road.min(sample.y),
                    closest: if hit.distance < span.closest.0 {
                        (hit.distance, index)
                    } else {
                        span.closest
                    },
                    ..span
                });
            }
            (None, Some(span)) => {
                self.bridging = None;
                self.bridge_stream(span);
            }
            (None, None) => {}
        }
    }

    fn lift_over_stream(&mut self, index: usize) {
        let sample = self.samples[index];
        let Some((number, hit)) = self
            .fords
            .iter()
            .chain(&self.rivers)
            .enumerate()
            .filter(|(_, stream)| stream.index.abs_diff(index) > BRIDGE_OWN)
            .filter_map(|(number, stream)| {
                stream
                    .hit(sample.x, sample.z, STREAM_LEVEE + BRIDGE_LOOKAHEAD)
                    .map(|hit| (number, hit))
            })
            .find(|(_, hit)| sample.y - hit.point.surface < BRIDGE_CLEAR)
        else {
            return;
        };
        if hit.point.surface - hit.point.depth > sample.y + CULVERT_MIN {
            return;
        }
        let rise = hit.point.surface + BRIDGE_CLEAR + HUMP_DECK - sample.y;
        if rise > BRIDGE_LIFT_MAX {
            self.wade(number, hit.segment, index);
            return;
        }
        let center = Self::distance(index) + hit.distance;
        let width = HUMP_WIDTH + hit.point.width;
        if self
            .bumps
            .iter()
            .any(|bump| (bump.center - center).abs() < width * 2.0)
        {
            return;
        }
        let reach = (width * BRIDGE_RAMP_REACH / SAMPLE).ceil() as usize;
        let first = index.saturating_sub(reach);
        if (first..=index).any(|near| {
            let sample = self.samples[near];
            sample.deck || sample.tunnel || sample.gap || sample.smooth
        }) {
            self.cut_short(number, hit.segment);
            return;
        }
        self.bumps.push(Bump {
            center,
            height: rise.max(HUMP_RISE),
            width,
            flat: hit.point.width,
            tail: 1.0,
        });
        for near in first..=index {
            self.samples[near].y = self.elevation(Self::distance(near));
        }
        self.touch_samples(first, index + 1, ROAD_REACH);
        self.level_lakes(first);
        self.unford(first);
    }

    fn wade(&mut self, number: usize, segment: usize, index: usize) {
        let level = self.samples[index].y + FORD_WATER;
        let fords = self.fords.len();
        let stream = if number < fords {
            &mut self.fords[number]
        } else {
            &mut self.rivers[number - fords]
        };
        if stream.wades.len() >= WADES_MAX
            || (stream.crossing != usize::MAX
                && stream.crossing > segment
                && stream.path[stream.crossing].surface > level)
        {
            self.cut_short(number, segment);
            return;
        }
        for point in &mut stream.path[segment..] {
            point.surface = point.surface.min(level);
        }
        let ford = stream.path[(segment + 1).min(stream.path.len() - 1)];
        stream.wades.push((ford.x, ford.z));
        stream.falls = Stream::falls_of(&stream.path);
        let bounds = stream.bounds;
        self.touch(bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
        let last = (index + FORD_SMOOTH * 2).min(self.samples.len() - 1);
        for sample in &mut self.samples[index.saturating_sub(FORD_SMOOTH)..=last] {
            sample.smooth = true;
        }
        let note = PaceNote {
            start: index.saturating_sub(8),
            end: index,
            kind: NoteKind::Ford,
            long: false,
            tightens: false,
            into: false,
        };
        let position = self
            .notes
            .partition_point(|existing| existing.start <= note.start);
        self.notes.insert(position, note);
    }

    fn cut_short(&mut self, number: usize, segment: usize) {
        let fords = self.fords.len();
        let stream = if number < fords {
            &self.fords[number]
        } else {
            &self.rivers[number - fords]
        };
        let keep = segment.saturating_sub(CUT_BACK);
        let own = if stream.crossing == usize::MAX {
            0
        } else {
            stream.crossing + 3
        };
        if keep <= own.max(STREAM_MIN_UP) {
            return;
        }
        let old = stream.bounds;
        let mut path = stream.path[..keep].to_vec();
        let mouth = STREAM_MOUTH.min(path.len());
        let length = path.len();
        for remaining in 0..mouth {
            let point = &mut path[length - 1 - remaining];
            let taper = STREAM_SOURCE + (1.0 - STREAM_SOURCE) * remaining as f32 / mouth as f32;
            point.width *= taper;
            point.depth *= taper;
        }
        let mut shorter = Stream::new(
            stream.index,
            stream.anchor,
            stream.crossing,
            stream.frozen,
            path,
        );
        shorter.wades = stream.wades.clone();
        if number < fords {
            self.fords[number] = shorter;
        } else {
            self.rivers[number - fords] = shorter;
        }
        self.touch(old, STREAM_LEVEE + STREAM_BANK + 10.0);
    }

    fn bridge_stream(&mut self, span: Bridging) {
        let (first, last) = (span.first.saturating_sub(1), span.last + 1);
        if last >= self.samples.len()
            || last - first > BRIDGE_LONGEST
            || (first..=last).any(|index| {
                let sample = self.samples[index];
                sample.deck || sample.tunnel || sample.gap
            })
        {
            return;
        }
        let spring = span.surface + HUMP_SPRING;
        let crown = span.road - HUMP_DECK;
        if crown < spring + BRIDGE_ARCH {
            return;
        }
        for index in first..=last {
            self.samples[index].deck = true;
            self.mark_structure(index);
        }
        let note = PaceNote {
            start: first.saturating_sub(8),
            end: first,
            kind: NoteKind::Bridge,
            long: false,
            tightens: false,
            into: false,
        };
        let position = self
            .notes
            .partition_point(|existing| existing.start <= note.start);
        self.notes.insert(position, note);
        let middle = self.samples[span.closest.1];
        self.humpbacks.push(Humpback {
            first,
            last,
            x: middle.x,
            z: middle.z,
            forward: middle.forward(),
            span: span.width + HUMP_ABUTMENT,
            spring,
            crown,
        });
    }

    pub(super) fn add_humpback(&mut self, center: usize) -> bool {
        let frozen = self.ground_at(center) == crate::art::Ground::Snow;
        let road = self.samples[center].y;
        let level = road - HUMP_RISE - HUMP_CLEAR;
        let number = self.fords.len() + self.rivers.len() + 0x400;
        let Some(stream) = self.build_stream(center, number, frozen, level, false) else {
            return false;
        };
        let crossing = stream.path[stream.crossing];
        let half = crossing.width + HUMP_ABUTMENT;
        let reach = ((half + STREAM_LEVEE) / SAMPLE).ceil() as usize;
        let (first, last) = (center.saturating_sub(reach), center + reach);
        if last >= self.samples.len()
            || (first..=last).any(|index| {
                let sample = self.samples[index];
                sample.deck || sample.tunnel || sample.gap
            })
        {
            return false;
        }
        self.touch(stream.bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
        self.add_pond(
            &stream,
            crate::rng::hash(self.seed ^ 0x90d, center as u64, 0),
        );
        self.rivers.push(stream);
        for index in first..=last {
            self.samples[index].deck = true;
            self.mark_structure(index);
        }
        let sample = self.samples[center];
        self.humpbacks.push(Humpback {
            first,
            last,
            x: sample.x,
            z: sample.z,
            forward: sample.forward(),
            span: half,
            spring: level + HUMP_SPRING,
            crown: road - HUMP_DECK,
        });
        true
    }

    pub(super) fn add_ravine_river(&mut self, ravine: &Ravine, frozen: bool, key: u64) {
        let floor = ravine.road_y - ravine.depth;
        let width = (ravine.half_bed * 0.6).max(2.0);
        let room = (ravine.half_bed - width - 0.5).max(0.0);
        let wave =
            MEANDER_WAVE.0 + (MEANDER_WAVE.1 - MEANDER_WAVE.0) * crate::rng::hash_float(key, 5, 0);
        let offset = crate::rng::hash_float(key, 6, 0) * std::f32::consts::TAU;
        let flow = if crate::rng::hash_float(key, 7, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let (lx, lz) = ravine.line;
        let mut path: Vec<StreamPoint> = (-RAVINE_RIVER_REACH..=RAVINE_RIVER_REACH)
            .map(|step| {
                let along = step as f32 * RAVINE_RIVER_STEP * flow;
                let sway = room * (std::f32::consts::TAU * along / wave + offset).sin();
                let x = ravine.x + lx * along + lz * sway;
                let z = ravine.z + lz * along - lx * sway;
                let fall =
                    (step + RAVINE_RIVER_REACH) as f32 * RAVINE_RIVER_STEP * RAVINE_RIVER_FALL;
                StreamPoint {
                    surface: floor.min(self.terrain_raw(x, z).height) - RAVINE_RIVER_SINK - fall,
                    depth: STREAM_DEPTH.0,
                    ..StreamPoint::at(x, z, width)
                }
            })
            .collect();
        for index in 1..path.len() {
            path[index].surface = path[index].surface.min(path[index - 1].surface);
        }
        Self::finish_stream(&mut path, width, STREAM_DEPTH.0, usize::MAX);
        let stream = Stream::new(ravine.index, (ravine.x, ravine.z), usize::MAX, frozen, path);
        self.touch(stream.bounds, STREAM_LEVEE + STREAM_BANK + 10.0);
        self.rivers.push(stream);
    }

    #[allow(clippy::too_many_arguments)]
    fn trace_stream(
        &self,
        center: usize,
        from: (f32, f32),
        heading: f32,
        uphill: bool,
        key: u64,
        start_surface: f32,
    ) -> (Vec<TracePoint>, bool) {
        let raw = |x: f32, z: f32| self.terrain(x, z).height;
        let pick = |salt: u64, (low, high): (f32, f32)| {
            low + (high - low) * crate::rng::hash_float(key, salt + u64::from(uphill) * 8, 0)
        };
        let wave = pick(1, MEANDER_WAVE);
        let swing = pick(2, MEANDER_SWING);
        let offset = pick(3, (0.0, std::f32::consts::TAU));
        let pull = if uphill { 1.0 } else { -1.0 };
        let (mut x, mut z) = from;
        let mut valley = heading;
        let mut surface = start_surface;
        let mut points = Vec::new();
        let mut blocked = false;
        for step in 1..=STREAM_STEPS {
            let travelled = step as f32 * STREAM_STEP;
            if travelled > STREAM_RUN_OUT {
                let gx = raw(x + 2.0, z) - raw(x - 2.0, z);
                let gz = raw(x, z + 2.0) - raw(x, z - 2.0);
                let slope = gx.hypot(gz) / 4.0;
                if slope > 0.005 {
                    let downhill = (gx * pull).atan2(gz * pull);
                    let turn = wrap_angle(downhill - valley).clamp(-STREAM_STEER, STREAM_STEER);
                    valley += turn * (slope * 10.0).min(1.0);
                    valley =
                        heading + wrap_angle(valley - heading).clamp(-STREAM_VEER, STREAM_VEER);
                }
            }
            let ease = smooth((travelled - STREAM_RUN_OUT) / MEANDER_EASE);
            let direction =
                valley + swing * ease * (std::f32::consts::TAU * travelled / wave + offset).sin();
            x += direction.sin() * STREAM_STEP;
            z += direction.cos() * STREAM_STEP;
            let terrain = self.terrain(x, z);
            if travelled > STREAM_RUN_OUT
                && (self
                    .fords
                    .iter()
                    .chain(&self.rivers)
                    .any(|other| other.hit(x, z, 0.0).is_some())
                    || self.near_piece(x, z, STREAM_WIDTH.1 + STREAM_LEVEE))
            {
                break;
            }
            let clear = STREAM_KEEP + STREAM_WIDTH.1;
            let settled = travelled > STREAM_RUN_OUT + MEANDER_EASE;
            if terrain.road.is_some_and(|road| {
                let gap = road.distance - self.shoulder(road.index);
                gap < clear && (settled || road.index.abs_diff(center) > STREAM_OWN_ROAD)
            }) {
                break;
            }
            let ground = terrain.height - STREAM_SINK;
            let point = |x: f32, z: f32, surface: f32, plunge: bool| TracePoint {
                x,
                z,
                surface,
                ground,
                plunge,
            };
            if uphill && travelled <= STREAM_POOL {
                points.push(point(x, z, surface, false));
                continue;
            }
            if uphill && ground < surface - STREAM_DIP {
                break;
            }
            let step = if uphill {
                (ground - surface).max(0.0)
            } else {
                (surface - ground).max(0.0)
            };
            let (back_x, back_z) = (
                x - direction.sin() * FALL_RUN,
                z - direction.cos() * FALL_RUN,
            );
            if step < RIFFLE {
                surface = if uphill {
                    surface.max(ground)
                } else {
                    surface.min(ground)
                };
            } else if step > FALL_MIN {
                let drop = if uphill { step.min(FALL_MAX) } else { step };
                if uphill {
                    points.push(point(back_x, back_z, surface, true));
                    surface += drop;
                } else {
                    points.push(point(back_x, back_z, surface, false));
                    surface -= drop;
                }
                if ground - surface > STREAM_CUT {
                    blocked = true;
                    break;
                }
                points.push(point(x, z, surface, !uphill));
                continue;
            }
            if ground - surface > STREAM_CUT {
                blocked = true;
                break;
            }
            points.push(point(x, z, surface, false));
        }
        if uphill {
            let count = points.len();
            let first = count.saturating_sub(STREAM_SPRING);
            for (offset, point) in points[first..].iter_mut().enumerate() {
                let rise =
                    (first + offset + STREAM_SPRING + 1 - count) as f32 / STREAM_SPRING as f32;
                point.surface += (point.ground.max(point.surface) - point.surface) * rise;
            }
            for index in 1..count {
                points[index].surface = points[index].surface.max(points[index - 1].surface);
            }
        }
        (points, blocked)
    }

    fn build_stream(
        &self,
        center: usize,
        number: usize,
        frozen: bool,
        level: f32,
        slab: bool,
    ) -> Option<Stream> {
        let sample = self.samples[center];
        let (rx, rz) = sample.right();
        let raw = |x: f32, z: f32| self.terrain_raw(x, z).height;
        let probe = |sign: f32| raw(sample.x + rx * 30.0 * sign, sample.z + rz * 30.0 * sign);
        let preferred = if probe(1.0) > probe(-1.0) { 1.0 } else { -1.0 };
        [preferred, -preferred]
            .into_iter()
            .find_map(|up_sign| self.stream_across(center, number, frozen, up_sign, level, slab))
    }

    fn stream_across(
        &self,
        center: usize,
        number: usize,
        frozen: bool,
        up_sign: f32,
        level: f32,
        slab: bool,
    ) -> Option<Stream> {
        let sample = self.samples[center];
        let key = crate::rng::hash(self.seed ^ 0x57e4, number as u64, 0);
        let (rx, rz) = sample.right();
        let width =
            STREAM_WIDTH.0 + (STREAM_WIDTH.1 - STREAM_WIDTH.0) * crate::rng::hash_float(key, 0, 0);
        let depth =
            STREAM_DEPTH.0 + (STREAM_DEPTH.1 - STREAM_DEPTH.0) * crate::rng::hash_float(key, 0, 1);
        let edge = self.half_width(center) + STRUCTURE_KERB + FORD_APRON;
        let (fx, fz) = (-rx * up_sign, -rz * up_sign);
        let flow = fx.atan2(fz);
        let at = |reach: f32| (sample.x + fx * reach, sample.z + fz * reach);
        let ford = |reach: f32, surface: f32, shallow: f32, rush: f32| {
            let (x, z) = at(reach);
            StreamPoint {
                surface,
                depth: if slab { shallow } else { depth },
                rush: if slab { rush } else { 0.0 },
                ..StreamPoint::at(x, z, width)
            }
        };
        let (upstream, _) = self.trace_stream(
            center,
            at(-edge),
            flow + std::f32::consts::PI,
            true,
            key,
            level,
        );
        let (downstream, blocked) = self.trace_stream(center, at(edge), flow, false, key, level);
        if upstream.len() < STREAM_MIN_UP || downstream.len() < STREAM_MIN_DOWN {
            return None;
        }
        let reach = |point: &TracePoint| StreamPoint {
            surface: point.surface,
            depth: if point.plunge { depth * PLUNGE } else { depth },
            ..StreamPoint::at(point.x, point.z, width)
        };
        let mut path: Vec<StreamPoint> = upstream.iter().rev().map(reach).collect();
        let source = path.len();
        path.push(ford(-edge, level, FORD_WATER, 0.0));
        let crossing = path.len();
        path.push(ford(0.0, level, FORD_WATER, 0.5));
        path.push(ford(edge, level, FORD_WATER, 0.7));
        path.extend(downstream.iter().map(reach));
        for (index, point) in path.iter_mut().enumerate().take(source) {
            let toward_source = 1.0 - index as f32 / source.max(1) as f32;
            let taper = 1.0 - (1.0 - STREAM_SOURCE) * smooth((toward_source - 0.4) / 0.6);
            point.width *= taper;
            point.depth *= taper;
        }
        let length = path.len();
        let pond = if blocked {
            self.pond_site(&path[length - 2..], key)
        } else {
            None
        };
        let mouth = if pond.is_some() {
            0
        } else {
            length.saturating_sub(crossing + 3).min(STREAM_MOUTH)
        };
        for remaining in 0..mouth {
            let point = &mut path[length - 1 - remaining];
            let taper = STREAM_SOURCE + (1.0 - STREAM_SOURCE) * remaining as f32 / mouth as f32;
            point.width *= taper;
            point.depth *= taper;
        }
        Self::finish_stream(&mut path, width, depth, crossing);
        let mut stream = Stream::new(center, (sample.x, sample.z), crossing, frozen, path);
        stream.pond = pond;
        Some(stream)
    }

    fn pond_site(&self, end: &[StreamPoint], key: u64) -> Option<Pond> {
        let (before, last) = (end[0], end[1]);
        let (dx, dz) = (last.x - before.x, last.z - before.z);
        let length = dx.hypot(dz).max(1e-3);
        let (fx, fz) = (dx / length, dz / length);
        let radius =
            POND_RADIUS.0 + (POND_RADIUS.1 - POND_RADIUS.0) * crate::rng::hash_float(key, 9, 0);
        let (x, z) = (last.x + fx * radius * 0.6, last.z + fz * radius * 0.6);
        let clear = self
            .terrain_raw(x, z)
            .road
            .is_none_or(|road| road.distance > self.shoulder(road.index) + radius + POND_CLEARANCE);
        let level = last.surface;
        let held = (0..POND_PROBES).all(|probe| {
            let angle = probe as f32 / POND_PROBES as f32 * std::f32::consts::TAU;
            let reach = radius * (1.0 + POND_STRETCH) + POND_RIM;
            let ground = self
                .terrain(x + angle.sin() * reach, z + angle.cos() * reach)
                .height;
            ground > level - POND_SPILL
        });
        let alone = self.lakes.iter().all(|lake| {
            lake.hit(x, z, radius * 2.0 + LAKE_LEVEE + LAKE_BANK + LAKE_RAGGED)
                .is_none()
        });
        (clear && held && alone).then_some(Pond {
            x,
            z,
            forward: (fx, fz),
            radius,
            level: last.surface,
        })
    }

    fn add_pond(&mut self, stream: &Stream, key: u64) {
        let Some(pond) = stream.pond else {
            return;
        };
        let stretch = pond.radius * POND_STRETCH;
        let (fx, fz) = pond.forward;
        let path = vec![
            StreamPoint::at(pond.x - fx * stretch, pond.z - fz * stretch, pond.radius),
            StreamPoint::at(pond.x + fx * stretch, pond.z + fz * stretch, pond.radius),
        ];
        self.add_lake(Lake::new(
            path,
            pond.level,
            stream.frozen,
            (0, 0),
            stream.index,
            key,
        ));
    }

    fn finish_stream(path: &mut [StreamPoint], width: f32, depth: f32, crossing: usize) {
        let count = path.len();
        if count < 2 {
            return;
        }
        let heading = |from: usize, to: usize| {
            let (a, b) = (path[from], path[to]);
            (b.x - a.x).atan2(b.z - a.z)
        };
        let ford =
            |index: usize| crossing != usize::MAX && (crossing - 1..=crossing + 2).contains(&index);
        let bends: Vec<f32> = (0..count)
            .map(|index| {
                if index == 0 || index + 1 == count || ford(index) {
                    return 0.0;
                }
                let turn = wrap_angle(heading(index, index + 1) - heading(index - 1, index));
                let span = (path[index + 1].x - path[index - 1].x)
                    .hypot(path[index + 1].z - path[index - 1].z);
                (turn / (span * 0.5).max(0.5) * BEND_RADIUS).clamp(-1.0, 1.0)
            })
            .collect();
        for index in 0..count {
            if ford(index) {
                continue;
            }
            let near = |offset: isize| {
                bends[(index as isize + offset).clamp(0, count as isize - 1) as usize]
            };
            let bend = (near(-1) + near(0) * 2.0 + near(1)) * 0.25;
            let point = &mut path[index];
            point.bend = bend;
            point.width *= 1.0 + BEND_WIDEN * bend.abs();
            point.depth *= 1.0 + BEND_DEEPEN * bend.abs();
        }
        for index in 0..count {
            if ford(index) {
                continue;
            }
            let before = path[index.saturating_sub(1)];
            let after = path[(index + 1).min(count - 1)];
            let run = (after.x - before.x).hypot(after.z - before.z).max(0.1);
            let slope = (before.surface - after.surface) / run;
            path[index].rush = smooth((slope - RAPIDS.0) / RAPIDS.1);
        }
        let speed = |point: &StreamPoint, slope: f32| {
            let flow = width * depth / (point.width * point.depth * 0.6).max(0.05);
            flow.clamp(SPEED_RANGE.0, SPEED_RANGE.1) * (1.0 + slope.max(0.0) * SPEED_SLOPE)
        };
        let mut phase = 0.0;
        path[0].phase = 0.0;
        for index in 1..count {
            let (a, b) = (path[index - 1], path[index]);
            let run = (b.x - a.x).hypot(b.z - a.z);
            let slope = (a.surface - b.surface) / run.max(0.1);
            let pace = (speed(&a, slope) + speed(&b, slope)) * 0.5;
            phase += run / pace;
            path[index].phase = phase;
        }
    }
}
