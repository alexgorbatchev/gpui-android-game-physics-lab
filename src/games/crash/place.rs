//! Where the car stands and what a machine aims at. A finger moves and turns the car, and the
//! machine stays at its place, so that it hits another part.

use std::f32::consts::TAU;

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::{
    Crash, Field, Link, Prop, Tip, Touch, hull,
    toys::{Aim, Tool, Toy},
};
use crate::{
    crumple::{car::Car, soft::Block},
    sim::Ray,
};

/// How far the car may be moved from where it starts, in meters.
const AWAY: f32 = 2.5;
/// How far outside the car the ring around it is, and how near a finger must be to take it.
const CLEAR: f32 = 0.3;
const NEAR: f32 = 0.45;
/// A finger that goes less far than this, in points, only tapped.
const TAP: f32 = 8.0;

/// What a finger does with the car.
#[derive(Clone, Copy, Debug)]
enum Grip {
    /// From the finger to the car, at the height where it took hold.
    Slide(Vec3, f32),
    /// Which way from the car the finger was last.
    Turn(f32),
    /// The same for a car that hangs, whose ring is seen from its edge. Each has where the finger
    /// was last.
    Shift(Vec2),
    Spin(Vec2),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Held {
    grip: Grip,
    from: Vec2,
    moved: bool,
    /// Where the eye looks meanwhile. If it went along, the car would run away from the finger.
    pub gaze: Vec3,
}

/// The spot that a machine aims at, on the car as it was built: where, and which way that pushes.
pub(super) type Mark = (Vec3, Vec3);

/// How the car stands after a finger put it there: over which spot, and how far it is turned.
pub(super) type Home = (Vec3, f32);

fn level(ray: Ray, high: f32) -> Option<Vec3> {
    let far = (high - ray.from.y) / ray.along.y;
    (far > 0.0 && far < 60.0).then(|| ray.from + ray.along * far)
}

fn turned(way: Vec3) -> f32 {
    way.x.atan2(way.z)
}

/// The spot in the side, or for a winch the handle of a door.
pub(super) fn usual(car: &Car, toy: &Toy) -> Aim {
    let spot = if matches!(toy, Toy::Winch(_)) {
        vec3(0.93, 0.95, -0.16)
    } else {
        vec3(0.93, 0.75, 0.25)
    };
    let side = car.at + car.turn * car.make.figures().grow(spot);
    Aim::new(side, car.turn * Vec3::NEG_X, car)
}

/// What is hit first along a level line through `at` that goes `way`, from above for a mallet that
/// comes down on the car.
fn strikes(car: &Car, toy: &Toy, at: Vec3, way: Vec3) -> Aim {
    let top = car.reach().1.y;
    let hull = hull(car);
    let mut at = at.with_y(at.y.clamp(0.3, (top - 0.05).max(0.3)));
    let within = |at: Vec3| hull.out(at.with_y(hull.at.y), 0.0).is_some();
    // Where the line gets to the car, as far as it is still a box.
    let edge = |at: Vec3| {
        (-120..120)
            .map(|k| at + way * (k as f32 * 0.05))
            .find(|&at| within(at))
    };
    let skin = edge(at).unwrap_or_else(|| {
        // It would miss, so it takes the middle instead.
        at = car.at.with_y(at.y);
        edge(at).unwrap_or(at)
    });
    let shot = &car.moment;
    let falls = matches!(toy, Toy::Arm(arm) if arm.tool == Tool::Mallet) && at.y > 0.6 * top;
    let spot = if falls {
        let over = if within(at) { at } else { skin + way * 0.5 };
        let hit = shot.pick(over.with_y(top + 1.0), Vec3::NEG_Y, 0.13);
        hit.map(|(_, hit)| over.with_y(hit.y))
    } else {
        let hits = [0.0, -0.1, 0.1, -0.2, 0.2].iter().find_map(|by| {
            let from = skin - way * 3.0 + Vec3::Y * by;
            shot.pick(from, way, 0.13)
        });
        // Not through a hole to the other side, nor at a part that hangs far out.
        hits.map(|(_, hit)| skin + way * (hit - skin).dot(way).clamp(-0.6, 0.5))
    };
    Aim {
        at: spot.unwrap_or(skin),
        way,
        top,
    }
}

impl Crash {
    /// Remembers what the player aims at, by the spot on the car.
    pub(super) fn target(&mut self, aim: Aim) {
        let car = &self.cars[0];
        let back = car.turn.inverse();
        self.aim = aim;
        self.mark = Some((back * (aim.at - car.at), back * aim.way));
        self.framed = (car.at, car.turn);
    }

    /// Aims at the same spot on the car again, wherever that is by now.
    pub(super) fn follow(&mut self) {
        if !self.toy.aims() || !self.toy.waits() || self.held.is_some() {
            return;
        }
        let car = &self.cars[0];
        let (at, turn) = self.framed;
        if at.distance(car.at) < 0.01 && turn.angle_between(car.turn) < 0.01 {
            return;
        }
        self.framed = (car.at, car.turn);
        self.aim = self.again(self.aim.way);
    }

    /// The marked spot as it is now, hit from there if the car does not say which way.
    pub(super) fn again(&self, way: Vec3) -> Aim {
        let car = &self.cars[0];
        let Some((at, faces)) = self.mark else {
            return usual(car, &self.toy);
        };
        let faces = (car.turn * faces).with_y(0.0);
        let way = if faces.length() > 0.5 {
            faces.normalize()
        } else {
            way
        };
        strikes(car, &self.toy, car.at + car.turn * at, way)
    }

    /// Whether the player can put the car somewhere else in this scene, and whether now.
    pub(super) fn movable(&self) -> bool {
        self.toy.aims() || matches!(self.toy, Toy::Drop(_) | Toy::Press(_))
    }

    pub(super) fn ready(&self) -> bool {
        self.moving && self.movable() && self.toy.waits() && self.tape.past.is_none()
    }

    /// The ring around the car: its middle and how large it is.
    fn ring(&self) -> (Vec3, f32) {
        let car = &self.cars[0];
        let size = car.make.figures().size;
        let high = if matches!(self.toy, Toy::Drop(_)) {
            car.low()
        } else {
            0.0
        };
        let middle = car.at.with_y(high.max(0.0) + 0.03);
        (middle, size.x.hypot(size.z) + CLEAR)
    }

    /// Shows the ring, with a handle ahead of the car and one behind it.
    pub(super) fn handles(&self) -> Vec<(Vec3, Vec3, f32, Link)> {
        /// Of how many pieces it is.
        const PIECES: usize = 56;
        if !self.ready() {
            return Vec::new();
        }
        let (middle, r) = self.ring();
        let faces = turned(self.cars[0].turn * Vec3::Z);
        let at = |angle: f32| middle + vec3(angle.sin(), 0.0, angle.cos()) * r;
        let step = TAU / PIECES as f32;
        let ring = (0..PIECES).map(|k| {
            let angle = faces + k as f32 * step;
            (at(angle), at(angle + step), 0.022, Link::Yellow)
        });
        let grips = [0.0, TAU / 2.0].into_iter().flat_map(|by| {
            let angle = faces + by;
            [-1.0, 0.0].map(|k| {
                let from = angle + k * 0.09;
                (at(from), at(from + 0.09), 0.07, Link::Yellow)
            })
        });
        ring.chain(grips).collect()
    }

    /// What a finger does while the car can be moved. Gives whether it does anything.
    pub(super) fn lead(&mut self, tip: Tip, touch: Touch, field: &mut Field) -> bool {
        if touch == Touch::Press {
            if !self.ready() {
                return false;
            }
            let (middle, r) = self.ring();
            let hangs = matches!(self.toy, Toy::Drop(_));
            let far = |at: Vec3| at.distance(tip.ray.from);
            let ring = level(tip.ray, middle.y).filter(|at| {
                (at.distance(middle) - r).abs() < NEAR && at.distance(middle) > r * 0.8
            });
            let car = self.cars[0].moment.pick(tip.ray.from, tip.ray.along, 0.13);
            let grip = match (ring, car) {
                (_, Some(_)) if hangs => Grip::Shift(tip.at),
                _ if hangs => {
                    let near = tip.camera.project(middle).zip(tip.camera.span(middle, r));
                    let near = near.is_some_and(|(at, span)| {
                        let off = (tip.at - at).abs();
                        off.x < span + 24.0 && off.y < 40.0
                    });
                    if !near {
                        return false;
                    }
                    Grip::Spin(tip.at)
                }
                (Some(ring), car) if car.is_none_or(|(_, at)| far(ring) < far(at)) => {
                    Grip::Turn(turned(ring - middle))
                }
                (_, Some((_, at))) => Grip::Slide(self.cars[0].at - at, at.y),
                _ => return false,
            };
            self.held = Some(Held {
                grip,
                from: tip.at,
                moved: false,
                gaze: self.stage().0 + self.lag,
            });
            return true;
        }
        let Some(mut held) = self.held else {
            return false;
        };
        held.moved |= held.from.distance(tip.at) > TAP;
        self.held = Some(held);
        if touch == Touch::Move {
            if held.moved {
                self.pull(tip, held, field);
            }
            return true;
        }
        self.held = None;
        if held.moved {
            self.land();
        } else if touch == Touch::Lift {
            self.aim_at(tip);
        }
        true
    }

    fn pull(&mut self, tip: Tip, mut held: Held, field: &mut Field) {
        let (middle, _) = self.ring();
        let car = &self.cars[0];
        // Points to a meter at the car.
        let scale = tip.camera.span(middle, 1.0).unwrap_or(40.0).max(1.0);
        let (to, by) = match &mut held.grip {
            Grip::Shift(last) => {
                let by = (tip.at - std::mem::replace(last, tip.at)) / scale;
                let ahead = (middle - tip.ray.from)
                    .with_y(0.0)
                    .normalize_or(Vec3::NEG_Z);
                let to = car.at + ahead.cross(Vec3::Y) * by.x - ahead * by.y;
                (to, 0.0)
            }
            Grip::Spin(last) => {
                let by = (tip.at - std::mem::replace(last, tip.at)) / scale;
                (car.at, by.x / 1.6)
            }
            Grip::Slide(off, high) => {
                let Some(at) = level(tip.ray, *high) else {
                    return;
                };
                let most = if matches!(self.toy, Toy::Press(_)) {
                    AWAY / 2.0
                } else {
                    AWAY
                };
                let to = (at + *off).with_y(0.0).clamp_length_max(most);
                (to.with_y(car.at.y), 0.0)
            }
            Grip::Turn(last) => {
                let Some(at) = level(tip.ray, middle.y) else {
                    return;
                };
                let now = turned(at - middle);
                (car.at, now - std::mem::replace(last, now))
            }
        };
        self.held = Some(held);
        let turn = Quat::from_rotation_y(by);
        if let Toy::Drop(drop) = &mut self.toy {
            let spot = drop.spot + (to - car.at);
            drop.spot = spot.with_y(0.0).clamp_length_max(AWAY);
            drop.yaw += by;
            drop.led = true;
        } else {
            let turn = (turn * car.turn).normalize();
            // It slides along what it runs into.
            let ways = [to, car.at.with_x(to.x), car.at.with_z(to.z)];
            let free = ways.into_iter().find(|&at| !self.stuck(at, turn, field));
            let Some(to) = free else { return };
            let way = self.aim.way;
            let at = self.aim.at;
            let car = &mut self.cars[0];
            car.unclamp();
            car.carry(to, turn);
            car.asleep = true;
            if let Toy::Winch(winch) = &mut self.toy {
                winch.under = (to, turn);
            }
            if self.toy.aims() {
                let aim = strikes(&self.cars[0], &self.toy, at, way);
                self.target(aim);
            }
        }
        self.begun = true;
        self.closeup = None;
    }

    /// Whether the car would stand in something that nothing moves.
    fn stuck(&self, at: Vec3, turn: Quat, field: &Field) -> bool {
        let size = self.make.figures().size;
        let (blocks, bodies) = self.blocks(field);
        let firm = |(block, k): &(&Block, &usize)| {
            block.light == 0.0 && !matches!(self.props[**k], Prop::Plate | Prop::Crown)
        };
        let firm: Vec<&Block> = blocks
            .iter()
            .zip(&bodies)
            .filter(firm)
            .map(|(block, _)| block)
            .collect();
        const SPOTS: i32 = 14;
        let mut rim = (-SPOTS..=SPOTS).flat_map(|k| {
            let share = k as f32 / SPOTS as f32;
            [
                vec3(size.x, 0.6, share * size.z),
                vec3(-size.x, 0.6, share * size.z),
                vec3(share * size.x, 0.6, size.z),
                vec3(share * size.x, 0.6, -size.z),
            ]
        });
        rim.any(|spot| {
            let spot = at + turn * spot;
            firm.iter().any(|block| block.out(spot, 0.03).is_some())
        })
    }

    /// The finger let go of the car, which stands there from now on, after a repair as well.
    fn land(&mut self) {
        if let Toy::Drop(drop) = &mut self.toy {
            drop.led = false;
            return;
        }
        let car = &mut self.cars[0];
        car.wake();
        if matches!(self.toy, Toy::Winch(_)) {
            car.clamp();
        }
        self.home = Some((car.at, turned(car.turn * Vec3::Z)));
    }
}
