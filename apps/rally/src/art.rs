use psxel_vram::{TextureWindow, Vram};

use crate::blend::{Blends, Sources};
use crate::signs::SignKind;
use crate::sprites::{write_faded_translucent, SpriteSheet};
use crate::textures::Image;

macro_rules! sprite {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/sprites/", $name, ".png")).as_slice()
    };
}

macro_rules! faded_family {
    ($sheet:expr, $vram:expr, $($name:literal),+) => {
        vec![$($sheet.add_faded($vram, sprite!($name))),+]
    };
}

macro_rules! family {
    ($sheet:expr, $vram:expr, $fog:expr, $($name:literal),+) => {
        vec![$($sheet.add($vram, sprite!($name), $fog)),+]
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Road {
    Gravel,
    Tarmac,
    Sand,
    Snow,
    Mud,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Wheat,
    Leaves,
    Snow,
    Earth,
    Jungle,
}

pub struct Art {
    pub sheet: SpriteSheet,
    pub broadleaf: Vec<Image>,
    pub autumn: Vec<Image>,
    pub bare: Vec<Image>,
    pub fir: Vec<Image>,
    pub pine: Vec<Image>,
    pub snow_fir: Vec<Image>,
    pub joshua: Vec<Image>,
    pub cactus: Vec<Image>,
    pub bush: Vec<Image>,
    pub scrub: Vec<Image>,
    pub rock: Vec<Image>,
    pub snow_rock: Vec<Image>,
    pub small_rock: Vec<Image>,
    pub gravel: Vec<Image>,
    pub tarmac: Vec<Image>,
    pub sand: Vec<Image>,
    pub snow_road: Vec<Image>,
    pub mud: Vec<Image>,
    pub hay: Vec<Image>,
    pub signs: Vec<Image>,
    pub vines: Vec<Image>,
    pub kapok: Vec<Image>,
    pub rainforest: Vec<Image>,
    pub treeline: Vec<Image>,
    pub grass: Image,
    pub wheat: Image,
    pub leaves: Image,
    pub snow_ground: Image,
    pub earth: Image,
    pub stone_wall: Image,
    pub hedge: Image,
    pub tunnel_wall: Image,
    pub riverbed: Image,
    pub desert_wall: Image,
    pub concrete: Image,
    pub concrete_panels: Image,
    pub metal_blue: Image,
    pub metal_red: Image,
    pub road_single: Image,
    pub verge_dirt: Image,
    pub water: Image,
    pub barrier: Image,
    pub ice: Image,
    pub rock_texture: Image,
    pub jungle_floor: Image,
    pub rockface: Vec<Image>,
    pub bark: Vec<Image>,
    pub foliage: Image,
    pub house_walls: Vec<Image>,
    pub house_roofs: Vec<Image>,
    pub doors: Vec<Image>,
    pub windows: Vec<Image>,
    pub temple_stone: Image,
    pub horizon_forest: Image,
    pub horizon_farmland: Image,
    pub horizon_mesas: Image,
    pub horizon_alpine: Image,
    pub horizon_jungle: Image,
    pub cliff_desert: Vec<Image>,
    pub blends: Blends,
}

impl Art {
    pub fn load(vram: &mut Vram) -> Self {
        let mut sheet = SpriteSheet::default();
        let gravel = faded_family!(
            sheet,
            vram,
            "road_gravel_0",
            "road_gravel_1",
            "road_gravel_2",
            "road_gravel_3"
        );
        let tarmac = faded_family!(
            sheet,
            vram,
            "road_tarmac_0",
            "road_tarmac_1",
            "road_tarmac_2",
            "road_tarmac_3"
        );
        let sand = faded_family!(
            sheet,
            vram,
            "road_sand_0",
            "road_sand_1",
            "road_sand_2",
            "road_sand_3"
        );
        let snow_road = vec![
            sheet.add_faded(vram, sprite!("road_snow_1")),
            crate::blend::bake_between(
                &mut sheet,
                vram,
                sprite!("road_snow_1"),
                sprite!("road_snow_single"),
                0x5e0,
            ),
            sheet.add_faded(vram, sprite!("road_snow_single")),
        ];
        let mud = faded_family!(sheet, vram, "road_mud_0", "road_mud_1");
        let grass = sheet.add_faded(vram, sprite!("ground_grass"));
        let wheat = sheet.add_faded(vram, sprite!("ground_wheat"));
        let leaves = sheet.add_faded(vram, sprite!("ground_leaves"));
        let snow_ground = sheet.add_faded(vram, sprite!("ground_snow"));
        let earth = sheet.add_faded(vram, sprite!("ground_earth"));
        let stone_wall = sheet.add_faded(vram, sprite!("wall_stone"));
        let hedge = sheet.add_faded(vram, sprite!("hedge"));
        let tunnel_wall = sheet.add_faded(vram, sprite!("wall_tunnel"));
        let riverbed = sheet.add_faded(vram, sprite!("ground_riverbed"));
        let desert_wall = sheet.add_faded(vram, sprite!("wall_desert"));
        let concrete = sheet.add_faded(vram, sprite!("wall_concrete"));
        let concrete_panels = sheet.add_faded(vram, sprite!("wall_panels"));
        let metal_blue = sheet.add_faded(vram, sprite!("metal_blue"));
        let metal_red = sheet.add_faded(vram, sprite!("metal_red"));
        let road_single = sheet.add_faded(vram, sprite!("road_single"));
        let verge_dirt = sheet.add_faded(vram, sprite!("verge_dirt"));
        let water = sheet.reserve_faded(WATER_SIZE, WATER_SIZE, WATER_SHADES);
        let (indices, palette) = water_texture();
        vram.write_texture(
            water.texture.page,
            water.u as usize,
            water.v as usize,
            WATER_SIZE,
            &indices,
        );
        write_faded_translucent(vram, water.texture.clut, &palette);
        let barrier = sheet.add_faded(vram, sprite!("barrier"));
        let ice = sheet.add(vram, sprite!("ice"), false);
        let rock_texture = sheet.add_faded(vram, sprite!("rock_texture"));
        let jungle_floor = sheet.add_faded(vram, sprite!("jungle_floor_0"));
        let rockface = faded_family!(sheet, vram, "rockface_0", "jungle_rock_0", "jungle_rock_1");
        let bark = faded_family!(sheet, vram, "bark_0", "bark_1");
        let foliage = sheet.add_faded(vram, sprite!("foliage"));
        let house_walls = faded_family!(sheet, vram, "wall_sandstone", "wall_brick");
        let house_roofs = faded_family!(sheet, vram, "roof_tile", "roof_slate", "roof_moss");
        let doors = family!(sheet, vram, true, "door_0", "door_1");
        let windows = family!(sheet, vram, true, "window_0", "window_1");
        let temple_stone = sheet.add_faded(vram, sprite!("temple_stone_0"));
        let cliff_desert = vec![
            sheet.add_faded(vram, sprite!("cliff_desert_0")),
            sheet.add_faded(vram, sprite!("cliff_desert_1")),
            sheet.add_faded(vram, sprite!("cliff_desert_2")),
            sheet.add_faded(vram, sprite!("cliff_desert_3")),
            sheet.add_faded(vram, sprite!("cliff_desert_plain")),
        ];
        let fir = family!(sheet, vram, true, "fir_0", "fir_1", "fir_2", "fir_3");
        let pine = family!(sheet, vram, true, "pine_0", "pine_1", "pine_2", "pine_3");
        let snow_fir = family!(
            sheet,
            vram,
            true,
            "snow_fir_0",
            "snow_fir_1",
            "snow_fir_2",
            "snow_fir_3"
        );
        let broadleaf = family!(
            sheet,
            vram,
            true,
            "broadleaf_0",
            "broadleaf_1",
            "broadleaf_2",
            "broadleaf_3"
        );
        let autumn = family!(sheet, vram, true, "autumn_0", "autumn_1", "autumn_2");
        let bare = family!(sheet, vram, true, "bare_0", "bare_1", "bare_2", "bare_3");
        let joshua = family!(sheet, vram, true, "joshua_0", "joshua_1", "joshua_2", "joshua_3");
        let hay = family!(sheet, vram, true, "hay_0", "hay_1");
        let rock = family!(sheet, vram, true, "rock_0", "rock_1", "rock_2", "rock_3");
        let snow_rock = family!(
            sheet,
            vram,
            true,
            "snow_rock_0",
            "snow_rock_1",
            "snow_rock_2",
            "snow_rock_3"
        );
        let bush = family!(sheet, vram, true, "bush_0", "bush_1", "bush_2", "bush_3");
        let scrub = family!(sheet, vram, true, "scrub_0", "scrub_1", "scrub_2", "scrub_3");
        let cactus = family!(sheet, vram, true, "cactus_0", "cactus_1", "cactus_2", "cactus_3");
        let small_rock = family!(
            sheet,
            vram,
            true,
            "small_rock_0",
            "small_rock_1",
            "small_rock_2",
            "small_rock_3"
        );
        let signs = family!(
            sheet,
            vram,
            true,
            "sign_bend",
            "sign_double_bend",
            "sign_narrows",
            "sign_narrows_left",
            "sign_narrows_right",
            "sign_hill_down",
            "sign_hill_up",
            "sign_tunnel",
            "sign_cattle",
            "sign_sheep",
            "sign_deer",
            "sign_slippery",
            "sign_rocks",
            "sign_quiet_lane"
        );
        let vines = family!(sheet, vram, true, "vine_0", "vine_1", "vine_2", "vine_3");
        let kapok = family!(sheet, vram, true, "kapok_0", "kapok_1");
        let rainforest = family!(
            sheet,
            vram,
            true,
            "rainforest_0",
            "rainforest_1",
            "rainforest_2",
            "rainforest_3",
            "rainforest_4",
            "rainforest_5",
            "rainforest_6",
            "rainforest_7",
            "rainforest_8",
            "rainforest_9"
        );
        let treeline = vec![
            sheet.add_faded(vram, sprite!("treeline_0")),
            sheet.add_faded(vram, sprite!("treeline_1")),
        ];
        let blends = Blends::new(
            &mut sheet,
            Sources {
                grounds: &[
                    (Ground::Grass, sprite!("ground_grass")),
                    (Ground::Wheat, sprite!("ground_wheat")),
                    (Ground::Leaves, sprite!("ground_leaves")),
                    (Ground::Snow, sprite!("ground_snow")),
                    (Ground::Earth, sprite!("ground_earth")),
                    (Ground::Jungle, sprite!("jungle_floor_0")),
                ],
                roads: &[
                    (Road::Gravel, sprite!("road_gravel_0")),
                    (Road::Tarmac, sprite!("road_tarmac_0")),
                    (Road::Sand, sprite!("road_sand_0")),
                    (Road::Snow, sprite!("road_snow_1")),
                    (Road::Mud, sprite!("road_mud_0")),
                ],
                desert_cliff: sprite!("cliff_desert_0"),
                rock_cliff: sprite!("rock_texture"),
                jungle_cliff: sprite!("rockface_0"),
            },
        );
        let horizon_forest = sheet.add_wide(vram, sprite!("horizon_forest"));
        let horizon_farmland = sheet.add_wide(vram, sprite!("horizon_farmland"));
        let horizon_mesas = sheet.add_wide(vram, sprite!("horizon_mesas"));
        let horizon_alpine = sheet.add_wide(vram, sprite!("horizon_alpine"));
        let horizon_jungle = sheet.add_wide(vram, sprite!("horizon_jungle"));
        Self {
            sheet,
            broadleaf,
            autumn,
            bare,
            fir,
            pine,
            snow_fir,
            joshua,
            cactus,
            bush,
            scrub,
            rock,
            snow_rock,
            small_rock,
            gravel,
            tarmac,
            sand,
            snow_road,
            mud,
            hay,
            signs,
            vines,
            kapok,
            rainforest,
            treeline,
            grass,
            wheat,
            leaves,
            snow_ground,
            earth,
            stone_wall,
            hedge,
            tunnel_wall,
            riverbed,
            desert_wall,
            concrete,
            concrete_panels,
            metal_blue,
            metal_red,
            road_single,
            verge_dirt,
            water,
            barrier,
            ice,
            rock_texture,
            jungle_floor,
            rockface,
            bark,
            foliage,
            house_walls,
            house_roofs,
            doors,
            windows,
            temple_stone,
            horizon_forest,
            horizon_farmland,
            horizon_mesas,
            horizon_alpine,
            horizon_jungle,
            cliff_desert,
            blends,
        }
    }

    pub fn road(&self, road: Road, variant: u64) -> &Image {
        let family = match road {
            Road::Gravel => &self.gravel,
            Road::Tarmac => &self.tarmac,
            Road::Sand => &self.sand,
            Road::Snow => &self.snow_road,
            Road::Mud => &self.mud,
        };
        &family[(variant % family.len() as u64) as usize]
    }

    pub fn sign(&self, kind: SignKind) -> Image {
        self.signs[kind as usize]
    }

    pub fn backdrop(&self, biome: usize) -> Option<Image> {
        match biome {
            0 => Some(self.horizon_forest),
            5 => Some(self.horizon_jungle),
            1 | 4 => Some(self.horizon_farmland),
            2 => Some(self.horizon_mesas),
            3 => Some(self.horizon_alpine),
            _ => None,
        }
    }

    pub fn cliff(&self, ground: Ground, variant: u64) -> Image {
        match ground {
            Ground::Earth => {
                tiled(&self.cliff_desert[(variant % self.cliff_desert.len() as u64) as usize])
            }
            Ground::Jungle => {
                tiled(&self.rockface[(variant % self.rockface.len() as u64) as usize])
            }
            _ => tiled(&self.rock_texture),
        }
    }

    pub fn bridge_wall(&self, ground: Ground) -> Image {
        match ground {
            Ground::Earth => self.desert_wall,
            Ground::Jungle => self.temple_stone,
            Ground::Wheat | Ground::Snow => self.concrete,
            Ground::Grass | Ground::Leaves => self.stone_wall,
        }
    }

    pub fn tunnel_lining(&self, ground: Ground) -> Image {
        match ground {
            Ground::Earth => self.desert_wall,
            Ground::Jungle => self.temple_stone,
            Ground::Wheat | Ground::Snow => self.concrete_panels,
            Ground::Grass | Ground::Leaves => self.tunnel_wall,
        }
    }

    pub fn ground(&self, ground: Ground) -> Option<&Image> {
        match ground {
            Ground::Grass => Some(&self.grass),
            Ground::Wheat => Some(&self.wheat),
            Ground::Leaves => Some(&self.leaves),
            Ground::Snow => Some(&self.snow_ground),
            Ground::Earth => Some(&self.earth),
            Ground::Jungle => Some(&self.jungle_floor),
        }
    }
}

const WATER_SIZE: usize = 64;
const WATER_SHADES: usize = 16;
const WATER_DARK: [f32; 3] = [95.0, 108.0, 118.0];
const WATER_LIGHT: [f32; 3] = [225.0, 232.0, 238.0];

fn water_texture() -> (Vec<u8>, Vec<crate::biome::Rgb>) {
    let tau = std::f32::consts::TAU;
    let size = WATER_SIZE as f32;
    let waves = [
        (2.0, 1.0, 0.7),
        (5.0, 2.0, 2.9),
        (9.0, 1.0, 4.1),
        (13.0, 3.0, 1.3),
    ];
    let mut indices = Vec::with_capacity(WATER_SIZE * WATER_SIZE);
    for y in 0..WATER_SIZE {
        for x in 0..WATER_SIZE {
            let (u, v) = (x as f32 / size * tau, y as f32 / size * tau);
            let swirl = (v + 0.6 * (u * 2.0).sin()).sin() * 0.35;
            let streaks = waves
                .iter()
                .map(|&(across, along, phase)| {
                    (u * across + (v * along + phase + swirl).sin()).sin()
                })
                .sum::<f32>()
                / waves.len() as f32;
            let glint = ((u * 7.0 + v * 3.0).sin() * (v * 5.0 - u * 2.0).sin())
                .max(0.0)
                .powi(4);
            let value = (0.45 + 0.4 * streaks + 0.5 * glint).clamp(0.0, 0.999);
            indices.push((value * WATER_SHADES as f32) as u8);
        }
    }
    let palette = (0..WATER_SHADES)
        .map(|shade| {
            let t = shade as f32 / (WATER_SHADES - 1) as f32;
            [0, 1, 2].map(|c| (WATER_DARK[c] + (WATER_LIGHT[c] - WATER_DARK[c]) * t) as u8)
        })
        .collect();
    (indices, palette)
}

pub fn tiled(image: &Image) -> Image {
    let mut tiled = *image;
    let mask = 0x18;
    tiled.texture.window = Some(TextureWindow {
        mask_x: mask,
        mask_y: mask,
        offset_x: (image.u / 8) & mask,
        offset_y: (image.v / 8) & mask,
    });
    tiled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_art_into_vram() {
        let mut vram = Vram::new();
        let art = Art::load(&mut vram);
        assert_eq!(art.fir.len(), 4);
        assert_eq!(art.sign(SignKind::QuietLane).height, 50);
        assert!(art.horizon_forest.width >= 200);
        let tiled = tiled(&art.grass);
        assert_eq!(
            tiled.texture.window.unwrap().apply(0, 0),
            (art.grass.u, art.grass.v)
        );
        assert_eq!(
            tiled.texture.window.unwrap().apply(200, 130),
            (art.grass.u + 200 % 64, art.grass.v + 130 % 64)
        );
    }
}
