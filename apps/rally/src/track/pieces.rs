use super::*;

const PIECE_SPACING: usize = 90;
const VILLAGE_CHANCE: f32 = 0.35;
const TEMPLE_CHANCE: f32 = 0.5;
const HOODOO_CHANCE: f32 = 0.45;
const HOUSE_SETBACK: f32 = 4.0;
const HOUSE_WIDTH: (f32, f32) = (5.0, 8.0);
const HOUSE_DEPTH: (f32, f32) = (4.5, 6.5);
const HOUSE_GAP: (f32, f32) = (1.5, 6.0);
const HOUSE_FLAT: f32 = 1.8;
const YARD_CHANCE: f32 = 0.35;
const YARD_SIZE: (f32, f32) = (3.0, 5.5);
const YARD_SETBACK: f32 = 3.0;
const TEMPLE_SETBACK: (f32, f32) = (14.0, 22.0);
const TEMPLE_SIZE: (f32, f32) = (14.0, 22.0);
const HOODOO_SETBACK: (f32, f32) = (12.0, 40.0);
const HOODOO_COUNT: (usize, usize) = (3, 7);
const PAD_BLEND: f32 = 3.0;
const PAD_CLEAR: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceKind {
    House { storeys: u8 },
    Temple { tiers: u8 },
    Hoodoo { height: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: PieceKind,
    pub index: usize,
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub heading: f32,
    pub width: f32,
    pub depth: f32,
    pub yard: f32,
    pub key: u64,
}

impl Piece {
    pub fn extent(&self) -> (f32, f32) {
        (self.width + self.yard * 2.0, self.depth + self.yard * 2.0)
    }

    fn local(&self, x: f32, z: f32) -> (f32, f32) {
        let (fx, fz) = (self.heading.sin(), self.heading.cos());
        let (dx, dz) = (x - self.x, z - self.z);
        (dx * fz - dz * fx, dx * fx + dz * fz)
    }

    fn footprint(&self, x: f32, z: f32, margin: f32) -> Option<f32> {
        let (across, along) = self.local(x, z);
        let (width, depth) = self.extent();
        let beyond = (across.abs() - width * 0.5).max(along.abs() - depth * 0.5);
        (beyond < margin).then_some(beyond)
    }
}

impl Track {
    pub(super) fn level_pieces(&self, terrain: &mut Terrain, x: f32, z: f32) {
        for piece in self.pieces.iter().filter(|piece| piece.flattens()) {
            if let Some(beyond) = piece.footprint(x, z, PAD_BLEND) {
                let weight = 1.0 - smooth(beyond / PAD_BLEND);
                terrain.height += (piece.y - terrain.height) * weight;
            }
        }
    }

    pub fn near_piece(&self, x: f32, z: f32, margin: f32) -> bool {
        self.pieces
            .iter()
            .any(|piece| piece.footprint(x, z, margin).is_some())
    }

    pub(super) fn piece_obstacle(&self, index: usize, side: f32) -> Option<Obstacle> {
        let sample = self.sample(index);
        self.pieces
            .iter()
            .filter(|piece| matches!(piece.kind, PieceKind::House { .. }))
            .filter(|piece| piece.index.abs_diff(index) < 4)
            .find_map(|piece| {
                let (rx, rz) = sample.right();
                let lateral = (piece.x - sample.x) * rx + (piece.z - sample.z) * rz;
                if lateral * side <= 0.0 {
                    return None;
                }
                let (fx, fz) = sample.forward();
                let along = (piece.x - sample.x) * fx + (piece.z - sample.z) * fz;
                let (width, depth) = piece.extent();
                if along.abs() > width * 0.5 + SAMPLE * 0.5 {
                    return None;
                }
                Some(Obstacle {
                    lateral: side * (lateral.abs() - depth * 0.5),
                    height: 6.0,
                    thickness: depth,
                    barrier: false,
                    trees: false,
                    rock: true,
                    hedge: false,
                })
            })
    }

    pub(super) fn try_pieces(&mut self, first: usize, last: usize) {
        if first < 120
            || self
                .pieces
                .last()
                .is_some_and(|piece| piece.index + PIECE_SPACING > first)
        {
            return;
        }
        let key = crate::rng::hash(self.seed ^ 0x9ece, first as u64, 0);
        let roll = crate::rng::hash_float(key, 0, 0);
        let pieces = match self.ground_at((first + last) / 2) {
            crate::art::Ground::Grass | crate::art::Ground::Wheat | crate::art::Ground::Leaves
                if roll < VILLAGE_CHANCE =>
            {
                self.village(first, last, key)
            }
            crate::art::Ground::Jungle if roll < TEMPLE_CHANCE => {
                self.temple(first, last, key).into_iter().collect()
            }
            crate::art::Ground::Earth if roll < HOODOO_CHANCE => self.hoodoos(first, last, key),
            _ => Vec::new(),
        };
        if pieces.is_empty() {
            return;
        }
        for piece in &pieces {
            let (width, depth) = piece.extent();
            let reach = width.max(depth) + PAD_BLEND + 10.0;
            self.touch((piece.x, piece.z, piece.x, piece.z), reach);
        }
        self.pieces.extend(pieces);
    }

    fn clear_ground(&self, x: f32, z: f32, radius: f32) -> bool {
        !self.riverbed(x, z)
            && !self.in_lake_area(x, z, radius)
            && self.structure_at(x, z, radius).is_none()
            && !self.tunnel_hill(x, z)
            && self
                .ravines
                .iter()
                .all(|ravine| Self::ravine_profile(ravine, x, z).is_none())
            && self
                .dams
                .iter()
                .all(|dam| self.dam_profile(dam, x, z).is_none())
            && !self.near_piece(x, z, radius)
    }

    fn in_lake_area(&self, x: f32, z: f32, radius: f32) -> bool {
        self.lakes
            .iter()
            .any(|lake| lake.hit(x, z, radius + LAKE_LEVEE).is_some())
    }

    fn village(&self, first: usize, last: usize, key: u64) -> Vec<Piece> {
        let pick = |salt: u64, range: (f32, f32)| {
            range.0 + (range.1 - range.0) * crate::rng::hash_float(key, salt, 1)
        };
        let both = crate::rng::hash_float(key, 1, 0) < 0.5;
        let first_side = if crate::rng::hash_float(key, 2, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let sides: Vec<f32> = if both {
            vec![-1.0, 1.0]
        } else {
            vec![first_side]
        };
        let mut houses = Vec::new();
        for side in sides {
            let mut along = SAMPLE * 2.0;
            let length = (last - first) as f32 * SAMPLE - SAMPLE * 2.0;
            let mut number = 0u64;
            while along < length {
                let salt = 10 + number * 4 + u64::from(side > 0.0) * 1000;
                number += 1;
                let width = pick(salt, HOUSE_WIDTH);
                let depth = pick(salt + 1, HOUSE_DEPTH);
                let yard = if crate::rng::hash_float(key, salt + 4, 0) < YARD_CHANCE {
                    pick(salt + 5, YARD_SIZE)
                } else {
                    0.0
                };
                let span = width + yard * 2.0;
                let centre = along + span * 0.5;
                along += span + pick(salt + 2, HOUSE_GAP);
                if centre + span * 0.5 > length {
                    break;
                }
                let index = first + (centre / SAMPLE) as usize;
                let sample = self.samples[index];
                let set_back = if yard > 0.0 {
                    YARD_SETBACK
                } else {
                    HOUSE_SETBACK
                };
                let reach = self.shoulder(index) + set_back + yard + depth * 0.5;
                let (x, z) = sample.offset(side * reach);
                let y = sample.y + self.side_height(index, side * self.half_width(index)) + 0.1;
                let natural = self.terrain_raw(x, z).height;
                if (natural - y).abs() > HOUSE_FLAT || !self.clear_ground(x, z, span) {
                    continue;
                }
                let heading = sample.heading
                    + if side > 0.0 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        -std::f32::consts::FRAC_PI_2
                    };
                houses.push(Piece {
                    kind: PieceKind::House {
                        storeys: 1 + u8::from(crate::rng::hash_float(key, salt + 3, 0) < 0.3),
                    },
                    index,
                    x,
                    z,
                    y,
                    heading,
                    width,
                    depth,
                    yard,
                    key: crate::rng::hash(key, salt, 7),
                });
            }
        }
        if houses.len() < 3 {
            return Vec::new();
        }
        houses
    }

    fn temple(&self, first: usize, last: usize, key: u64) -> Option<Piece> {
        let pick = |salt: u64, range: (f32, f32)| {
            range.0 + (range.1 - range.0) * crate::rng::hash_float(key, salt, 2)
        };
        let index = (first + last) / 2;
        let sample = self.samples[index];
        let side = if crate::rng::hash_float(key, 3, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let size = pick(4, TEMPLE_SIZE);
        let reach = self.shoulder(index) + pick(5, TEMPLE_SETBACK) + size * 0.5;
        let (x, z) = sample.offset(side * reach);
        let y = self.terrain_raw(x, z).height;
        if !self.clear_ground(x, z, size) {
            return None;
        }
        Some(Piece {
            kind: PieceKind::Temple {
                tiers: 3 + (crate::rng::hash_float(key, 6, 0) * 3.0) as u8,
            },
            index,
            x,
            z,
            y,
            heading: sample.heading,
            width: size,
            depth: size,
            yard: 0.0,
            key,
        })
    }

    fn hoodoos(&self, first: usize, last: usize, key: u64) -> Vec<Piece> {
        let pick = |salt: u64, range: (f32, f32)| {
            range.0 + (range.1 - range.0) * crate::rng::hash_float(key, salt, 3)
        };
        let count = HOODOO_COUNT.0
            + (crate::rng::hash_float(key, 7, 0) * (HOODOO_COUNT.1 - HOODOO_COUNT.0) as f32)
                as usize;
        let side = if crate::rng::hash_float(key, 8, 0) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let mut stacks = Vec::new();
        for number in 0..count as u64 {
            let index = first
                + (crate::rng::hash_float(key, 20 + number, 0) * (last - first) as f32) as usize;
            let sample = self.samples[index.min(last)];
            let reach = self.shoulder(index) + pick(30 + number, HOODOO_SETBACK);
            let (x, z) = sample.offset(side * reach);
            let width = pick(40 + number, (2.0, 4.5));
            if !self.clear_ground(x, z, width + 2.0) {
                continue;
            }
            stacks.push(Piece {
                kind: PieceKind::Hoodoo {
                    height: pick(50 + number, (6.0, 16.0)),
                },
                index,
                x,
                z,
                y: self.terrain_raw(x, z).height,
                heading: pick(60 + number, (0.0, std::f32::consts::TAU)),
                width,
                depth: width * pick(70 + number, (0.7, 1.2)),
                yard: 0.0,
                key: crate::rng::hash(key, number, 9),
            });
        }
        stacks
    }

    pub fn piece_clearing(&self, x: f32, z: f32) -> bool {
        self.pieces.iter().any(|piece| {
            matches!(piece.kind, PieceKind::Temple { .. })
                && piece.footprint(x, z, PAD_CLEAR).is_some()
        })
    }
}

impl Piece {
    fn flattens(&self) -> bool {
        !matches!(self.kind, PieceKind::Hoodoo { .. })
    }
}
