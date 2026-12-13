use psxel_math::{Mat3Fx12, Vec3i16, Vec3i32};
use psxel_prim::Texture;

use crate::biome::Rgb;
use crate::livery::{CarAtlas, BODY_FRONT, BODY_REAR};
use crate::render::{angle, units, world_to_psx, Point, Renderer, Surface};
use crate::textures::Image;
use crate::track::{RoadPoint, Track, STRUCTURE_KERB, TREELINE_STANDOFF};

pub const DT: f32 = 1.0 / 60.0;
const GRAVITY: f32 = 18.0;
const PAVED_GRIP: f32 = 1.0;
const TOP_SPEED: f32 = 62.0;
const ACCELERATION: f32 = 15.5;
const BRAKING: f32 = 26.0;
const WHEELBASE: f32 = 2.6;
const MAX_STEER: f32 = 0.55;
const CAR_BIAS: i32 = -420;
const WHEEL_BIAS: i32 = 40;
const BODY_HALF_WIDTH: f32 = 0.85;
const WALL_BOUNCE: f32 = 0.3;
const WALL_SCRUB: f32 = 0.3;
const WALL_GLANCE: f32 = 0.12;
const MAX_CLIMB: f32 = 8.0;
const PORTAL_STEP: f32 = 1.5;
const LAUNCH_G: f32 = 1.4;
const LAUNCH_SPEED: f32 = 8.0;
const ICE_GRIP: f32 = 0.35;
const HANDBRAKE_BRAKING: f32 = 2.5;
const HANDBRAKE_HOLD: f32 = 0.6;
const HANDBRAKE_REAR_GRIP: f32 = 0.2;
const HANDBRAKE_LIMIT: f32 = 1.8;
const HANDBRAKE_SWING: f32 = 1.6;
const HANDBRAKE_RESPONSE: f32 = 6.0;
const REACQUIRE_MARGIN: f32 = 4.0;
const DRIFT_SLIDE: f32 = 2.0;
const DRIFT_ANGLE: f32 = 0.7;
const POWER_DRIFT_SLIP: f32 = 0.3;
const POWER_SLIDE_GRIP: f32 = 0.5;
const POWER_SLIDE_THROTTLE: f32 = 0.2;
const DRIFT_RESPONSE: f32 = 6.0;
const DRIFT_HOLD: f32 = 0.52;
const DRIFT_STEER: f32 = 0.36;
const DRIFT_EXIT: f32 = 0.15;
const DRIFT_GAIN: f32 = 3.0;
const POWER_OVERSTEER_SPEED: f32 = 12.0;
const POWER_OVERSTEER_SLIP: f32 = 0.2;
const DRIFT_CARRY: f32 = 0.6;
const DRIFT_RELEASE_SLIP: f32 = 0.18;
const CRAWL_SPEED: f32 = 5.0;
const CRAWL_DRAG_SHARE: f32 = 0.5;
const MAX_ROLL: f32 = 0.75;
const SIDE_PULL: f32 = 0.15;
const SLIP_ROLL: f32 = 0.3;
const SLIP_RANGE: f32 = 0.3;
const WHEEL_OFFSET_FORWARD: f32 = 1.2;
const WHEEL_OFFSET_SIDE: f32 = 0.8;
const MARK_SPEED: f32 = 2.0;
const MARK_SLIDE: f32 = 3.0;
const RATTLE_SPEED: f32 = 25.0;
const POTHOLE_JOLT: f32 = 0.06;
const POTHOLE_JOLT_MAX: f32 = 1.6;
const POTHOLE_IMPACT: f32 = 0.08;
const RATTLE_WAVE: f32 = 0.7;
const RATTLE_HEAVE: f32 = 0.5;
const RATTLE_GRIP: f32 = 0.12;
const SOFT_GRIP: f32 = 0.22;
const SOFT_DRAG: f32 = 1.5;
const SOFT_DRAG_SPEED: f32 = 0.06;

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f32,
    pub steer: f32,
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Road,
    Shoulder,
    Rough,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Events {
    pub impact: f32,
    pub landed: f32,
    pub sliding: f32,
    pub splash: f32,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    pub velocity: (f32, f32),
    pub vertical_speed: f32,
    previous_ground: f32,
    pub airborne: bool,
    pub steer: f32,
    pub yaw_rate: f32,
    pub index: usize,
    pub along: f32,
    pub lateral: f32,
    pub ground: Ground,
    pub pitch: f32,
    pub roll: f32,
    pub suspension: f32,
    pub suspension_pitch: f32,
    heave_velocity: f32,
    pub slope_pitch: f32,
    pub slope_roll: f32,
    pub wheel_spin: f32,
    pub slide: f32,
    flick: f32,
    last_throttle: f32,
    pub water_depth: f32,
    drifting: bool,
    course: f32,
    pub wet: bool,
    pub rattle: f32,
    pub softness: f32,
    rattle_phase: f32,
    pub tumble: f32,
    tumble_rate: f32,
    pub upturned: f32,
    roll_trend: f32,
}

impl Car {
    pub fn new(track: &Track) -> Self {
        let start = track.sample(6);
        Self {
            x: start.x,
            y: start.y,
            z: start.z,
            heading: start.heading,
            velocity: (0.0, 0.0),
            vertical_speed: 0.0,
            previous_ground: start.y,
            airborne: false,
            steer: 0.0,
            yaw_rate: 0.0,
            index: 6,
            along: 0.0,
            lateral: 0.0,
            ground: Ground::Road,
            pitch: 0.0,
            roll: 0.0,
            suspension: 0.0,
            suspension_pitch: 0.0,
            heave_velocity: 0.0,
            slope_pitch: 0.0,
            slope_roll: 0.0,
            wheel_spin: 0.0,
            slide: 0.0,
            flick: 0.0,
            last_throttle: 0.0,
            water_depth: 0.0,
            drifting: false,
            course: 0.0,
            wet: false,
            rattle: 0.0,
            softness: 0.0,
            rattle_phase: 0.0,
            tumble: 0.0,
            tumble_rate: 0.0,
            upturned: 0.0,
            roll_trend: 0.0,
        }
    }

    pub fn reset_to_track(&mut self, track: &Track) {
        let road = track.terrain(self.x, self.z).road;
        let index = if track.near_gap(self.index, 3) {
            self.index
        } else {
            road.map(|road| road.index).unwrap_or(self.index)
        };
        let index = track.recovery_index(index.max(6));
        let sample = track.sample(index);
        self.x = sample.x;
        self.z = sample.z;
        self.y = sample.y + 0.5;
        self.heading = sample.heading;
        self.velocity = (0.0, 0.0);
        self.vertical_speed = 0.0;
        self.yaw_rate = 0.0;
        self.steer = 0.0;
        self.pitch = 0.0;
        self.roll = 0.0;
        self.slope_pitch = 0.0;
        self.slope_roll = 0.0;
        self.roll_trend = 0.0;
        self.suspension = 0.0;
        self.suspension_pitch = 0.0;
        self.heave_velocity = 0.0;
        self.slide = 0.0;
        self.tumble = 0.0;
        self.tumble_rate = 0.0;
        self.upturned = 0.0;
        self.airborne = true;
        self.index = index;
        self.previous_ground = sample.y;
    }

    fn glance(&mut self, along: (f32, f32)) {
        let (fx, fz) = self.forward();
        let direction = if fx * along.0 + fz * along.1 >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let target = (along.0 * direction).atan2(along.1 * direction);
        let mut turn = target - self.heading;
        while turn > std::f32::consts::PI {
            turn -= std::f32::consts::TAU;
        }
        while turn < -std::f32::consts::PI {
            turn += std::f32::consts::TAU;
        }
        self.heading += turn * WALL_GLANCE;
    }

    fn scrub(&mut self, into: f32) {
        let speed = self.velocity.0.hypot(self.velocity.1).max(into);
        let keep = 1.0 - WALL_SCRUB * (into / speed.max(1.0));
        self.velocity.0 *= keep;
        self.velocity.1 *= keep;
    }

    pub fn collide_with_solids(&mut self, solids: &[(f32, f32, f32)]) -> f32 {
        let mut impact = 0.0f32;
        for &(sx, sz, radius) in solids {
            for offset in [-SOLID_CIRCLE_OFFSET, SOLID_CIRCLE_OFFSET] {
                let (fx, fz) = self.forward();
                let (cx, cz) = (self.x + fx * offset, self.z + fz * offset);
                let (dx, dz) = (cx - sx, cz - sz);
                let distance = dx.hypot(dz).max(1e-3);
                let overlap = SOLID_CIRCLE_RADIUS + radius - distance;
                if overlap <= 0.0 {
                    continue;
                }
                let normal = (dx / distance, dz / distance);
                self.x += normal.0 * overlap;
                self.z += normal.1 * overlap;
                let into = self.velocity.0 * normal.0 + self.velocity.1 * normal.1;
                if into >= 0.0 {
                    continue;
                }
                self.velocity.0 -= normal.0 * into * (1.0 + SOLID_BOUNCE);
                self.velocity.1 -= normal.1 * into * (1.0 + SOLID_BOUNCE);
                let (rx, rz) = self.right();
                let side = normal.0 * rx + normal.1 * rz;
                self.yaw_rate += offset.signum() * side * -into * SOLID_SPIN;
                self.tumble_rate += side * -into * SOLID_TRIP;
                impact = impact.max(-into);
            }
        }
        impact
    }

    fn collide_with_walls(&mut self, track: &Track, events: &mut Events) {
        let (index, _, lateral) = track.locate(self.x, self.z, self.index);
        let (previous_x, previous_z) =
            (self.x - self.velocity.0 * DT, self.z - self.velocity.1 * DT);
        let sample = track.sample(index);
        let (rx, rz) = sample.right();
        let previous_lateral = (previous_x - sample.x) * rx + (previous_z - sample.z) * rz;
        let ground = track.terrain(self.x, self.z).height;
        for side in [-1.0f32, 1.0] {
            let Some(obstacle) = track.obstacle(index, side) else {
                continue;
            };
            if self.y > ground + obstacle.height {
                continue;
            }
            let wall = obstacle.lateral;
            let standoff = if obstacle.trees {
                TREELINE_STANDOFF
            } else {
                0.0
            };
            let inner = wall.abs() - standoff - BODY_HALF_WIDTH;
            let outer = wall.abs() + obstacle.thickness + BODY_HALF_WIDTH;
            let distance = lateral * side;
            if distance <= inner || distance >= outer {
                continue;
            }
            let (previous_index, _, _) = track.locate(previous_x, previous_z, index);
            if previous_index != index && track.obstacle(previous_index, side).is_none() {
                let (fx, fz) = sample.forward();
                self.x = previous_x;
                self.z = previous_z;
                let along = self.velocity.0 * fx + self.velocity.1 * fz;
                self.velocity.0 -= fx * along * (1.0 + WALL_BOUNCE);
                self.velocity.1 -= fz * along * (1.0 + WALL_BOUNCE);
                self.scrub(along.abs());
                events.impact = events.impact.max(along.abs());
                continue;
            }
            let from_road = previous_lateral * side < wall.abs() + obstacle.thickness * 0.5;
            let target = if from_road { inner } else { outer };
            let correction = (target - distance) * side;
            self.x += rx * correction;
            self.z += rz * correction;
            let normal = if from_road { side } else { -side };
            let into = (self.velocity.0 * rx + self.velocity.1 * rz) * normal;
            if into > 0.0 {
                self.velocity.0 -= rx * normal * into * (1.0 + WALL_BOUNCE);
                self.velocity.1 -= rz * normal * into * (1.0 + WALL_BOUNCE);
                self.scrub(into);
                self.glance(sample.forward());
                events.impact = events.impact.max(into);
            }
        }
    }

    fn collide_with_portals(&mut self, track: &Track, events: &mut Events) {
        let (fx, fz) = self.forward();
        let (rx, rz) = self.right();
        let sample = track.sample(track.locate(self.x, self.z, self.index).0);
        let (ax, az) = sample.forward();
        let mut face = 0.0f32;
        for (forward, side) in [
            (WHEEL_OFFSET_FORWARD, -WHEEL_OFFSET_SIDE),
            (WHEEL_OFFSET_FORWARD, WHEEL_OFFSET_SIDE),
            (-WHEEL_OFFSET_FORWARD, -WHEEL_OFFSET_SIDE),
            (-WHEEL_OFFSET_FORWARD, WHEEL_OFFSET_SIDE),
        ] {
            let (dx, dz) = (fx * forward + rx * side, fz * forward + rz * side);
            let (x, z) = (self.x + dx, self.z + dz);
            if track.surface(x, z, self.y).0 > self.y + PORTAL_STEP && track.tunnel_hill(x, z) {
                face += dx * ax + dz * az;
            }
        }
        if face == 0.0 {
            return;
        }
        let normal = face.signum();
        let into = (self.velocity.0 * ax + self.velocity.1 * az) * normal;
        if into <= 0.0 {
            return;
        }
        self.x -= self.velocity.0 * DT;
        self.z -= self.velocity.1 * DT;
        self.velocity.0 -= ax * normal * into * (1.0 + WALL_BOUNCE);
        self.velocity.1 -= az * normal * into * (1.0 + WALL_BOUNCE);
        self.scrub(into);
        self.glance(sample.right());
        events.impact = events.impact.max(into);
    }

    pub fn forward(&self) -> (f32, f32) {
        (self.heading.sin(), self.heading.cos())
    }

    pub fn right(&self) -> (f32, f32) {
        (self.heading.cos(), -self.heading.sin())
    }

    pub fn speed(&self) -> f32 {
        let (fx, fz) = self.forward();
        self.velocity.0 * fx + self.velocity.1 * fz
    }

    pub fn distance(&self) -> f32 {
        (self.index as f32 + self.along) * crate::track::SAMPLE
    }

    pub fn overturned(&self) -> bool {
        Self::wrapped(self.tumble).abs() > TUMBLE_TIP
    }

    fn wrapped(angle: f32) -> f32 {
        (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
    }

    fn tumble_lift(angle: f32) -> f32 {
        TUMBLE_HALF_WIDTH * angle.sin().abs() + TUMBLE_HALF_HEIGHT * angle.cos().abs()
    }

    fn locate(&self, track: &Track, surface_road: Option<RoadPoint>) -> (usize, f32, f32) {
        let located = track.locate(self.x, self.z, self.index);
        let Some(road) = surface_road else {
            return located;
        };
        let sample = track.sample(located.0);
        let tracked = (sample.x - self.x).hypot(sample.z - self.z);
        if road.distance + REACQUIRE_MARGIN < tracked {
            track.locate(self.x, self.z, road.index)
        } else {
            located
        }
    }

    pub fn update(&mut self, controls: Controls, track: &mut Track) -> Events {
        let mut events = Events::default();
        let controls = if self.overturned() && !self.airborne {
            Controls::default()
        } else {
            controls
        };
        track.ensure(self.index + 120);
        let surface_road = track.surface(self.x, self.z, self.y).1;
        let (index, along, _) = self.locate(track, surface_road);
        let (road_index, lateral) = surface_road
            .map(|road| (road.index, road.lateral))
            .unwrap_or((index, f32::MAX));
        self.index = index;
        self.along = along;
        self.lateral = lateral;
        self.ground = if lateral.abs() < track.half_width(road_index) {
            Ground::Road
        } else if lateral.abs() < track.shoulder(road_index) {
            Ground::Shoulder
        } else {
            Ground::Rough
        };

        let biome_grip = if track.paved(self.index) {
            PAVED_GRIP
        } else {
            track.biomes.scalar(self.distance(), |biome| biome.grip)
        };
        let off_road_grip = track.biomes.scalar(self.distance(), |biome| {
            crate::biome::ground_traits(biome.ground).0
        });
        let off_road_drag = track.biomes.scalar(self.distance(), |biome| {
            crate::biome::ground_traits(biome.ground).1
        });
        self.water_depth = track
            .water_at(self.x, self.z)
            .map(|level| (level - self.y).max(0.0))
            .unwrap_or(0.0);
        let puddle = if self.ground == Ground::Road {
            track.puddle_at(road_index, self.x, self.z)
        } else {
            None
        };
        let icy = !self.airborne
            && (puddle.is_some_and(|puddle| puddle.frozen)
                || track
                    .ice_at(self.x, self.z)
                    .is_some_and(|level| (level - self.y).abs() < 0.5));
        let puddle = puddle.is_some_and(|puddle| !puddle.frozen);
        let wet = self.water_depth > 0.05 || (puddle && !self.airborne);
        if wet && !self.wet {
            let speed = self.velocity.0.hypot(self.velocity.1);
            if puddle {
                self.heave_velocity -= (speed * POTHOLE_JOLT).min(POTHOLE_JOLT_MAX);
                events.impact = events.impact.max(speed * POTHOLE_IMPACT);
            }
            events.splash = speed
                * if self.water_depth > 0.05 {
                    1.0 + self.water_depth * 2.0
                } else {
                    0.4
                };
        }
        self.wet = wet;
        let wet_grip = if icy {
            ICE_GRIP
        } else if wet {
            0.75
        } else {
            1.0
        };
        let (grip, turn_grip) = match self.ground {
            Ground::Road => (biome_grip, biome_grip),
            Ground::Shoulder => (
                (biome_grip + off_road_grip) * 0.5,
                (biome_grip + off_road_grip) * 0.5 + 0.1,
            ),
            Ground::Rough => (off_road_grip, off_road_grip + 0.15),
        };
        let speed = self.velocity.0.hypot(self.velocity.1);
        let surfaced = self.ground != Ground::Rough && !self.airborne;
        self.rattle = if surfaced {
            track.washboard(road_index) * (speed / RATTLE_SPEED).min(1.0)
        } else {
            0.0
        };
        self.softness = if surfaced {
            track.softness(road_index)
        } else {
            0.0
        };
        self.rattle_phase = (self.rattle_phase + speed * DT / RATTLE_WAVE).fract();
        self.heave_velocity +=
            (self.rattle_phase * std::f32::consts::TAU).sin() * self.rattle * RATTLE_HEAVE;
        let surface_grip = 1.0 - RATTLE_GRIP * self.rattle - SOFT_GRIP * self.softness;
        let (grip, turn_grip) = (
            grip * wet_grip * surface_grip,
            turn_grip * wet_grip * surface_grip,
        );
        let rolling_drag: f32 = match self.ground {
            Ground::Road => 0.4 + (1.0 - biome_grip) * 1.2,
            Ground::Shoulder => 1.2 + off_road_drag * 0.3,
            Ground::Rough => off_road_drag,
        } + self.water_depth.min(0.4)
            * (4.0 + (self.velocity.0.hypot(self.velocity.1) - 10.0).max(0.0) * 2.0)
            + if puddle { 0.6 } else { 0.0 }
            + self.softness * (SOFT_DRAG + speed * SOFT_DRAG_SPEED);
        let traction = 0.35 + 0.65 * (grip / 0.8).min(1.0);
        let crawling = self.velocity.0.hypot(self.velocity.1) < CRAWL_SPEED;
        let rolling_drag = if crawling {
            rolling_drag.min(ACCELERATION * traction * CRAWL_DRAG_SHARE)
        } else {
            rolling_drag
        };

        let steer_rate = if controls.steer.abs() > self.steer.abs() {
            3.0
        } else {
            6.0
        };
        self.steer += (controls.steer - self.steer).clamp(-steer_rate * DT, steer_rate * DT);

        let (fx, fz) = self.forward();
        let (rx, rz) = self.right();
        let mut forward_speed = self.velocity.0 * fx + self.velocity.1 * fz;
        let mut lateral_speed = self.velocity.0 * rx + self.velocity.1 * rz;
        let mut scrub = 0.0;

        if !self.airborne {
            if controls.throttle > 0.0 {
                if forward_speed < -0.5 {
                    forward_speed += BRAKING * traction * controls.throttle * DT;
                } else {
                    let headroom = (1.0 - forward_speed / TOP_SPEED).max(0.0);
                    forward_speed +=
                        ACCELERATION * traction * controls.throttle * (0.35 + 0.65 * headroom) * DT;
                }
            } else if controls.throttle < 0.0 {
                if forward_speed > 0.5 {
                    forward_speed += BRAKING * traction * controls.throttle * DT;
                } else {
                    forward_speed =
                        (forward_speed + ACCELERATION * 0.5 * controls.throttle * DT).max(-12.0);
                }
            }
            if controls.handbrake {
                forward_speed -=
                    forward_speed.signum() * (HANDBRAKE_BRAKING * DT).min(forward_speed.abs());
            }
            forward_speed -= forward_speed * forward_speed.abs() * 0.0016 * DT;
            forward_speed -=
                forward_speed.signum() * rolling_drag.min(forward_speed.abs() / DT) * DT;

            let slip = lateral_speed.atan2(forward_speed.abs().max(1.0)).abs();
            let power_slide = controls.throttle > 0.3 && slip > 0.1;
            let lift_off = self.last_throttle > 0.5
                && controls.throttle < 0.2
                && self.steer.abs() > 0.3
                && forward_speed > 12.0;
            if lift_off {
                self.flick = 0.35;
            }
            self.flick = (self.flick - DT).max(0.0);
            let rear_grip = if controls.handbrake {
                grip * HANDBRAKE_REAR_GRIP
            } else if power_slide && self.drifting {
                grip * (POWER_SLIDE_GRIP - POWER_SLIDE_THROTTLE * controls.throttle)
            } else if power_slide {
                grip * 0.42
            } else if self.flick > 0.0 {
                grip * 0.6
            } else {
                grip
            };
            self.last_throttle = controls.throttle;
            let lateral_decay = (rear_grip * 9.0 * DT).min(1.0);
            events.sliding =
                lateral_speed.abs() + (1.0 - traction) * controls.throttle.max(0.0) * 4.0;
            self.slide = lateral_speed.abs();
            let scrubbed = lateral_speed * lateral_decay;
            lateral_speed -= scrubbed;
            scrub = scrubbed;
            if power_slide && self.drifting && forward_speed > 0.0 {
                forward_speed += scrubbed.abs() * DRIFT_CARRY;
            }

            let speed_factor = (forward_speed.abs() / 8.0).min(1.0);
            let steer_angle =
                self.steer * MAX_STEER * (1.0 - (forward_speed.abs() / TOP_SPEED) * 0.5);
            let geometric_yaw = forward_speed / WHEELBASE * steer_angle.tan() * speed_factor;
            let slide_boost = 1.0 + slip * 2.0;
            let grip_limit = (turn_grip * 28.0 + 3.0) / forward_speed.abs().max(6.0) * slide_boost;
            let mut target_yaw = geometric_yaw.clamp(-grip_limit, grip_limit);
            let drifting = slip > 0.15;
            let countering =
                drifting && self.steer.signum() != self.yaw_rate.signum() && self.steer.abs() > 0.1;
            let mut yaw_response =
                ((3.0 + turn_grip * 6.0 + if countering { 5.0 } else { 0.0 }) * DT).min(1.0);
            if controls.handbrake || self.flick > 0.0 {
                self.drifting = true;
            }
            if slip < DRIFT_RELEASE_SLIP || forward_speed < 6.0 {
                self.drifting = false;
            }
            let course = self.velocity.0.atan2(self.velocity.1);
            let mut turn = course - self.course;
            while turn > std::f32::consts::PI {
                turn -= std::f32::consts::TAU;
            }
            while turn < -std::f32::consts::PI {
                turn += std::f32::consts::TAU;
            }
            let course_rate = (turn / DT).clamp(-3.0, 3.0);
            self.course = course;
            if controls.throttle > 0.8
                && self.steer.abs() > 0.9
                && forward_speed > POWER_OVERSTEER_SPEED
                && slip > POWER_OVERSTEER_SLIP
            {
                self.drifting = true;
            }
            let power_drift = !controls.handbrake
                && self.drifting
                && slip > POWER_DRIFT_SLIP
                && controls.throttle > 0.3
                && forward_speed > 6.0;
            if power_drift {
                let away = -lateral_speed.signum();
                let into = (self.steer * away).clamp(-1.0, 1.0);
                let wanted = (DRIFT_HOLD + DRIFT_STEER * into).max(DRIFT_EXIT);
                target_yaw = course_rate + away * DRIFT_GAIN * (wanted - slip);
                yaw_response = (DRIFT_RESPONSE * DT).min(1.0);
            }
            if controls.handbrake && forward_speed.abs() > 4.0 {
                let limit = grip_limit * HANDBRAKE_LIMIT;
                let settle = (1.0 - slip / DRIFT_ANGLE).max(0.0);
                let swing = self.steer
                    * HANDBRAKE_SWING
                    * settle
                    * (forward_speed.abs() / 12.0).min(1.0)
                    * forward_speed.signum();
                target_yaw = (geometric_yaw + swing).clamp(-limit, limit);
                yaw_response = (HANDBRAKE_RESPONSE * DT).min(1.0);
            }
            self.yaw_rate += (target_yaw - self.yaw_rate) * yaw_response;
        } else {
            self.yaw_rate += (self.steer * 0.6 - self.yaw_rate) * 0.03;
        }

        if !self.airborne {
            forward_speed -= GRAVITY * self.slope_pitch.sin() * DT;
            let steep = ((self.slope_roll.abs() - SLIP_ROLL) / SLIP_RANGE).clamp(0.0, 1.0);
            lateral_speed += GRAVITY * self.slope_roll.sin() * (SIDE_PULL + steep) * DT;
            if controls.handbrake && forward_speed.abs() < HANDBRAKE_HOLD {
                forward_speed = 0.0;
            }
        }
        let carry = if self.airborne {
            1.0
        } else if controls.handbrake || self.slide > DRIFT_SLIDE {
            0.985 + 0.015 * grip
        } else {
            0.92 + 0.08 * grip
        };
        self.velocity = (
            fx * forward_speed + rx * lateral_speed * carry,
            fz * forward_speed + rz * lateral_speed * carry,
        );
        if !self.airborne && !self.overturned() {
            let bite = match self.ground {
                Ground::Road => TRIP_BITE.0,
                Ground::Shoulder => TRIP_BITE.1,
                Ground::Rough => TRIP_BITE.2,
            } + self.softness * TRIP_SOFT;
            self.tumble_rate += scrub * bite * TRIP_GAIN;
        }
        self.heading += self.yaw_rate * DT;
        self.x += self.velocity.0 * DT;
        self.z += self.velocity.1 * DT;
        if let Some(hit) = track.structure_at(self.x, self.z, 3.0) {
            let limit = track.half_width(hit.road.index) + STRUCTURE_KERB - BODY_HALF_WIDTH;
            let excess = hit.road.lateral.abs() - limit;
            let (previous_x, previous_z) =
                (self.x - self.velocity.0 * DT, self.z - self.velocity.1 * DT);
            let entering = hit.tunnel
                && track
                    .structure_at(previous_x, previous_z, 3.0)
                    .is_none_or(|previous| !previous.tunnel);
            if excess > 0.0 && (self.y - hit.height).abs() < 2.5 && entering {
                let (ax, az) = track.sample(hit.road.index).forward();
                let into = self.velocity.0 * ax + self.velocity.1 * az;
                self.x = previous_x;
                self.z = previous_z;
                self.velocity.0 -= ax * into * (1.0 + WALL_BOUNCE);
                self.velocity.1 -= az * into * (1.0 + WALL_BOUNCE);
                self.scrub(into.abs());
                events.impact = events.impact.max(into.abs());
            } else if excess > 0.0 && (self.y - hit.height).abs() < 2.5 {
                let (rx, rz) = track.sample(hit.road.index).right();
                let side = hit.road.lateral.signum();
                self.x -= rx * side * excess;
                self.z -= rz * side * excess;
                let outward = (self.velocity.0 * rx + self.velocity.1 * rz) * side;
                if outward > 0.0 {
                    self.velocity.0 -= rx * side * outward * (1.0 + WALL_BOUNCE);
                    self.velocity.1 -= rz * side * outward * (1.0 + WALL_BOUNCE);
                    self.scrub(outward);
                    self.glance(track.sample(hit.road.index).forward());
                    events.impact = events.impact.max(outward);
                }
            }
        }

        self.collide_with_walls(track, &mut events);
        self.collide_with_portals(track, &mut events);
        let (fx, fz) = self.forward();
        let (rx, rz) = self.right();
        let wheel = |forward: f32, side: f32| {
            let (x, z) = (
                self.x + fx * forward + rx * side,
                self.z + fz * forward + rz * side,
            );
            let height = track.surface(x, z, self.y).0;
            if height > self.y + PORTAL_STEP && track.tunnel_hill(x, z) {
                self.y
            } else {
                height
            }
        };
        let (front_left, front_right) = (
            wheel(WHEEL_OFFSET_FORWARD, -WHEEL_OFFSET_SIDE),
            wheel(WHEEL_OFFSET_FORWARD, WHEEL_OFFSET_SIDE),
        );
        let (rear_left, rear_right) = (
            wheel(-WHEEL_OFFSET_FORWARD, -WHEEL_OFFSET_SIDE),
            wheel(-WHEEL_OFFSET_FORWARD, WHEEL_OFFSET_SIDE),
        );
        let ground = (front_left + front_right + rear_left + rear_right) * 0.25;
        let slope_pitch = (((front_left + front_right) - (rear_left + rear_right)) * 0.5
            / (WHEEL_OFFSET_FORWARD * 2.0))
            .atan();
        let slope_roll = -(((front_right + rear_right) - (front_left + rear_left)) * 0.5
            / (WHEEL_OFFSET_SIDE * 2.0))
            .atan();
        if self.airborne {
            self.vertical_speed -= GRAVITY * DT;
            self.y += self.vertical_speed * DT;
            if self.y <= ground {
                events.landed = -self.vertical_speed;
                if self.overturned() {
                    events.impact = events.impact.max(self.velocity.0.hypot(self.velocity.1));
                    self.tumble_rate *= TUMBLE_LANDING;
                }
                self.heave_velocity += (-self.vertical_speed * 0.18).min(2.5);
                self.y = ground;
                self.airborne = false;
                self.vertical_speed = ((ground - self.previous_ground) / DT).min(MAX_CLIMB);
            }
        } else {
            let following = (ground - self.y) / DT;
            if following < self.vertical_speed - GRAVITY * DT * LAUNCH_G
                && forward_speed > LAUNCH_SPEED
            {
                self.airborne = true;
                self.tumble_rate += (self.roll_trend * LAUNCH_ROLL).clamp(-LAUNCH_MAX, LAUNCH_MAX);
                self.vertical_speed -= GRAVITY * DT;
                self.y += self.vertical_speed * DT;
            } else {
                let following = following.clamp(-30.0, MAX_CLIMB);
                let jolt = following - self.vertical_speed;
                self.heave_velocity += (-jolt * 0.05).clamp(-0.6, 0.6);
                self.vertical_speed = following;
                self.y = ground;
            }
        }
        self.previous_ground = ground;
        self.tumble_step(&mut events);

        let target_pitch = if self.airborne {
            self.pitch * 0.98 - 0.002
        } else {
            slope_pitch + self.suspension_pitch
        };
        self.pitch += (target_pitch - self.pitch) * 0.25;
        let lean = (-self.yaw_rate * forward_speed.abs() * 0.004 - lateral_speed * 0.006)
            .clamp(-0.12, 0.12);
        let target_roll = if self.airborne {
            self.roll * 0.99
        } else {
            (slope_roll + lean).clamp(-MAX_ROLL, MAX_ROLL)
        };
        self.roll += (target_roll - self.roll) * 0.2;
        if !self.airborne {
            self.slope_pitch += (slope_pitch - self.slope_pitch) * 0.3;
            let settled =
                self.slope_roll + (slope_roll.clamp(-MAX_ROLL, MAX_ROLL) - self.slope_roll) * 0.3;
            self.roll_trend += ((settled - self.slope_roll) / DT - self.roll_trend) * 0.3;
            self.slope_roll = settled;
        }
        self.suspension_pitch += ((controls.throttle.max(0.0) * 0.03
            - controls.throttle.min(0.0) * -0.05)
            - self.suspension_pitch)
            * 0.1;
        self.heave_velocity += (-SPRING * self.suspension - DAMPING * self.heave_velocity) * DT;
        self.suspension = (self.suspension + self.heave_velocity * DT).clamp(-0.05, 0.14);
        self.wheel_spin += forward_speed * DT * 2.0;
        events
    }

    fn tumble_step(&mut self, events: &mut Events) {
        let before = Self::wrapped(self.tumble);
        if !self.airborne {
            let (sin, cos) = before.sin_cos();
            let face = |value: f32| (value / TUMBLE_FACE).clamp(-1.0, 1.0);
            let slope = TUMBLE_HALF_WIDTH * cos * face(sin) - TUMBLE_HALF_HEIGHT * sin * face(cos);
            self.tumble_rate -= TUMBLE_GRAVITY * slope * DT;
            self.tumble_rate *= 1.0 - TUMBLE_DAMPING * DT;
        } else {
            self.tumble_rate *= 1.0 - TUMBLE_AIR_DAMPING * DT;
        }
        self.tumble += self.tumble_rate * DT;
        let after = Self::wrapped(self.tumble);
        let quarter = std::f32::consts::FRAC_PI_2;
        if !self.airborne && (before / quarter).floor() != (after / quarter).floor() {
            let speed = self.tumble_rate.abs() * TUMBLE_HALF_WIDTH;
            events.impact = events.impact.max(speed * TUMBLE_THUD);
            self.tumble_rate *= TUMBLE_CONTACT;
        }
        if !self.airborne && after.abs() < TUMBLE_SETTLE && self.tumble_rate.abs() < TUMBLE_SETTLE {
            self.tumble = 0.0;
            self.tumble_rate = 0.0;
        }
        if self.overturned() && !self.airborne {
            let drag = (-TUMBLE_FRICTION * DT).exp();
            self.velocity = (self.velocity.0 * drag, self.velocity.1 * drag);
            self.yaw_rate *= drag;
            self.upturned = if self.tumble_rate.abs() < TUMBLE_REST {
                self.upturned + DT
            } else {
                0.0
            };
        } else {
            self.upturned = 0.0;
        }
    }

    pub fn rotation(&self) -> Mat3Fx12 {
        Mat3Fx12::rotation_y(angle(self.heading))
            * Mat3Fx12::rotation_x(angle(self.pitch))
            * Mat3Fx12::rotation_z(angle(self.roll + self.tumble))
    }

    pub fn origin(&self) -> Vec3i32 {
        let base = world_to_psx(self.x, self.y + RIDE_HEIGHT - self.suspension, self.z);
        if self.tumble == 0.0 {
            return base;
        }
        let centre = world_to_psx(
            self.x,
            self.y - self.suspension + Self::tumble_lift(self.tumble),
            self.z,
        );
        let offset = self
            .rotation()
            .apply(Vec3i32::new(0, -units(TUMBLE_CENTRE), 0));
        Vec3i32::new(
            centre.x - offset.x,
            centre.y - offset.y,
            centre.z - offset.z,
        )
    }

    pub fn wheel_rotation(&self) -> Mat3Fx12 {
        Mat3Fx12::rotation_y(angle(self.heading))
            * Mat3Fx12::rotation_x(angle(self.slope_pitch))
            * Mat3Fx12::rotation_z(angle(self.slope_roll))
    }

    pub fn rear_wheels(&self) -> [(f32, f32); 2] {
        let (fx, fz) = self.forward();
        let (rx, rz) = self.right();
        [-1.0, 1.0].map(|side| {
            (
                self.x - fx * WHEEL_OFFSET_FORWARD + rx * side * WHEEL_OFFSET_SIDE,
                self.z - fz * WHEEL_OFFSET_FORWARD + rz * side * WHEEL_OFFSET_SIDE,
            )
        })
    }

    pub fn marking(&self, handbrake: bool) -> bool {
        let speed = self.speed().abs();
        !self.airborne
            && speed > MARK_SPEED
            && (self.slide > MARK_SLIDE || self.drifting || handbrake)
    }

    pub fn wheel_origin(&self) -> Vec3i32 {
        if self.tumble == 0.0 {
            return world_to_psx(self.x, self.y, self.z);
        }
        let origin = self.origin();
        let drop = self
            .rotation()
            .apply(Vec3i32::new(0, units(RIDE_HEIGHT - self.suspension), 0));
        Vec3i32::new(origin.x + drop.x, origin.y + drop.y, origin.z + drop.z)
    }
}

struct Face {
    points: Vec<Vec3i16>,
    uvs: Vec<(u8, u8)>,
    normal: Vec3i16,
    texture: Option<Texture>,
    flat: Rgb,
    bias: i32,
    wheel: bool,
}

impl Face {
    fn textured(points: Vec<Vec3i16>, uvs: Vec<(u8, u8)>, texture: Texture, bias: i32) -> Self {
        Self {
            points,
            uvs,
            normal: Vec3i16::new(0, 0, 0),
            texture: Some(texture),
            flat: [128, 128, 128],
            bias,
            wheel: false,
        }
    }

    fn flat(points: Vec<Vec3i16>, color: Rgb, bias: i32) -> Self {
        let uvs = vec![(0, 0); points.len()];
        Self {
            points,
            uvs,
            normal: Vec3i16::new(0, 0, 0),
            texture: None,
            flat: color,
            bias,
            wheel: false,
        }
    }
}

pub struct CarMesh {
    faces: Vec<Face>,
    wheel: Image,
}

fn v(x: i16, y: i16, z: i16) -> Vec3i16 {
    Vec3i16::new(x, y, z)
}

fn point(x: f32, y: f32, z: f32) -> Vec3i16 {
    v(x.round() as i16, y.round() as i16, z.round() as i16)
}

pub fn normal(points: &[Vec3i16]) -> Vec3i16 {
    let p = |i: usize| [points[i].x as f32, points[i].y as f32, points[i].z as f32];
    let (a, b, c) = (p(0), p(1), p(2));
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    Vec3i16::new(
        (-n[0] / length * 4096.0) as i16,
        (-n[1] / length * 4096.0) as i16,
        (-n[2] / length * 4096.0) as i16,
    )
}

fn corners(image: &Image, mirror: bool) -> [(u8, u8); 4] {
    let u1 = image.u.wrapping_add(image.width).wrapping_sub(1);
    let v1 = image.v.wrapping_add(image.height).wrapping_sub(1);
    let (left, right) = if mirror { (u1, image.u) } else { (image.u, u1) };
    [(left, image.v), (right, image.v), (left, v1), (right, v1)]
}

fn half_image(image: &Image, right: bool) -> Image {
    let half = image.width / 2;
    Image {
        u: if right { image.u + half } else { image.u },
        v: image.v,
        width: half,
        height: image.height,
        texture: image.texture,
    }
}

fn image_uv(image: &Image, across: f32, down: f32) -> (u8, u8) {
    let u = across.clamp(0.0, 1.0) * (image.width - 1) as f32;
    let v = down.clamp(0.0, 1.0) * (image.height - 1) as f32;
    (
        image.u.wrapping_add(u.round() as u8),
        image.v.wrapping_add(v.round() as u8),
    )
}

fn interpolate(stations: &[(f32, f32)], z: f32) -> f32 {
    for pair in stations.windows(2) {
        let ((front_z, front_y), (rear_z, rear_y)) = (pair[0], pair[1]);
        if z >= rear_z {
            let along = ((front_z - z) / (front_z - rear_z)).clamp(0.0, 1.0);
            return front_y + (rear_y - front_y) * along;
        }
    }
    stations[stations.len() - 1].1
}

fn belt(z: f32) -> f32 {
    interpolate(&BELT, z)
}

fn crease(z: f32) -> f32 {
    interpolate(&CREASE, z)
}

fn crown(z: f32) -> f32 {
    belt(z) - CROWN
}

fn body_x(z: f32, y: f32) -> f32 {
    let (top, middle) = (belt(z), crease(z));
    if y <= middle {
        let along = ((y - top) / (middle - top)).clamp(0.0, 1.0);
        BELT_X + (HALF_WIDTH - BELT_X) * along
    } else {
        let along = ((y - middle) / (SILL - middle)).clamp(0.0, 1.0);
        HALF_WIDTH + (SILL_X - HALF_WIDTH) * along
    }
}

fn body_point(side: f32, z: f32, y: f32) -> Vec3i16 {
    point(side * body_x(z, y), y, z)
}

const RUBBER: Rgb = [30, 30, 32];
const UNDERBODY: Rgb = [20, 20, 22];
const WHEEL_WELL: Rgb = [14, 14, 16];
const LAMP_HOUSING: Rgb = [24, 24, 26];
const SUMP_GUARD: Rgb = [150, 150, 156];
const RIDE_HEIGHT: f32 = 0.08;
const SOLID_CIRCLE_OFFSET: f32 = 1.1;
const SOLID_CIRCLE_RADIUS: f32 = 0.85;
const SOLID_BOUNCE: f32 = 0.2;
const SOLID_SPIN: f32 = 0.25;
const SOLID_TRIP: f32 = 0.15;
const TUMBLE_HALF_WIDTH: f32 = 0.84;
const TUMBLE_HALF_HEIGHT: f32 = 0.64;
const TUMBLE_CENTRE: f32 = TUMBLE_HALF_HEIGHT - RIDE_HEIGHT;
const TUMBLE_TIP: f32 = 0.9;
const TUMBLE_FACE: f32 = 0.05;
const TUMBLE_GRAVITY: f32 = 28.0;
const TUMBLE_DAMPING: f32 = 1.5;
const TUMBLE_CONTACT: f32 = 0.7;
const TUMBLE_LANDING: f32 = 0.6;
const TUMBLE_SETTLE: f32 = 0.03;
const TUMBLE_FRICTION: f32 = 1.8;
const TUMBLE_REST: f32 = 0.4;
const TUMBLE_THUD: f32 = 1.5;
const TRIP_GAIN: f32 = 0.6;
const TRIP_BITE: (f32, f32, f32) = (0.15, 0.5, 1.0);
const TRIP_SOFT: f32 = 0.6;
const LAUNCH_ROLL: f32 = 0.35;
const LAUNCH_MAX: f32 = 1.2;
const TUMBLE_AIR_DAMPING: f32 = 0.4;
const SPRING: f32 = 90.0;
const DAMPING: f32 = 9.0;
const FRONT: f32 = BODY_FRONT;
const REAR: f32 = BODY_REAR;
const NOSE_Z: f32 = 112.0;
const CHIN_Z: f32 = 110.0;
const TAIL_TOP_Z: f32 = -136.0;
const TAIL_BOTTOM_Z: f32 = -135.0;
const TAIL_BOTTOM_Y: f32 = -10.0;
const SIDE_FRONT: f32 = 107.0;
const SIDE_REAR: f32 = -131.0;
const SCUTTLE: f32 = 38.0;
const BONNET_MIDDLE: f32 = 75.0;
const ROOF_FRONT: f32 = 6.0;
const B_PILLAR: f32 = -30.0;
const ROOF_REAR: f32 = -76.0;
const BOOT: f32 = -100.0;
const ROOF: f32 = -77.0;
const CROWN: f32 = 3.0;
const SILL: f32 = -8.0;
const SILL_X: f32 = 47.0;
const BELT_X: f32 = 46.0;
const HALF_WIDTH: f32 = 50.0;
const NOSE_HALF_WIDTH: f32 = 40.0;
const ROOF_HALF_WIDTH: f32 = 38.0;
const BELT: [(f32, f32); 4] = [
    (NOSE_Z, -42.0),
    (SCUTTLE, -50.0),
    (BOOT, -53.0),
    (TAIL_TOP_Z, -47.0),
];
const CREASE: [(f32, f32); 5] = [
    (NOSE_Z, -36.0),
    (SCUTTLE, -35.0),
    (-47.0, -35.0),
    (-80.0, -38.0),
    (TAIL_TOP_Z, -37.0),
];
const MID_STATIONS: [f32; 4] = [SCUTTLE, 4.0, B_PILLAR, -47.0];
const TAIL_STATIONS: [f32; 2] = [-110.0, SIDE_REAR];
const FRONT_ARCH: [f32; 4] = [SIDE_FRONT, 87.0, 62.0, SCUTTLE];
const REAR_ARCH: [f32; 4] = [-47.0, -70.0, BOOT, -110.0];
const ARCH_Y: f32 = -16.0;
const ARCH_RADIUS: f32 = 28.0;
const LIP_RADIUS: f32 = 23.0;
const FLARE_X: f32 = 56.0;
const WELL_X: f32 = 40.0;
const WHEEL_Z: f32 = 77.0;
const WHEEL_RADIUS: f32 = 19.0;
const WHEEL_Y: f32 = -19.0;
const TYRE_OUTER: f32 = 54.0;
const TYRE_INNER: f32 = 42.0;
const TYRE_SEGMENTS: usize = 12;
const MUDFLAP_OFFSET: f32 = 24.0;
const FRONT_BUMPER: (f32, f32, f32, f32) = (117.0, 104.0, -23.0, -18.0);
const REAR_BUMPER: (f32, f32, f32, f32) = (-141.0, -127.0, -26.0, -21.0);
const BUMPER_HALF_WIDTH: f32 = 36.0;
const BUMPER_WRAP_X: f32 = 51.0;
const BUMPER_DEPTH: f32 = 5.0;
const SPOT_LAMPS: [(f32, f32, f32); 4] = [
    (-17.0, -31.0, 119.0),
    (17.0, -31.0, 119.0),
    (-20.0, -14.0, 122.0),
    (20.0, -14.0, 122.0),
];
const SPOT_RADIUS: f32 = 7.0;
const SPOT_DEPTH: f32 = 5.0;
const SPOT_SEGMENTS: usize = 6;

struct MeshBuilder {
    faces: Vec<Face>,
}

impl MeshBuilder {
    fn add(&mut self, mut face: Face, outward: [f32; 3]) {
        let facing = normal(&face.points);
        let alignment = facing.x as f32 * outward[0]
            + facing.y as f32 * outward[1]
            + facing.z as f32 * outward[2];
        if alignment < 0.0 {
            face.points.swap(0, 1);
            face.uvs.swap(0, 1);
            if face.points.len() == 4 {
                face.points.swap(2, 3);
                face.uvs.swap(2, 3);
            }
        }
        face.normal = normal(&face.points);
        self.faces.push(face);
    }

    fn planar(
        &mut self,
        image: &Image,
        points: Vec<Vec3i16>,
        mapping: impl Fn(f32, f32, f32) -> (f32, f32),
        bias: i32,
        outward: [f32; 3],
    ) {
        let uvs = points
            .iter()
            .map(|p| {
                let (across, down) = mapping(p.x as f32, p.y as f32, p.z as f32);
                image_uv(image, across, down)
            })
            .collect();
        self.add(Face::textured(points, uvs, image.texture, bias), outward);
    }

    fn spot_lamps(&mut self, atlas: &CarAtlas) {
        for (x, y, z) in SPOT_LAMPS {
            let radius = SPOT_RADIUS;
            let lens = vec![
                point(x - radius, y - radius, z),
                point(x + radius, y - radius, z),
                point(x - radius, y + radius, z),
                point(x + radius, y + radius, z),
            ];
            let uvs = corners(&atlas.lamp, false).to_vec();
            self.add(
                Face::textured(lens, uvs, atlas.lamp.texture, -48),
                [0.0, 0.0, 1.0],
            );
            for segment in 0..SPOT_SEGMENTS {
                let step = std::f32::consts::TAU / SPOT_SEGMENTS as f32;
                let (start, end) = (segment as f32 * step, (segment + 1) as f32 * step);
                let middle = (start + end) / 2.0;
                let rim = |angle: f32, depth: f32| {
                    point(
                        x + angle.cos() * radius,
                        y - angle.sin() * radius,
                        z - depth,
                    )
                };
                self.add(
                    Face::flat(
                        vec![
                            rim(start, 0.0),
                            rim(end, 0.0),
                            rim(start, SPOT_DEPTH),
                            rim(end, SPOT_DEPTH),
                        ],
                        LAMP_HOUSING,
                        -46,
                    ),
                    [middle.cos(), -middle.sin(), 0.0],
                );
            }
        }
    }

    fn mirrors(&mut self, atlas: &CarAtlas) {
        let chrome = corners(&atlas.chrome, false).to_vec();
        for side in [-1.0f32, 1.0] {
            let corner = |x: f32, y: f32, z: f32| point(side * x, y, z);
            let (inner, outer, top, bottom, front, back) = (48.0, 55.0, -58.0, -52.0, 30.0, 26.0);
            self.add(
                Face::textured(
                    vec![
                        corner(inner, top, front),
                        corner(outer, top, front),
                        corner(inner, bottom, front),
                        corner(outer, bottom, front),
                    ],
                    chrome.clone(),
                    atlas.chrome.texture,
                    -42,
                ),
                [0.0, 0.0, 1.0],
            );
            self.add(
                Face::textured(
                    vec![
                        corner(outer, top, front),
                        corner(outer, top, back),
                        corner(outer, bottom, front),
                        corner(outer, bottom, back),
                    ],
                    chrome.clone(),
                    atlas.chrome.texture,
                    -42,
                ),
                [side, 0.0, 0.0],
            );
            self.add(
                Face::textured(
                    vec![
                        corner(inner, top, back),
                        corner(outer, top, back),
                        corner(inner, top, front),
                        corner(outer, top, front),
                    ],
                    chrome.clone(),
                    atlas.chrome.texture,
                    -42,
                ),
                [0.0, -1.0, 0.0],
            );
            self.add(
                Face::flat(
                    vec![
                        corner(inner, top, back),
                        corner(outer, top, back),
                        corner(inner, bottom, back),
                        corner(outer, bottom, back),
                    ],
                    [20, 20, 24],
                    -42,
                ),
                [0.0, 0.0, -1.0],
            );
        }
    }

    fn bumper(&mut self, atlas: &CarAtlas, face_z: f32, wrap_z: f32, top: f32, bottom: f32) {
        let direction = face_z.signum();
        let chrome = corners(&atlas.chrome, false).to_vec();
        let outline = [
            (-BUMPER_WRAP_X, wrap_z),
            (-BUMPER_HALF_WIDTH, face_z),
            (BUMPER_HALF_WIDTH, face_z),
            (BUMPER_WRAP_X, wrap_z),
        ];
        let outward_of = |index: usize| {
            let ((x0, z0), (x1, z1)) = (outline[index], outline[index + 1]);
            let (dx, dz) = (x1 - x0, z1 - z0);
            let length = dx.hypot(dz);
            (-dz * direction / length, dx * direction / length)
        };
        for index in 0..outline.len() - 1 {
            let ((x0, z0), (x1, z1)) = (outline[index], outline[index + 1]);
            let (out_x, out_z) = outward_of(index);
            self.add(
                Face::textured(
                    vec![
                        point(x0, top, z0),
                        point(x1, top, z1),
                        point(x0, bottom, z0),
                        point(x1, bottom, z1),
                    ],
                    chrome.clone(),
                    atlas.chrome.texture,
                    -40,
                ),
                [out_x, 0.0, out_z],
            );
            let inset =
                |x: f32, z: f32| point(x - out_x * BUMPER_DEPTH, top, z - out_z * BUMPER_DEPTH);
            self.add(
                Face::textured(
                    vec![
                        inset(x0, z0),
                        inset(x1, z1),
                        point(x0, top, z0),
                        point(x1, top, z1),
                    ],
                    chrome.clone(),
                    atlas.chrome.texture,
                    -40,
                ),
                [0.0, -1.0, 0.0],
            );
        }
    }

    fn mudflaps(&mut self, atlas: &CarAtlas) {
        for wheel_z in [WHEEL_Z, -WHEEL_Z] {
            for side in [-1.0f32, 1.0] {
                let z = wheel_z - MUDFLAP_OFFSET;
                let flap = vec![
                    point(side * TYRE_INNER, -12.0, z),
                    point(side * TYRE_OUTER, -12.0, z),
                    point(side * TYRE_INNER, -1.0, z - 2.0),
                    point(side * TYRE_OUTER, -1.0, z - 2.0),
                ];
                let uvs = corners(&atlas.flap, false).to_vec();
                self.add(
                    Face::textured(flap.clone(), uvs, atlas.flap.texture, -40),
                    [0.0, 0.0, -1.0],
                );
                self.add(Face::flat(flap, UNDERBODY, -40), [0.0, 0.0, 1.0]);
            }
        }
    }

    fn sump_guard(&mut self) {
        self.add(
            Face::flat(
                vec![
                    point(-26.0, -9.0, 108.0),
                    point(26.0, -9.0, 108.0),
                    point(-26.0, -4.0, 82.0),
                    point(26.0, -4.0, 82.0),
                ],
                SUMP_GUARD,
                -30,
            ),
            [0.0, 1.0, 0.3],
        );
    }

    fn wheel_arch(&mut self, atlas: &CarAtlas, side: f32, wheel_z: f32, stations: [f32; 4]) {
        let image = side_image(atlas, side);
        let contour = [
            (stations[0], SILL),
            (stations[0], crease(stations[0])),
            (stations[0], belt(stations[0])),
            (stations[1], belt(stations[1])),
            (stations[2], belt(stations[2])),
            (stations[3], belt(stations[3])),
            (stations[3], crease(stations[3])),
            (stations[3], SILL),
        ];
        let angles = contour.map(|(z, y)| {
            let angle = (ARCH_Y - y).atan2(z - wheel_z);
            if angle < -std::f32::consts::FRAC_PI_2 {
                angle + std::f32::consts::TAU
            } else {
                angle
            }
        });
        let ring = |radius: f32, angle: f32| {
            (
                wheel_z + angle.cos() * radius,
                ARCH_Y - angle.sin() * radius,
            )
        };
        for index in 0..contour.len() - 1 {
            let (base_a, base_b) = (
                ring(ARCH_RADIUS, angles[index]),
                ring(ARCH_RADIUS, angles[index + 1]),
            );
            let (outer_a, outer_b) = (contour[index], contour[index + 1]);
            self.planar(
                image,
                vec![
                    body_point(side, base_a.0, base_a.1),
                    body_point(side, base_b.0, base_b.1),
                    body_point(side, outer_a.0, outer_a.1),
                    body_point(side, outer_b.0, outer_b.1),
                ],
                |_, y, z| side_uv(side, z, y),
                -24,
                [side, 0.0, 0.0],
            );
            let (lip_a, lip_b) = (
                ring(LIP_RADIUS, angles[index]),
                ring(LIP_RADIUS, angles[index + 1]),
            );
            self.add(
                Face::textured(
                    vec![
                        point(side * FLARE_X, lip_a.1, lip_a.0),
                        point(side * FLARE_X, lip_b.1, lip_b.0),
                        body_point(side, base_a.0, base_a.1),
                        body_point(side, base_b.0, base_b.1),
                    ],
                    corners(&atlas.paint, false).to_vec(),
                    atlas.paint.texture,
                    -30,
                ),
                [side, 0.0, 0.0],
            );
        }
        self.add(
            Face::flat(
                vec![
                    point(side * WELL_X, -40.0, wheel_z + 24.0),
                    point(side * WELL_X, -40.0, wheel_z - 24.0),
                    point(side * WELL_X, -10.0, wheel_z + 24.0),
                    point(side * WELL_X, -10.0, wheel_z - 24.0),
                ],
                WHEEL_WELL,
                60,
            ),
            [side, 0.0, 0.0],
        );
    }

    fn flank(&mut self, atlas: &CarAtlas, side: f32) {
        let image = side_image(atlas, side);
        let column = |z: f32| {
            [
                body_point(side, z, belt(z)),
                body_point(side, z, crease(z)),
                body_point(side, z, SILL),
            ]
        };
        let nose = [
            point(side * NOSE_HALF_WIDTH, belt(NOSE_Z), NOSE_Z),
            point(side * NOSE_HALF_WIDTH, crease(NOSE_Z), FRONT),
            point(side * NOSE_HALF_WIDTH, SILL, CHIN_Z),
        ];
        let tail = [
            point(side * NOSE_HALF_WIDTH, belt(TAIL_TOP_Z), TAIL_TOP_Z),
            point(side * NOSE_HALF_WIDTH, crease(TAIL_TOP_Z), REAR),
            point(side * NOSE_HALF_WIDTH, TAIL_BOTTOM_Y, TAIL_BOTTOM_Z),
        ];
        self.strip(image, side, nose, column(SIDE_FRONT), [side, 0.0, 1.0], -26);
        for pair in MID_STATIONS.windows(2) {
            self.strip(
                image,
                side,
                column(pair[0]),
                column(pair[1]),
                [side, 0.0, 0.0],
                -24,
            );
        }
        self.strip(
            image,
            side,
            column(TAIL_STATIONS[0]),
            column(TAIL_STATIONS[1]),
            [side, 0.0, 0.0],
            -24,
        );
        self.strip(image, side, column(SIDE_REAR), tail, [side, 0.0, -1.0], -26);
    }

    fn strip(
        &mut self,
        image: &Image,
        side: f32,
        front: [Vec3i16; 3],
        rear: [Vec3i16; 3],
        outward: [f32; 3],
        bias: i32,
    ) {
        for band in 0..2 {
            self.planar(
                image,
                vec![front[band], rear[band], front[band + 1], rear[band + 1]],
                |_, y, z| side_uv(side, z, y),
                bias,
                outward,
            );
        }
    }

    fn nose_and_tail(&mut self, atlas: &CarAtlas) {
        for side in [-1.0f32, 1.0] {
            let front_uv = |x: f32, y: f32, _: f32| {
                (
                    0.5 - x / (2.0 * NOSE_HALF_WIDTH),
                    (y - crown(NOSE_Z)) / (SILL - crown(NOSE_Z)),
                )
            };
            let nose_rows = [
                (
                    point(side * NOSE_HALF_WIDTH, belt(NOSE_Z), NOSE_Z),
                    point(0.0, crown(NOSE_Z), NOSE_Z),
                ),
                (
                    point(side * NOSE_HALF_WIDTH, crease(NOSE_Z), FRONT),
                    point(0.0, crease(NOSE_Z), FRONT),
                ),
                (
                    point(side * NOSE_HALF_WIDTH, SILL, CHIN_Z),
                    point(0.0, SILL, CHIN_Z),
                ),
            ];
            for pair in nose_rows.windows(2) {
                self.planar(
                    &atlas.front,
                    vec![pair[0].0, pair[0].1, pair[1].0, pair[1].1],
                    front_uv,
                    -24,
                    [0.0, 0.0, 1.0],
                );
            }

            let rear_uv = |x: f32, y: f32, _: f32| {
                (
                    0.5 + x / (2.0 * NOSE_HALF_WIDTH),
                    (y - crown(TAIL_TOP_Z)) / (TAIL_BOTTOM_Y - crown(TAIL_TOP_Z)),
                )
            };
            let tail_rows = [
                (
                    point(side * NOSE_HALF_WIDTH, belt(TAIL_TOP_Z), TAIL_TOP_Z),
                    point(0.0, crown(TAIL_TOP_Z), TAIL_TOP_Z),
                ),
                (
                    point(side * NOSE_HALF_WIDTH, crease(TAIL_TOP_Z), REAR),
                    point(0.0, crease(TAIL_TOP_Z), REAR),
                ),
                (
                    point(side * NOSE_HALF_WIDTH, TAIL_BOTTOM_Y, TAIL_BOTTOM_Z),
                    point(0.0, TAIL_BOTTOM_Y, TAIL_BOTTOM_Z),
                ),
            ];
            for pair in tail_rows.windows(2) {
                self.planar(
                    &atlas.rear,
                    vec![pair[0].0, pair[0].1, pair[1].0, pair[1].1],
                    rear_uv,
                    -24,
                    [0.0, 0.0, -1.0],
                );
            }

            let bonnet_uv = |x: f32, _: f32, z: f32| {
                (0.5 + x / (2.0 * BELT_X), (NOSE_Z - z) / (NOSE_Z - SCUTTLE))
            };
            let bonnet_rows = [
                (NOSE_Z, NOSE_HALF_WIDTH),
                (BONNET_MIDDLE, BELT_X),
                (SCUTTLE, BELT_X),
            ];
            for pair in bonnet_rows.windows(2) {
                let ((front_z, front_width), (rear_z, rear_width)) = (pair[0], pair[1]);
                self.planar(
                    &atlas.bonnet,
                    vec![
                        point(0.0, crown(front_z), front_z),
                        point(side * front_width, belt(front_z), front_z),
                        point(0.0, crown(rear_z), rear_z),
                        point(side * rear_width, belt(rear_z), rear_z),
                    ],
                    bonnet_uv,
                    -24,
                    [0.0, -1.0, 0.0],
                );
            }
            self.planar(
                &atlas.bonnet,
                vec![
                    point(side * NOSE_HALF_WIDTH, belt(NOSE_Z), NOSE_Z),
                    point(side * BELT_X, belt(SIDE_FRONT), SIDE_FRONT),
                    point(side * BELT_X, belt(BONNET_MIDDLE), BONNET_MIDDLE),
                ],
                bonnet_uv,
                -24,
                [0.0, -1.0, 0.0],
            );

            let boot_uv = |x: f32, _: f32, z: f32| {
                (0.5 + x / (2.0 * BELT_X), (BOOT - z) / (BOOT - TAIL_TOP_Z))
            };
            self.planar(
                &atlas.paint,
                vec![
                    point(0.0, crown(BOOT), BOOT),
                    point(side * BELT_X, belt(BOOT), BOOT),
                    point(0.0, crown(TAIL_TOP_Z), TAIL_TOP_Z),
                    point(side * NOSE_HALF_WIDTH, belt(TAIL_TOP_Z), TAIL_TOP_Z),
                ],
                boot_uv,
                -24,
                [0.0, -1.0, 0.0],
            );
            self.planar(
                &atlas.paint,
                vec![
                    point(side * BELT_X, belt(BOOT), BOOT),
                    point(side * BELT_X, belt(SIDE_REAR), SIDE_REAR),
                    point(side * NOSE_HALF_WIDTH, belt(TAIL_TOP_Z), TAIL_TOP_Z),
                ],
                boot_uv,
                -24,
                [0.0, -1.0, 0.0],
            );
        }
    }

    fn glasshouse(&mut self, atlas: &CarAtlas) {
        let roof_edge = |side: f32, z: f32| point(side * ROOF_HALF_WIDTH, ROOF, z);
        let roof_middle = |z: f32| point(0.0, ROOF - CROWN, z);
        let belt_edge = |side: f32, z: f32| point(side * BELT_X, belt(z), z);
        let belt_middle = |z: f32| point(0.0, crown(z), z);
        for side in [-1.0f32, 1.0] {
            let right = side > 0.0;
            let windscreen = if right {
                [
                    roof_edge(side, ROOF_FRONT),
                    roof_middle(ROOF_FRONT),
                    belt_edge(side, SCUTTLE),
                    belt_middle(SCUTTLE),
                ]
            } else {
                [
                    roof_middle(ROOF_FRONT),
                    roof_edge(side, ROOF_FRONT),
                    belt_middle(SCUTTLE),
                    belt_edge(side, SCUTTLE),
                ]
            };
            self.add(
                Face::textured(
                    windscreen.to_vec(),
                    corners(&half_image(&atlas.windscreen, !right), false).to_vec(),
                    atlas.windscreen.texture,
                    -28,
                ),
                [0.0, -0.6, 1.0],
            );
            let rear_screen = if right {
                [
                    roof_middle(ROOF_REAR),
                    roof_edge(side, ROOF_REAR),
                    belt_middle(BOOT),
                    belt_edge(side, BOOT),
                ]
            } else {
                [
                    roof_edge(side, ROOF_REAR),
                    roof_middle(ROOF_REAR),
                    belt_edge(side, BOOT),
                    belt_middle(BOOT),
                ]
            };
            self.add(
                Face::textured(
                    rear_screen.to_vec(),
                    corners(&half_image(&atlas.rear_glass, right), false).to_vec(),
                    atlas.rear_glass.texture,
                    -28,
                ),
                [0.0, -0.6, -1.0],
            );
            self.add(
                Face::textured(
                    vec![
                        roof_edge(side, B_PILLAR),
                        roof_edge(side, ROOF_FRONT),
                        belt_edge(side, B_PILLAR),
                        belt_edge(side, SCUTTLE),
                    ],
                    corners(&atlas.door_glass, false).to_vec(),
                    atlas.door_glass.texture,
                    -28,
                ),
                [side, 0.0, 0.0],
            );
            self.add(
                Face::textured(
                    vec![
                        roof_edge(side, ROOF_REAR),
                        roof_edge(side, B_PILLAR),
                        belt_edge(side, BOOT),
                        belt_edge(side, B_PILLAR),
                    ],
                    corners(&atlas.quarter_glass, false).to_vec(),
                    atlas.quarter_glass.texture,
                    -28,
                ),
                [side, 0.0, 0.0],
            );
            let roof_uv = |x: f32, _: f32, z: f32| {
                (
                    0.5 + x / (2.0 * ROOF_HALF_WIDTH),
                    (ROOF_FRONT - z) / (ROOF_FRONT - ROOF_REAR),
                )
            };
            for pair in [ROOF_FRONT, B_PILLAR, ROOF_REAR].windows(2) {
                self.planar(
                    &atlas.roof,
                    vec![
                        roof_middle(pair[0]),
                        roof_edge(side, pair[0]),
                        roof_middle(pair[1]),
                        roof_edge(side, pair[1]),
                    ],
                    roof_uv,
                    -26,
                    [0.0, -1.0, 0.0],
                );
            }
        }
    }

    fn underside(&mut self) {
        self.add(
            Face::flat(
                vec![
                    point(-SILL_X, SILL, SIDE_FRONT),
                    point(SILL_X, SILL, SIDE_FRONT),
                    point(-SILL_X, SILL, SIDE_REAR),
                    point(SILL_X, SILL, SIDE_REAR),
                ],
                UNDERBODY,
                0,
            ),
            [0.0, 1.0, 0.0],
        );
    }

    fn tyres(&mut self) {
        for wheel_z in [WHEEL_Z, -WHEEL_Z] {
            for side in [-1.0f32, 1.0] {
                for segment in 0..TYRE_SEGMENTS {
                    let step = std::f32::consts::TAU / TYRE_SEGMENTS as f32;
                    let (start, end) = (segment as f32 * step, (segment + 1) as f32 * step);
                    let middle = (start + end) / 2.0;
                    let tread = |x: f32, angle: f32| {
                        point(
                            side * x,
                            WHEEL_Y - angle.sin() * WHEEL_RADIUS,
                            wheel_z + angle.cos() * WHEEL_RADIUS,
                        )
                    };
                    let mut face = Face::flat(
                        vec![
                            tread(TYRE_OUTER, start),
                            tread(TYRE_OUTER, end),
                            tread(TYRE_INNER, start),
                            tread(TYRE_INNER, end),
                        ],
                        RUBBER,
                        -22,
                    );
                    face.wheel = true;
                    self.add(face, [0.0, -middle.sin(), middle.cos()]);
                }
            }
        }
    }
}

fn side_image(atlas: &CarAtlas, side: f32) -> &Image {
    if side > 0.0 {
        &atlas.side_right
    } else {
        &atlas.side_left
    }
}

fn side_uv(side: f32, z: f32, y: f32) -> (f32, f32) {
    let along = (z - REAR) / (FRONT - REAR);
    let top = belt(z);
    let down = (y - top) / (SILL - top);
    if side > 0.0 {
        (along, down)
    } else {
        (1.0 - along, down)
    }
}

impl CarMesh {
    pub fn build(atlas: &CarAtlas) -> Self {
        let mut mesh = MeshBuilder { faces: Vec::new() };
        mesh.spot_lamps(atlas);
        mesh.mirrors(atlas);
        let (face_z, wrap_z, top, bottom) = FRONT_BUMPER;
        mesh.bumper(atlas, face_z, wrap_z, top, bottom);
        let (face_z, wrap_z, top, bottom) = REAR_BUMPER;
        mesh.bumper(atlas, face_z, wrap_z, top, bottom);
        mesh.mudflaps(atlas);
        mesh.sump_guard();
        for side in [-1.0f32, 1.0] {
            mesh.wheel_arch(atlas, side, WHEEL_Z, FRONT_ARCH);
            mesh.wheel_arch(atlas, side, -WHEEL_Z, REAR_ARCH);
        }
        mesh.glasshouse(atlas);
        mesh.nose_and_tail(atlas);
        for side in [-1.0f32, 1.0] {
            mesh.flank(atlas, side);
        }
        mesh.underside();
        mesh.tyres();
        Self {
            faces: mesh.faces,
            wheel: atlas.wheel,
        }
    }

    pub fn draw(
        &self,
        renderer: &mut Renderer,
        car: &Car,
        sun_direction: [f32; 3],
        sun: Rgb,
        ambient: Rgb,
        fog_tint: Rgb,
    ) {
        let placement = |wheel: bool| {
            if wheel && car.tumble == 0.0 {
                (car.wheel_rotation(), car.wheel_origin())
            } else if wheel {
                (car.rotation(), car.wheel_origin())
            } else {
                (car.rotation(), car.origin())
            }
        };
        let (steer_sin, steer_cos) = (car.steer * MAX_STEER).sin_cos();
        let steered = |p: Vec3i16| {
            if p.z <= 0 {
                return p;
            }
            let pivot_x = (TYRE_OUTER + TYRE_INNER) * 0.5 * (p.x as f32).signum();
            let (dx, dz) = (p.x as f32 - pivot_x, p.z as f32 - WHEEL_Z);
            Vec3i16::new(
                (pivot_x + dx * steer_cos + dz * steer_sin) as i16,
                p.y,
                (WHEEL_Z - dx * steer_sin + dz * steer_cos) as i16,
            )
        };
        let mut queue: Vec<Queued> = Vec::new();
        for wheel_pass in [false, true] {
            let (rotation, origin) = placement(wheel_pass);
            renderer.set_object(origin, rotation);
            renderer.set_lighting(rotation, sun_direction, sun, ambient);
            let wheel_bias = if wheel_pass { WHEEL_BIAS } else { 0 };
            for face in self.faces.iter().filter(|face| face.wheel == wheel_pass) {
                renderer.gte.rgbc = [face.flat[0], face.flat[1], face.flat[2], 0];
                let lit = renderer.gte.nccs(face.normal);
                let points: Vec<Point> = face
                    .points
                    .iter()
                    .zip(&face.uvs)
                    .map(|(&p, &uv)| {
                        let p = if wheel_pass { steered(p) } else { p };
                        Point::new(p, lit, uv)
                    })
                    .collect();
                let surface = match face.texture {
                    Some(texture) => Surface::textured(texture).tinted(fog_tint),
                    None => Surface::flat(),
                };
                queue.extend(Queued::new(
                    renderer,
                    points,
                    surface,
                    face.bias + wheel_bias,
                    wheel_pass,
                ));
            }
        }

        let (sin, cos) = (car.wheel_spin.sin(), car.wheel_spin.cos());
        for (x, z) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let center_z = z * WHEEL_Z;
            let outer = (x * TYRE_OUTER) as i16;
            let corner = |dy: f32, dz: f32| {
                let ry = dy * cos - dz * sin;
                let rz = dy * sin + dz * cos;
                v(
                    outer,
                    (WHEEL_Y + ry * WHEEL_RADIUS) as i16,
                    (center_z + rz * WHEEL_RADIUS) as i16,
                )
            };
            let image = &self.wheel;
            let uvs = corners(image, false);
            let order = if x < 0.0 {
                [(-1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (1.0, -1.0)]
            } else {
                [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
            };
            let normal = Vec3i16::new((x * 4096.0) as i16, 0, 0);
            renderer.gte.rgbc = [128, 128, 128, 0];
            let lit = renderer.gte.nccs(normal);
            let points: Vec<Point> = order
                .iter()
                .zip(uvs)
                .map(|(&(dy, dz), uv)| Point::new(steered(corner(dy, dz)), lit, uv))
                .collect();
            queue.extend(Queued::new(
                renderer,
                points,
                Surface::textured(image.texture),
                -30 + WHEEL_BIAS,
                true,
            ));
        }

        queue.sort_by_key(|queued| queued.depth);
        let mut placed = None;
        for queued in queue {
            if placed != Some(queued.wheel) {
                let (rotation, origin) = placement(queued.wheel);
                renderer.set_object(origin, rotation);
                placed = Some(queued.wheel);
            }
            renderer.polygon(&queued.points, queued.surface, queued.bias + CAR_BIAS, 0);
        }
    }
}

struct Queued {
    points: Vec<Point>,
    surface: Surface,
    bias: i32,
    wheel: bool,
    depth: i32,
}

impl Queued {
    fn new(
        renderer: &mut Renderer,
        points: Vec<Point>,
        surface: Surface,
        bias: i32,
        wheel: bool,
    ) -> Option<Self> {
        if renderer.backface(&points) {
            return None;
        }
        let total: i32 = points
            .iter()
            .map(|point| renderer.depth_of(point.position) as i32)
            .sum();
        let depth = total / points.len() as i32 + bias;
        Some(Self {
            points,
            surface,
            bias,
            wheel,
            depth,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_follows_nearest_road_off_road() {
        let mut failures = Vec::new();
        for seed in 1..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for origin in (100..2000).step_by(97) {
                for turn in [-2.6f32, -2.0, -1.4, -0.8, 0.8, 1.4, 2.0, 2.6] {
                    let sample = track.sample(origin);
                    let heading = sample.heading + turn;
                    let mut car = Car::new(&track);
                    car.x = sample.x;
                    car.z = sample.z;
                    car.y = sample.y;
                    car.index = origin;
                    for step in 0..400 {
                        car.x += heading.sin() * 0.5;
                        car.z += heading.cos() * 0.5;
                        car.y = track.terrain(car.x, car.z).height;
                        let road = track.surface(car.x, car.z, car.y).1;
                        car.index = car.locate(&track, road).0;
                        let Some(road) = road else {
                            continue;
                        };
                        let tracked = track.sample(car.index);
                        let tracked = (tracked.x - car.x).hypot(tracked.z - car.z);
                        if tracked > road.distance + 20.0 {
                            failures.push(format!(
                                "seed {seed} origin {origin} turn {turn} step {step}: index {} nearest {}",
                                car.index, road.index
                            ));
                            break;
                        }
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn ditches_are_rare_and_escapable() {
        let mut track = Track::new(5);
        track.ensure(3000);
        let ditched: Vec<(usize, f32)> = (0..2900)
            .flat_map(|index| [(index, -1.0f32), (index, 1.0)])
            .filter(|&(index, side)| track.ditch(index, side) > 0.5)
            .collect();
        let share = ditched.len() as f32 / 5800.0;
        assert!(share > 0.01 && share < 0.12, "{share}");
        let &(index, side) = ditched
            .iter()
            .find(|&&(index, side)| {
                (index - 5..index + 5).all(|near| {
                    track.ditch(near, side) > 0.5
                        && track.obstacle(near, side).is_none()
                        && track.side_height(near, side * (track.shoulder(near) + 6.0)) < 1.5
                })
            })
            .unwrap();
        let sample = track.sample(index);
        let lateral = side * (track.shoulder(index) + 1.8);
        let (x, z) = sample.offset(lateral);
        let mut car = Car::new(&track);
        car.x = x;
        car.z = z;
        car.index = index;
        car.y = track.terrain(x, z).height;
        car.heading = sample.heading;
        let mut furthest = 0.0f32;
        for tick in 0..240 {
            let steer = if tick < 90 { side } else { 0.0 };
            car.update(
                Controls {
                    throttle: 1.0,
                    steer,
                    handbrake: false,
                },
                &mut track,
            );
            if let Some(road) = track.terrain(car.x, car.z).road {
                furthest = furthest.max(road.distance);
            }
        }
        assert!(furthest > track.shoulder(index) + 5.0, "{furthest}");
    }

    #[test]
    fn handbrake_holds_on_a_slope() {
        let start = 10780;
        let travel = |handbrake: bool| {
            let mut track = Track::new(1);
            track.ensure(start + 200);
            let sample = track.sample(start);
            let mut car = Car::new(&track);
            car.x = sample.x;
            car.z = sample.z;
            car.reset_to_track(&track);
            let origin = (car.x, car.z);
            for _ in 0..240 {
                car.update(
                    Controls {
                        throttle: 0.0,
                        steer: 0.0,
                        handbrake,
                    },
                    &mut track,
                );
            }
            (car.x - origin.0).hypot(car.z - origin.1)
        };
        let (rolled, held) = (travel(false), travel(true));
        assert!(rolled > 1.0, "slope too gentle to test: {rolled}");
        assert!(held < 0.2, "rolled {held} m with the handbrake on");
    }

    #[test]
    fn reset_settles_wheels_and_body_at_once() {
        let track = Track::new(1);
        let mut car = Car::new(&track);
        car.slope_pitch = 0.4;
        car.slope_roll = -0.6;
        car.suspension = 0.1;
        car.tumble = 2.0;
        car.reset_to_track(&track);
        assert_eq!(
            (car.slope_pitch, car.slope_roll, car.suspension),
            (0.0, 0.0, 0.0)
        );
        assert_eq!(car.wheel_rotation().0, car.rotation().0);
    }

    #[test]
    fn can_leave_the_road_and_keep_driving() {
        for seed in 0..6u64 {
            let mut track = Track::new(seed);
            let mut car = Car::new(&track);
            let mut furthest = 0.0f32;
            let mut after_leaving = 0.0f32;
            for tick in 0..600 {
                let steering = (210..270).contains(&tick);
                let steer = if steering { -1.0 } else { 0.0 };
                car.update(
                    Controls {
                        throttle: if steering { 0.5 } else { 1.0 },
                        steer,
                        handbrake: false,
                    },
                    &mut track,
                );
                if let Some(road) = track.terrain(car.x, car.z).road {
                    furthest = furthest.max(road.distance);
                }
                if tick == 360 {
                    after_leaving = car.speed();
                }
            }
            assert!(
                furthest > 8.0,
                "seed {seed} only reached {furthest} m from the road"
            );
            assert!(after_leaving > 8.0, "seed {seed} stuck at {after_leaving}");
            car.reset_to_track(&track);
            let road = track.terrain(car.x, car.z).road.unwrap();
            assert!(road.distance < 0.5);
        }
    }

    fn drive_over(track: &mut Track, start: usize, watch: (usize, usize)) -> (usize, f32) {
        let mut car = Car::new(track);
        let sample = track.sample(start);
        car.x = sample.x;
        car.z = sample.z;
        car.y = sample.y;
        car.heading = sample.heading;
        car.index = start;
        let bend = (start..start + 12)
            .map(|index| track.sample(index).curvature.abs())
            .fold(0.004, f32::max);
        let speed = 30.0f32.min((20.0 / bend).sqrt() * 0.7);
        car.velocity = (sample.heading.sin() * speed, sample.heading.cos() * speed);
        car.vertical_speed = (track.sample(start + 1).y - sample.y) / crate::track::SAMPLE * speed;
        let (mut airborne, mut lift) = (0, 0.0f32);
        for _ in 0..400 {
            let target = track.sample(car.index + 5);
            let mut error = (target.x - car.x).atan2(target.z - car.z) - car.heading;
            while error > std::f32::consts::PI {
                error -= std::f32::consts::TAU;
            }
            while error < -std::f32::consts::PI {
                error += std::f32::consts::TAU;
            }
            let bend = (car.index..car.index + 12)
                .map(|index| track.sample(index).curvature.abs())
                .fold(0.004, f32::max);
            let target_speed = 30.0f32.min((20.0 / bend).sqrt() * 0.7);
            let controls = Controls {
                throttle: ((target_speed - car.speed()) * 0.3).clamp(-1.0, 1.0),
                steer: (error * 3.0).clamp(-1.0, 1.0),
                handbrake: false,
            };
            car.update(controls, track);
            let watching = (watch.0..=watch.1).contains(&car.index);
            if watching && car.airborne {
                airborne += 1;
            }
            if watching {
                lift = lift.max(car.vertical_speed);
            }
            if car.index > watch.1 {
                break;
            }
        }
        (airborne, lift)
    }

    fn approach(track: &Track, start: usize, speed: f32) -> Car {
        let mut car = Car::new(track);
        let sample = track.sample(start);
        car.x = sample.x;
        car.z = sample.z;
        car.y = sample.y;
        car.heading = sample.heading;
        car.index = start;
        car.velocity = (sample.heading.sin() * speed, sample.heading.cos() * speed);
        car
    }

    fn hold_speed(car: &Car, track: &Track, speed: f32) -> Controls {
        let target = track.sample(car.index + 5);
        let mut error = (target.x - car.x).atan2(target.z - car.z) - car.heading;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        Controls {
            throttle: ((speed - car.speed()) * 0.3).clamp(-1.0, 1.0),
            steer: (error * 3.0).clamp(-1.0, 1.0),
            handbrake: false,
        }
    }

    #[test]
    fn canyon_jumps_clear_at_speed_and_swallow_slow_cars() {
        let mut checked = 0;
        for seed in 0..30u64 {
            let mut track = Track::new(seed);
            track.ensure(2500);
            let Some(lip) = (100..2300).find(|&index| track.sample(index + 1).gap) else {
                continue;
            };
            let landing = (lip + 1..).find(|&index| !track.sample(index).gap).unwrap();
            let mut car = approach(&track, lip - 14, crate::track::GAP_SPEED);
            while car.index < landing + 4 {
                car.update(
                    hold_speed(&car, &track, crate::track::GAP_SPEED),
                    &mut track,
                );
            }
            let road = track.sample(car.index).y;
            assert!(
                car.y > road - 1.0,
                "seed {seed} lip {lip}: {} {road}",
                car.y
            );

            let mut car = approach(&track, lip - 2, 10.0);
            let mut deepest = 0.0f32;
            for _ in 0..120 {
                car.update(hold_speed(&car, &track, 10.0), &mut track);
                deepest = deepest.max(track.sample(car.index).y - car.y);
            }
            assert!(deepest > 4.0, "seed {seed} lip {lip}: {deepest}");
            car.reset_to_track(&track);
            assert!(car.index + 10 <= lip, "seed {seed}: reset to {}", car.index);
            let full = Controls {
                throttle: 1.0,
                steer: 0.0,
                handbrake: false,
            };
            car.velocity = (0.0, 0.0);
            let mut deepest = 0.0f32;
            for _ in 0..900 {
                if car.index >= landing + 4 {
                    break;
                }
                deepest = deepest.max(track.sample(car.index).y - car.y);
                let steer = hold_speed(&car, &track, 60.0).steer;
                car.update(Controls { steer, ..full }, &mut track);
            }
            let road = track.sample(car.index).y;
            assert!(
                car.index >= landing + 4 && car.y > road - 1.0 && deepest < 1.0,
                "seed {seed} lip {lip}: from rest dipped {deepest}, reached {} at {} vs {road}",
                car.index,
                car.y
            );
            checked += 1;
        }
        assert!(checked > 5, "{checked}");
    }

    #[test]
    fn bridges_do_not_launch_the_car() {
        let mut checked = 0;
        for seed in 0..30u64 {
            let mut track = Track::new(seed);
            track.ensure(2600);
            let Some(deck) = (60..2500)
                .find(|&index| track.is_deck(index) && track.humpback_at(index).is_none())
            else {
                continue;
            };
            let end = (deck..deck + 40)
                .find(|&index| !track.is_deck(index))
                .unwrap_or(deck);
            let (airborne, lift) = drive_over(&mut track, deck - 20, (deck - 2, end + 2));
            assert!(
                airborne < 20 && lift < 6.0,
                "seed {seed} deck {deck}: airborne {airborne} lift {lift}"
            );
            checked += 1;
        }
        assert!(checked > 3, "{checked}");
    }

    #[test]
    fn rough_ground_does_not_launch_the_car() {
        let mut track = Track::new(9);
        let mut car = Car::new(&track);
        let mut airborne_ticks = 0;
        for tick in 0..600 {
            let steer = if (200..215).contains(&tick) {
                -0.6
            } else {
                0.0
            };
            car.update(
                Controls {
                    throttle: 0.6,
                    steer,
                    handbrake: false,
                },
                &mut track,
            );
            if car.ground == Ground::Rough && car.airborne {
                airborne_ticks += 1;
            }
        }
        assert!(
            airborne_ticks < 150,
            "{airborne_ticks} airborne ticks off-road"
        );
    }

    #[test]
    fn mostly_grounded_at_speed() {
        for seed in 0..4u64 {
            let mut track = Track::new(seed);
            let mut car = Car::new(&track);
            let (mut air, mut total) = (0, 0);
            for _ in 0..3600 {
                let bend = (car.index..car.index + 12)
                    .map(|index| track.sample(index).curvature.abs())
                    .fold(0.004, f32::max);
                let look = if bend > 0.03 { 2 } else { 4 };
                let target = track.sample(car.index + look);
                let mut error = (target.x - car.x).atan2(target.z - car.z) - car.heading;
                while error > std::f32::consts::PI {
                    error -= std::f32::consts::TAU;
                }
                while error < -std::f32::consts::PI {
                    error += std::f32::consts::TAU;
                }
                let flying = track.notes.iter().any(|note| {
                    note.start <= car.index + 8
                        && note.end + 12 >= car.index
                        && matches!(
                            note.kind,
                            crate::track::NoteKind::Yumps(_)
                                | crate::track::NoteKind::Jump
                                | crate::track::NoteKind::Gap
                        )
                });
                let target_speed = 30.0f32.min((20.0 / bend).sqrt() * 0.7);
                let canyon = track.upcoming_notes(car.index, 3).any(|note| {
                    note.start <= car.index + 20 && note.kind == crate::track::NoteKind::Gap
                });
                let target_speed = if canyon {
                    crate::track::GAP_SPEED
                } else if flying {
                    target_speed.min(crate::track::YUMP_SPEED)
                } else {
                    target_speed
                };
                car.update(
                    Controls {
                        throttle: if car.speed() < target_speed { 1.0 } else { 0.0 },
                        steer: (error * 3.0).clamp(-1.0, 1.0),
                        handbrake: false,
                    },
                    &mut track,
                );
                if flying {
                    continue;
                }
                total += 1;
                if car.airborne {
                    air += 1;
                }
            }
            let fraction = air as f32 / total as f32;
            assert!(
                fraction < 0.12,
                "seed {seed} airborne {:.1}%",
                fraction * 100.0
            );
        }
    }

    #[test]
    fn steering_and_handbrake_rates() {
        for handbrake in [false, true] {
            for (label, lateral) in [("road", 0.0f32), ("rough", 9.5)] {
                for speed in [10.0f32, 20.0, 30.0] {
                    let mut track = Track::new(3);
                    track.ensure(400);
                    for sample in &mut track.samples[20..60] {
                        sample.smooth = true;
                    }
                    let mut car = Car::new(&track);
                    let start = track.sample(30);
                    let (x, z) = start.offset(lateral);
                    car.x = x;
                    car.z = z;
                    car.index = 30;
                    car.y = track.ground(30, 0.0, lateral);
                    car.heading = start.heading;
                    car.velocity = (start.forward().0 * speed, start.forward().1 * speed);
                    let course_start = car.velocity.1.atan2(car.velocity.0);
                    let heading_start = car.heading;
                    for _ in 0..30 {
                        car.update(
                            Controls {
                                throttle: 0.3,
                                steer: 1.0,
                                handbrake,
                            },
                            &mut track,
                        );
                    }
                    let course_end = car.velocity.1.atan2(car.velocity.0);
                    let yaw = (car.heading - heading_start) / 0.5;
                    let course = -(course_end - course_start) / 0.5;
                    if handbrake {
                        assert!(
                            yaw > 1.0 && course < yaw * 0.5,
                            "{label} {speed}: handbrake yaw {yaw} course {course}"
                        );
                    } else {
                        assert!(
                            (0.45..1.2).contains(&yaw) && course > 0.25,
                            "{label} {speed}: yaw {yaw} course {course}"
                        );
                    }
                }
            }
        }
    }
}
