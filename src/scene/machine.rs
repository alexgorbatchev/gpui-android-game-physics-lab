//! A contraption where each part sets off the next, from a swinging hammer to a box that lights
//! a bulb. Everything moves by falling, rolling, pushing and being hit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::{BRASS, Body, DRAG, Joint, Layer, PALE, RUBBER, Recipe, STEEL, STONE, Shape, WOOD};
use crate::works::{Does, Gadget, Look, Prop, Wire, Works};

/// How much room it takes, in meters.
pub const HEIGHT: f32 = 15.5;

/// Half as thick as a shelf.
const SHELF: f32 = 0.06;

/// For what must not bounce off course, however bouncy the tweaks make the rest.
const TAME: Option<f32> = Some(0.1);

struct Maker<'a> {
    recipe: &'a mut Recipe,
    works: Works,
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn block(x: f32, y: f32) -> Shape {
    Shape::Cuboid(Vec3::new(x, y, 1.0))
}

impl Maker<'_> {
    fn add(&mut self, body: Body) -> usize {
        self.recipe.bodies.push(body);
        self.recipe.bodies.len() - 1
    }

    fn body(&mut self, shape: Shape, at: Vec2, color: u8) -> Body {
        Body {
            color,
            ..Body::new(shape, at.extend(0.0))
        }
    }

    fn fixed(&mut self, shape: Shape, at: Vec2, color: u8) -> usize {
        let body = self.body(shape, at, color);
        self.add(Body {
            fixed: true,
            ..body
        })
    }

    /// A plank whose upper side runs from `a` to `b`, which is to its right.
    fn shelf(&mut self, a: Vec2, b: Vec2, color: u8) -> usize {
        let along = b - a;
        let middle = (a + b) / 2.0 - along.normalize().perp() * SHELF;
        let shelf = self.fixed(block(along.length() / 2.0, SHELF), middle, color);
        self.recipe.bodies[shelf].turn = Quat::from_rotation_z(along.to_angle());
        shelf
    }

    /// A wall `x` from the middle, between two heights.
    fn wall(&mut self, x: f32, low: f32, high: f32, color: u8) -> usize {
        let half = (high - low) / 2.0;
        self.fixed(block(SHELF, half), v(x, low + half), color)
    }

    fn hinge(&mut self, a: usize, b: usize, at: Vec2) -> usize {
        self.recipe.joints.push(Joint {
            a,
            b,
            anchor: at.extend(0.0),
            limits: None,
            slide: None,
            axis: None,
            hold: 0.0,
        });
        self.recipe.joints.len() - 1
    }

    /// A pin in the wall behind, to hang things from.
    fn pin(&mut self, at: Vec2) -> usize {
        let pin = self.fixed(Shape::Ball(0.05), at, STEEL);
        self.recipe.bodies[pin].layer = Layer::Ghost;
        pin
    }

    /// Something that turns about its middle.
    fn axle(&mut self, body: Body) -> usize {
        let at = body.at.truncate();
        let pin = self.pin(at);
        let wheel = self.add(body);
        let hinge = self.hinge(pin, wheel, at);
        // Enough friction to stand still until something pushes.
        self.recipe.joints[hinge].hold = 0.06;
        wheel
    }

    fn prop(&mut self, look: Look, body: Option<usize>, at: Vec2, gadget: Option<usize>) {
        self.works.props.push(Prop {
            look,
            body,
            at,
            angle: 0.0,
            gadget,
        });
    }

    fn gadget(&mut self, does: Does, power: Option<usize>) -> usize {
        self.works.gadgets.push(Gadget::new(does, power));
        self.works.gadgets.len() - 1
    }

    fn wire(&mut self, from: usize, points: &[Vec2]) {
        let points = points.to_vec();
        self.works.wires.push(Wire { points, from });
    }

    /// A barrel with a piston at its bottom that starts at `at` and shoots toward `angle`.
    /// Its left side, looking that way, is open in front of the piston as far as `open` meters.
    fn launcher(&mut self, at: Vec2, angle: f32, long: f32, open: f32, speed: f32) {
        let way = Vec2::from_angle(angle);
        let turn = Quat::from_rotation_z(angle);
        let (half, stroke) = (v(0.1, 0.23), 0.6);
        let bore = 0.26;
        // The gap is in front of the piston, so that nothing falls in behind it.
        for (side, from, to) in [(-1.0, -0.35, long), (1.0, -0.35, 0.12), (1.0, open, long)] {
            let middle = at + way * (from + to) / 2.0 + way.perp() * side * (bore + SHELF);
            let wall = self.fixed(block((to - from) / 2.0, SHELF), middle, STEEL);
            self.recipe.bodies[wall].turn = turn;
            self.recipe.bodies[wall].bounce = TAME;
        }
        let back = self.fixed(block(SHELF, bore + SHELF * 2.0), at - way * 0.41, STEEL);
        self.recipe.bodies[back].turn = turn;
        let piston = self.body(block(half.x, half.y), at, 1);
        let density = 3.0;
        let piston = self.add(Body {
            turn,
            grip: 0.0,
            bounce: TAME,
            ..piston.density(density)
        });
        let slide = self.hinge(back, piston, at);
        // Enough for itself and a ball to be at full speed halfway.
        let mass = half.x * half.y * 4.0 * density + 0.4;
        let push = mass * speed * speed / stroke;
        let joint = &mut self.recipe.joints[slide];
        joint.slide = Some(way.extend(0.0));
        joint.limits = Some((0.0, stroke));
        joint.hold = push;
        let gadget = self.gadget(
            Does::Launcher {
                piston,
                slide,
                way: way.extend(0.0),
                stroke,
                speed,
                push,
            },
            None,
        );
        self.prop(
            Look::Spring(at, 0.35),
            Some(piston),
            Vec2::ZERO,
            Some(gadget),
        );
    }

    /// A rope of links along `path`, tied to a body at each end.
    fn rope(&mut self, from: usize, to: usize, path: &[Vec2]) {
        let length: f32 = path.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let count = (length / 0.2).round() as usize;
        let spot = |k: usize| {
            let mut left = length * k as f32 / count as f32;
            for pair in path.windows(2) {
                let step = pair[0].distance(pair[1]);
                if left <= step + 1e-3 {
                    return pair[0].lerp(pair[1], left / step);
                }
                left -= step;
            }
            path[path.len() - 1]
        };
        let mut last = from;
        for k in 0..count {
            let (a, b) = (spot(k), spot(k + 1));
            let shape = Shape::Capsule(a.distance(b) / 2.0, 0.035);
            let mut link = self.body(shape, (a + b) / 2.0, PALE);
            link.turn = Quat::from_rotation_z((b - a).to_angle() - FRAC_PI_2);
            link.layer = Layer::Back;
            link.density = 1.5;
            link.drag = DRAG;
            let link = self.add(link);
            self.hinge(last, link, a);
            last = link;
        }
        self.hinge(last, to, path[path.len() - 1]);
    }
}

pub fn build(recipe: &mut Recipe, count: usize) {
    let mut make = Maker {
        recipe,
        works: Works::default(),
    };
    topple(&mut make);
    hoist(&mut make);
    hopper(&mut make, (count / 5).clamp(14, 48));
    let last = gears(&mut make);
    belt(&mut make, last);
    ramps(&mut make);
    pegs(&mut make);
    let plate = crates(&mut make);
    stairs(&mut make, plate);
    finish(&mut make);
    let works = make.works;
    recipe.works = Some(works);
}

/// The top shelf, in meters above the floor.
const TOP: f32 = 13.55;

/// A hammer swings into dominoes, and the last one pushes a ball off the shelf.
fn topple(make: &mut Maker) {
    make.shelf(v(-3.6, TOP), v(2.2, TOP), WOOD);
    // Once pushed this far, the ball rolls off.
    make.shelf(v(2.2, TOP), v(2.8, TOP - 0.13), WOOD);
    let pivot = v(-3.35, 15.2);
    let length = 1.13;
    let out = Vec2::from_angle(3.2);
    let pin = make.fixed(Shape::Ball(0.1), pivot, STEEL);
    make.recipe.bodies[pin].layer = Layer::Ghost;
    let shape = Shape::Capsule(length / 2.0, 0.05);
    let mut rod = make.body(shape, pivot + out * length / 2.0, STEEL);
    rod.turn = Quat::from_rotation_z(out.to_angle() - FRAC_PI_2);
    rod.layer = Layer::Ghost;
    rod.drag = DRAG;
    let rod = make.add(rod);
    let head = make.body(Shape::Ball(0.27), pivot + out * length, STEEL);
    let head = make.add(Body {
        drag: DRAG,
        ..head.density(4.0)
    });
    make.hinge(pin, rod, pivot);
    make.hinge(rod, head, pivot + out * length);
    make.hinge(pin, head, pivot);

    let half = v(0.06, 0.4);
    for k in 0..12 {
        let at = v(-2.95 + k as f32 * 0.43, TOP + half.y);
        let tile = make.body(block(half.x, half.y), at, k % 6);
        let tile = make.add(Body {
            grip: 0.4,
            ..tile.density(5.0)
        });
        make.prop(Look::Dots(k % 6 + 1), Some(tile), Vec2::ZERO, None);
    }
    let ball = make.body(Shape::Ball(0.25), v(2.12, TOP + 0.25), 1);
    make.add(Body {
        grip: 0.3,
        ..ball.density(12.0)
    });
}

/// Where the gate of the hopper is.
const GATE: f32 = 0.2;

/// The ball lands in a bucket, whose rope runs over two pulleys and lifts the gate.
fn hoist(make: &mut Maker) {
    let (at, drop) = (v(3.42, 12.55), 0.75);
    let cup = make.body(Shape::Cup(0.45, 0.36), at, BRASS);
    let bucket = make.add(Body {
        drag: DRAG,
        ..cup.density(1.0)
    });
    make.prop(Look::Handle(0.45, drop), Some(bucket), Vec2::ZERO, None);
    let half = 0.35;
    let plate = v(GATE, 11.98 + half);
    let gate = make.body(block(0.07, half), plate, STEEL);
    let gate = make.add(Body {
        grip: 0.0,
        ..gate.density(5.0)
    });
    let frame = make.pin(v(GATE, 13.2));
    let slide = make.hinge(frame, gate, plate);
    make.recipe.joints[slide].slide = Some(Vec3::Y);
    make.recipe.joints[slide].limits = Some((0.0, 0.85));

    let r = 0.28;
    let top = 14.85;
    for x in [at.x - r, GATE + r] {
        let wheel = make.body(Shape::Ball(r), v(x, top), BRASS);
        make.axle(Body {
            layer: Layer::Back,
            ..wheel.density(0.5)
        });
    }
    // Around each wheel by its middle line, a little outside the rim.
    let round = r + 0.045;
    let arc = |x: f32, from: f32, to: f32| {
        (0..=4)
            .map(move |k| v(x, top) + Vec2::from_angle(from + (to - from) * k as f32 / 4.0) * round)
    };
    let mut path = vec![at + Vec2::Y * drop];
    path.extend(arc(at.x - r, 0.0, FRAC_PI_2));
    path.extend(arc(GATE + r, FRAC_PI_2, PI));
    path.push(plate + Vec2::Y * half);
    make.rope(bucket, gate, &path);
}

/// Marbles wait behind the gate.
fn hopper(make: &mut Maker, count: usize) {
    let (a, b) = (v(-4.98, 12.95), v(0.75, 11.85));
    make.shelf(a, b, WOOD);
    make.wall(GATE - 0.2, 12.7, TOP - SHELF * 2.0, WOOD);
    // Sends them down on the near side of the mill.
    make.wall(1.32, 11.5, 12.3, WOOD);
    let r = 0.13;
    for k in 0..count {
        // Slanted columns, from the gate back.
        let (column, row) = (k / 4, k % 4);
        let x = -0.2 - column as f32 * 0.28 - (row % 2) as f32 * 0.05;
        let floor = a.lerp(b, (x - a.x) / (b.x - a.x)).y;
        let at = v(x, floor + r + 0.02 + row as f32 * (r * 2.0 + 0.01));
        if at.y > TOP - SHELF * 2.0 - r {
            continue;
        }
        let marble = make.body(Shape::Ball(r), at, (k % 6) as u8);
        make.add(Body {
            grip: 0.2,
            ..marble.density(3.0)
        });
    }
}

/// The marbles turn a mill, which turns a row of gears. Gives the last one.
fn gears(make: &mut Maker) -> usize {
    let mill = v(1.6, 10.2);
    let first = 9;
    // Each gear: its teeth, which way it lies from the last one, and its color.
    let train = [
        (13, PI, BRASS),
        (8, 2.6, STEEL),
        (12, 3.45, BRASS),
        (9, 3.85, STEEL),
    ];
    let shape = Shape::Gear(first, 8, 0.95);
    let wheel = make.body(shape, mill, STEEL);
    let mut wheel = make.axle(Body {
        grip: 0.3,
        ..wheel.density(0.4)
    });
    let (mut at, mut teeth, mut turn) = (mill, first, 0.0_f32);
    for (k, (next, toward, color)) in train.into_iter().enumerate() {
        let way = Vec2::from_angle(toward);
        at += way * (Shape::pitch(teeth) + Shape::pitch(next) + 0.01);
        // A tooth of one meets a gap of the other.
        let phase = (toward - turn) * f32::from(teeth) / TAU;
        turn = toward + PI - (0.5 - phase) * TAU / f32::from(next);
        teeth = next;
        let last = k == 3;
        if last {
            // One of the bars that kick the ball starts near the top. Whole teeth keep the gears
            // in mesh.
            let tooth = TAU / f32::from(next);
            turn += ((2.6 - turn) / tooth).round() * tooth;
        }
        let shape = Shape::Gear(next, if last { 2 } else { 0 }, if last { 0.8 } else { 0.0 });
        let mut gear = make.body(shape, at, color).density(0.4);
        gear.turn = Quat::from_rotation_z(turn);
        wheel = make.axle(gear);
    }
    // The ball it kicks, on a shelf of its own.
    let shelf = at.y - 0.98;
    let perch = make.shelf(v(at.x - 0.3, shelf), v(at.x + 0.45, shelf + 0.05), WOOD);
    make.recipe.bodies[perch].bounce = TAME;
    make.fixed(Shape::Ball(0.05), v(at.x - 0.14, shelf + 0.01), WOOD);
    wheel
}

/// How high the upper side of the belt is.
const BELT: f32 = 7.75;

/// The last gear drives a belt, which drops the ball into a launcher.
fn belt(make: &mut Maker, gear: usize) {
    let (left, right, r) = (-4.45, -2.25, 0.17);
    let half = (right - left) / 2.0 - r;
    let middle = v((left + right) / 2.0, BELT - r);
    let belt = make.fixed(Shape::Capsule(half, r), middle, RUBBER);
    let body = &mut make.recipe.bodies[belt];
    body.turn = Quat::from_rotation_z(FRAC_PI_2);
    body.grip = 1.6;
    body.bounce = TAME;
    let reach = 0.5;
    let gadget = make.gadget(Does::Belt { belt, gear, reach }, None);
    make.prop(Look::Belt(half, r), Some(belt), Vec2::ZERO, Some(gadget));
    let last = make.works.props.len() - 1;
    make.works.props[last].angle = -FRAC_PI_2;
    let hub = make.recipe.bodies[gear].at.truncate();
    let strap = Look::Strap(v(left + r, BELT - r), 0.22, 0.13);
    make.prop(strap, None, hub, None);

    make.launcher(v(-1.2, 4.75), FRAC_PI_2 + 0.262, 0.8, 0.0, 5.6);
    // A funnel for what falls off the belt.
    make.shelf(v(-1.98, 5.8), v(-1.72, 5.5), WOOD);
    make.shelf(v(-1.08, 5.6), v(-0.66, 6.0), WOOD);
}

/// The middle of the rim of the basket.
const BASKET: Vec2 = Vec2::new(-2.75, 6.25);

/// The ball lands in a basket and rolls down three ramps into another launcher.
fn ramps(make: &mut Maker) {
    let x = BASKET.x;
    make.shelf(v(x - 0.8, BASKET.y), v(x - 0.3, BASKET.y - 0.6), WOOD);
    make.shelf(
        v(x + 0.3, BASKET.y - 0.6),
        v(x + 0.65, BASKET.y - 0.18),
        WOOD,
    );
    make.shelf(v(-4.15, 4.8), v(-2.0, 5.06), WOOD);
    make.wall(-2.0, 5.06, BASKET.y - 0.45, WOOD);
    make.shelf(v(-4.98, 4.25), v(-2.75, 3.95), WOOD);
    make.wall(-1.94, 3.2, 4.4, WOOD);
    make.shelf(v(-3.65, 3.0), v(-2.0, 3.28), WOOD);
    make.shelf(v(-4.98, 1.75), v(-1.44, 1.75), STONE);
    make.wall(-4.64, 1.75, 3.2, STONE);
    for (x, high) in [(-3.9, 1.85), (-2.7, 2.1)] {
        make.wall(x, 1.75, high, STONE);
    }
    // Steers the ball in front of the piston.
    make.shelf(v(-4.6, 3.1), v(-4.13, 2.62), WOOD);
    make.launcher(v(-4.25, 2.2), 0.2, 1.9, 0.75, 12.0);
    let ball = make.body(Shape::Ball(0.2), v(-3.6, 8.59 + 0.23), 2);
    make.add(Body {
        bounce: TAME,
        grip: 0.5,
        ..ball.density(3.0)
    });
}

/// Under the mill, the marbles rattle down between pegs and into a bin.
fn pegs(make: &mut Maker) {
    make.wall(-0.6, 4.2, 9.5, WOOD);
    make.wall(4.1, 1.25, 15.1, WOOD);
    // Pinwheels, which the marbles turn as they pass.
    let spinners = [v(0.4, 7.95), v(1.95, 7.35), v(3.2, 8.1)];
    for (k, at) in spinners.into_iter().enumerate() {
        let wheel = make.body(Shape::Gear(4, 4, 0.4), at, [1, 3, 4][k]);
        make.axle(wheel.density(0.3));
    }
    for row in 0..5 {
        let odd = (row % 2) as f32;
        for k in 0..6 {
            let at = v(-0.15 + odd * 0.42 + k as f32 * 0.84, 8.6 - row as f32 * 0.5);
            if (0.1..3.9).contains(&at.x) && spinners.iter().all(|spot| spot.distance(at) > 0.6) {
                make.fixed(Shape::Ball(0.07), at, BRASS);
            }
        }
    }
    make.shelf(v(0.1, 4.95), v(4.04, 5.85), WOOD);
}

/// The ball flies over the bin into a stack of crates, which hit a plate on the wall.
/// Gives the plate.
fn crates(make: &mut Maker) -> usize {
    let floor = 1.5;
    make.shelf(v(-1.56, floor), v(4.04, floor), STONE);
    for x in [-1.5, 1.3] {
        make.wall(x, floor, floor + 0.95, STONE);
    }
    let half = 0.21;
    for column in 0..3 {
        for row in 0..5 {
            let at = v(
                2.2 + column as f32 * (half * 2.0 + 0.01),
                floor + half + row as f32 * (half * 2.0 + 0.002),
            );
            let crate_ = make.body(block(half, half), at, WOOD);
            let crate_ = make.add(crate_.density(0.35));
            make.prop(Look::Crate(half), Some(crate_), Vec2::ZERO, None);
        }
    }
    let half = v(0.07, 1.1);
    let plate = make.fixed(block(half.x, half.y), v(3.97, 2.75), 1);
    let gadget = make.gadget(Does::Button { plate }, None);
    make.prop(
        Look::Target(half.x, half.y),
        Some(plate),
        Vec2::ZERO,
        Some(gadget),
    );
    gadget
}

/// The plate unlatches a hatch at the top, and a heavy ball comes down a flight of steps.
fn stairs(make: &mut Maker, plate: usize) {
    let (left, right, top) = (4.16, 4.98, 14.2);
    let pin = make.pin(v(right - 0.02, top));
    let half = (right - left) / 2.0 - 0.03;
    let hatch = make.body(block(half, 0.05), v(right - 0.02 - half, top), STEEL);
    let hatch = make.add(hatch);
    let hinge = make.hinge(pin, hatch, v(right - 0.02, top));
    make.recipe.joints[hinge].limits = Some((0.0, 0.0));
    make.gadget(Does::Hatch { hinge }, Some(plate));
    make.wire(
        plate,
        &[v(3.97, 3.35), v(3.97, top + 0.1), v(left, top + 0.1)],
    );
    let ball = make.body(Shape::Ball(0.17), v(4.55, top + 0.23), 4);
    make.add(Body {
        drag: 0.15,
        ..ball.density(8.0)
    });
    for k in 0..14 {
        let y = 12.7 - k as f32 * 0.82;
        if k % 2 == 0 {
            make.shelf(v(left, y + 0.12), v(left + 0.35, y), WOOD);
        } else {
            make.shelf(v(right - 0.35, y), v(right, y + 0.12), WOOD);
        }
    }
}

/// The ball knocks over dominoes, each larger than the last, and the largest one hits the box
/// that lights the bulb.
fn finish(make: &mut Maker) {
    make.shelf(v(0.0, 0.01), v(4.98, 0.6), WOOD);
    let floor = 0.1;
    let mut x = -0.6;
    for k in 0..6_u8 {
        let half = 0.18 * 1.22_f32.powi(k.into());
        let tile = make.body(block(half * 0.17, half), v(x, half + floor), k);
        let tile = make.add(Body {
            grip: 1.2,
            ..tile.density(3.0)
        });
        make.prop(Look::Dots(k + 1), Some(tile), Vec2::ZERO, None);
        x -= half * 1.15 + 0.06;
    }
    let half = v(0.3, 0.4);
    let plate = make.fixed(block(half.x, half.y), v(x - 0.25, half.y + floor), 1);
    let hit = make.gadget(Does::Button { plate }, None);
    make.prop(
        Look::Target(half.x, half.y),
        Some(plate),
        Vec2::ZERO,
        Some(hit),
    );
    let bulb = make.gadget(Does::Bulb, Some(hit));
    let at = v(-4.3, 0.95);
    make.wire(hit, &[v(x - 0.25, 0.12), v(at.x, 0.12)]);
    make.prop(Look::Bulb(0.42), None, at, Some(bulb));
}
