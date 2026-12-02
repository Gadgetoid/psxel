use super::*;

const FOREST_SCALE: f32 = 260.0;
const FOREST_DETAIL: f32 = 70.0;
const FOREST_EDGE: f32 = 0.38;
const FOREST_SOFT: f32 = 0.1;
const FOREST_SETBACK: f32 = 3.0;
const FOREST_WOBBLE: f32 = 6.0;
const FOREST_RAMP: f32 = 1.5;
const FOREST_CHARACTER: f32 = 0.35;
const FOREST_LOW: f32 = 18.0;
const FOREST_HIGH: f32 = 34.0;
const FOREST_LUMP: f32 = 11.0;
const FOREST_SCAN: f32 = 14.0;
const FOREST_SOLID: f32 = 0.5;
const FOREST_STEP: f32 = 0.12;
pub const FOREST_DEPTH: f32 = 30.0;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Track {
    pub fn forest_cover(&self, x: f32, z: f32, road: Option<RoadPoint>) -> f32 {
        let Some(road) = road else {
            return 0.0;
        };
        let index = road.index;
        if index < WALL_START || index + 2 >= self.samples.len() {
            return 0.0;
        }
        let (a, b, t) = self.biomes.at(Self::distance(index));
        let jungle = |biome: usize| {
            f32::from(crate::biome::BIOMES[biome].ground == crate::art::Ground::Jungle)
        };
        let jungle = jungle(a) * (1.0 - t) + jungle(b) * t;
        if jungle <= 0.0 {
            return 0.0;
        }
        let near_structure =
            (index.saturating_sub(2)..=index + 2).any(|near| self.is_structure(near));
        if near_structure {
            return 0.0;
        }
        let character = self.character(index);
        let rugged = character.cutting
            + character.ledge.abs()
            + character.valley.abs()
            + character.ridge
            + character.gorge;
        let open = 1.0 - smooth(rugged / FOREST_CHARACTER);
        let patch = value_noise_2d(self.seed ^ 0xf0e5, x / FOREST_SCALE, z / FOREST_SCALE) * 0.8
            + value_noise_2d(self.seed ^ 0xf0e7, x / FOREST_DETAIL, z / FOREST_DETAIL) * 0.2;
        let patch = smooth((patch - FOREST_EDGE) / FOREST_SOFT);
        let along = Self::distance(index) + road.t * SAMPLE;
        let side_key = if road.lateral < 0.0 { 0xf0e8 } else { 0xf0e9 };
        let wobble = value_noise(self.seed ^ side_key, along / 23.0) * FOREST_WOBBLE
            + value_noise(self.seed ^ side_key ^ 0x55, along / 7.0) * FOREST_WOBBLE * 0.35;
        let edge = self.shoulder(index) + FOREST_SETBACK + wobble;
        let clear = smooth((road.distance - edge) / FOREST_RAMP);
        if clear <= 0.0 || self.riverbed(x, z) {
            return 0.0;
        }
        jungle * open * patch * clear
    }

    pub fn canopy(&self, x: f32, z: f32, cover: f32) -> f32 {
        let rise = smooth((cover - FOREST_SOLID + FOREST_STEP * 0.5) / FOREST_STEP);
        rise * self.forest_height(x, z)
    }

    pub fn forest_height(&self, x: f32, z: f32) -> f32 {
        let lump = value_noise_2d(self.seed ^ 0xf0ea, x / FOREST_LUMP, z / FOREST_LUMP);
        FOREST_LOW + (FOREST_HIGH - FOREST_LOW) * lump
    }

    fn cover_beside(&self, index: usize, lateral: f32) -> f32 {
        let (x, z) = self.sample(index).offset(lateral);
        let road = RoadPoint {
            index,
            t: 0.0,
            along: 0.0,
            lateral,
            distance: lateral.abs(),
            overshoot: 0.0,
        };
        self.forest_cover(x, z, Some(road))
    }

    pub fn treeline(&self, index: usize, side: f32) -> Option<f32> {
        let key = (index, side > 0.0);
        if let Some(edge) = self.treeline_edges.borrow().get(&key) {
            return *edge;
        }
        let first = self.shoulder(index.min(self.samples.len().saturating_sub(1)));
        let edge = (0..=FOREST_SCAN as usize)
            .map(|step| first + step as f32)
            .find(|&lateral| self.cover_beside(index, side * lateral) > FOREST_SOLID)
            .map(|lateral| side * lateral);
        self.treeline_edges.borrow_mut().insert(key, edge);
        edge
    }

    pub fn in_forest(&self, index: usize, lateral: f32) -> bool {
        self.cover_beside(index, lateral) > FOREST_SOLID
    }

    pub fn treeline_depth(&self, _index: usize, _side: f32) -> f32 {
        FOREST_DEPTH
    }
}
