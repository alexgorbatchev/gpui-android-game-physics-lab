//! A contraption where each part sets off the next, from a swinging hammer down to fireworks.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::{BRASS, Body, Joint, Layer, PALE, RUBBER, Recipe, STEEL, STONE, Shape, WOOD};
use crate::works::{Act, Cue, Line, Look, Prop, Rocket, When, Works};

/// How much room it takes, in meters.
pub const HEIGHT: f32 = 15.5;

/// Half as thick as a shelf.
const SHELF: f32 = 0.06;

/// For what must not bounce off course, however bouncy the tweaks make the rest.
const TAME: Option<f32> = Some(0.1);

struct Maker<'a> {
    recipe: &'a mut Recipe,
    cues: Vec<Cue>,
    lines: Vec<Line>,
    props: Vec<Prop>,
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

    fn prop(&mut self, look: Look, body: Option<usize>, at: Vec2, angle: f32) -> usize {
        self.props.push(Prop {
            look,
            body,
            at,
            angle,
            on: None,
        });
        self.props.len() - 1
    }

    fn line(&mut self, points: &[Vec2], speed: f32, wire: bool) -> usize {
        self.lines.push(Line {
            points: points.to_vec(),
            speed,
            wire,
            burnt: None,
        });
        self.lines.len() - 1
    }

    fn cue(&mut self, when: When, wait: f32, acts: &[Act]) -> usize {
        self.cues.push(Cue {
            when,
            after: None,
            wait,
            acts: acts.to_vec(),
        });
        self.cues.len() - 1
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
        cues: Vec::new(),
        lines: Vec::new(),
        props: Vec::new(),
    };
    topple(&mut make);
    hoist(&mut make);
    hopper(&mut make, (count / 5).clamp(14, 48));
    let mill = gears(&mut make);
    belt(&mut make, mill);
    let fuse = basket(&mut make);
    pegs(&mut make);
    let target = cannon(&mut make, fuse);
    let wire = balloons(&mut make, target);
    let (rockets, gone) = finale(&mut make, wire);
    let Maker {
        cues, lines, props, ..
    } = make;
    recipe.works = Some(Works::new(cues, lines, props, rockets, gone));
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
    let rod = make.add(rod);
    let head = make.body(Shape::Ball(0.27), pivot + out * length, STEEL);
    let head = make.add(head.density(4.0));
    let held = make.hinge(pin, rod, pivot);
    make.recipe.joints[held].hold = 400.0;
    make.hinge(rod, head, pivot + out * length);
    make.hinge(pin, head, pivot);
    make.cue(When::Start, 0.8, &[Act::Release(held)]);

    let half = v(0.06, 0.4);
    for k in 0..12 {
        let at = v(-2.95 + k as f32 * 0.43, TOP + half.y);
        let tile = make.body(block(half.x, half.y), at, k % 6);
        let tile = make.add(Body {
            grip: 0.5,
            ..tile.density(5.0)
        });
        make.prop(Look::Dots(k % 6 + 1), Some(tile), Vec2::ZERO, 0.0);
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
    let bucket = make.add(cup.density(1.0));
    make.prop(Look::Handle(0.45, drop), Some(bucket), Vec2::ZERO, 0.0);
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

/// The marbles turn a mill, which turns a row of gears.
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
    let wheel = make.axle(Body {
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
        make.axle(gear);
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

/// A generator on the mill runs a belt, which drops the ball on a trampoline.
fn belt(make: &mut Maker, mill: usize) {
    let (left, right, r) = (-4.45, -2.25, 0.17);
    let half = (right - left) / 2.0 - r;
    let middle = v((left + right) / 2.0, BELT - r);
    let belt = make.fixed(Shape::Capsule(half, r), middle, RUBBER);
    make.recipe.bodies[belt].turn = Quat::from_rotation_z(FRAC_PI_2);
    make.recipe.bodies[belt].grip = 1.6;
    make.recipe.bodies[belt].bounce = TAME;
    make.prop(Look::Belt(half, r), Some(belt), Vec2::ZERO, -FRAC_PI_2);

    let path = [
        v(1.6, 10.2),
        v(1.6, 9.12),
        v(-1.0, 9.12),
        v(-1.0, 8.55),
        v(-1.9, 8.55),
        v(-1.9, BELT - r),
        v(right - r, BELT - r),
    ];
    let wire = make.line(&path, 7.0, true);
    let lamp = make.prop(Look::Lamp, None, v(-1.45, 8.55), 0.0);
    make.cue(When::Turns(mill, 0.5), 0.0, &[Act::Light(wire)]);
    make.cue(
        When::Burnt(wire),
        0.0,
        &[Act::Run(belt, 1.5), Act::Switch(lamp)],
    );

    let mat = make.fixed(block(MAT.1, SHELF), MAT.0, 1);
    make.recipe.bodies[mat].turn = Quat::from_rotation_z(0.3);
    make.prop(Look::Springs(MAT.1), Some(mat), Vec2::ZERO, 0.0);
}

/// The middle of the rim of the basket.
const BASKET: Vec2 = Vec2::new(-2.75, 6.25);
/// Where the trampoline is, and half its length.
const MAT: (Vec2, f32) = (Vec2::new(-1.22, 5.1), 0.44);

/// The ball lands in a basket, rolls down two ramps, and presses a button that lights a fuse.
fn basket(make: &mut Maker) -> usize {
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
    let (x, low) = (-2.35, 3.55);
    make.shelf(v(x - 0.4, low), v(x + 0.4, low), WOOD);
    make.wall(x + 0.4, low - SHELF * 2.0, low + 0.7, WOOD);
    make.wall(x - 0.4, low - SHELF * 2.0, low + 0.2, WOOD);
    let button = make.prop(Look::Button, None, v(x, low), 0.0);
    let path = [
        v(x, low - 0.12),
        v(x, 3.25),
        v(-4.6, 3.25),
        v(-4.6, 2.95),
        v(-4.35, 2.8),
    ];
    let fuse = make.line(&path, 1.5, false);
    let ball = make.recipe.bodies.len();
    let kicked = v(-3.6, 8.59 + 0.23);
    let toy = make.body(Shape::Ball(0.2), kicked, 2);
    make.add(Body {
        bounce: TAME,
        grip: 0.5,
        ..toy.density(1.0)
    });
    // The springs throw it further than it would bounce.
    let over = [MAT.0 - v(0.6, 0.2), MAT.0 + v(0.6, 0.42)];
    make.cue(
        When::Reaches(vec![ball], over),
        0.0,
        &[Act::Toss(ball, BASKET - v(0.0, 0.2), 1.0)],
    );
    make.cue(
        When::Reaches(vec![ball], [v(x - 0.4, low), v(x + 0.4, low + 0.55)]),
        0.0,
        &[Act::Switch(button), Act::Light(fuse)],
    );
    fuse
}

/// Under the mill, the marbles rattle down between pegs and into a pit.
fn pegs(make: &mut Maker) {
    make.wall(-0.6, 4.2, 9.5, WOOD);
    make.wall(4.1, 0.9, 14.4, WOOD);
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
    make.wall(-1.65, 0.1, 1.25, STONE);
}

/// The fuse sets off a cannon, whose ball breaks through crates and rings a bell.
fn cannon(make: &mut Maker, fuse: usize) -> usize {
    make.shelf(v(-4.98, 1.95), v(-3.0, 1.95), STONE);
    let up = 0.07;
    let gun = make.prop(Look::Cannon, None, v(-4.0, 2.55), up);
    let shot = make.body(Shape::Ball(0.2), v(-3.35, 2.6), STEEL);
    let shot = make.add(shot.density(14.0));
    let bang = make.cue(
        When::Burnt(fuse),
        0.0,
        &[
            Act::Switch(gun),
            Act::Fire(shot, Vec2::from_angle(up) * 19.0),
        ],
    );

    let floor = 1.5;
    make.shelf(v(1.3, floor), v(4.04, floor), STONE);
    make.wall(1.36, 0.1, floor - SHELF * 2.0, STONE);
    let half = 0.21;
    for column in 0..3 {
        for row in 0..5 {
            let at = v(
                1.65 + column as f32 * (half * 2.0 + 0.01),
                floor + half + row as f32 * (half * 2.0 + 0.002),
            );
            let crate_ = make.body(block(half, half), at, WOOD);
            let crate_ = make.add(crate_.density(0.35));
            make.prop(Look::Crate(half), Some(crate_), Vec2::ZERO, 0.0);
        }
    }

    let pivot = v(3.6, 4.7);
    let half = 0.8;
    let pin = make.pin(pivot);
    let plate = make.body(block(0.06, half), pivot - Vec2::Y * half, STEEL);
    let plate = make.add(plate);
    make.hinge(pin, plate, pivot);
    let bell = make.prop(Look::Bell, None, pivot, 0.0);
    let ring = make.cue(When::Turns(plate, 0.15), 0.0, &[Act::Switch(bell)]);
    // A stray marble must not ring it early.
    make.cues[ring].after = Some(bang);
    ring
}

/// Scissors cut the strings of balloons, which rise to the top and burst on spikes.
fn balloons(make: &mut Maker, rung: usize) -> usize {
    let (x, low) = (4.58, 0.95);
    make.shelf(v(4.16, low), v(4.98, low), STONE);
    let pin = make.pin(v(x, low));
    let r = 0.3;
    let mut all = Vec::new();
    let mut cuts = Vec::new();
    for k in 0..3 {
        let at = v(x, 2.3 + k as f32 * 0.68);
        let knot = at - Vec2::Y * r;
        let long = knot.y - low;
        let mut string = make.body(
            Shape::Capsule(long / 2.0, 0.012),
            v(x, low + long / 2.0),
            PALE,
        );
        string.layer = Layer::Ghost;
        (string.weight, string.density) = (0.0, 0.2);
        let string = make.add(string);
        let balloon = make.body(Shape::Ball(r), at, [1, 3, 4][k]);
        let balloon = make.add(Body {
            weight: -0.35,
            drag: 1.4,
            grip: 0.0,
            ..balloon.density(0.3)
        });
        make.prop(Look::Balloon(r), Some(balloon), Vec2::ZERO, 0.0);
        cuts.push(Act::Cut(make.hinge(pin, string, v(x, low))));
        make.hinge(string, balloon, knot);
        all.push(balloon);
    }
    // Colors are painted in the order they first come up, so the glints go after all balloons.
    for balloon in &all {
        make.prop(Look::Glint(r), Some(*balloon), Vec2::ZERO, 0.0);
    }
    let scissors = make.prop(Look::Scissors, None, v(x, 1.3), 0.0);
    let snip = make.cue(When::Done(rung), 0.5, &[Act::Switch(scissors)]);
    make.cue(When::Done(snip), 0.25, &cuts);

    let top = HEIGHT - 0.35;
    make.prop(Look::Spikes, None, v(x, top + 0.2), 0.0);
    let path = [
        v(x, top + 0.2),
        v(4.92, top + 0.2),
        v(4.92, 0.3),
        v(4.3, 0.3),
        v(4.3, 1.34),
        v(2.9, 1.34),
    ];
    let wire = make.line(&path, 9.0, true);
    for (k, balloon) in all.into_iter().enumerate() {
        let spikes = When::Reaches(vec![balloon], [v(4.1, top - r), v(5.0, 99.0)]);
        let pop = [Act::Pop(balloon), Act::Light(wire)];
        make.cue(spikes, 0.0, if k == 2 { &pop } else { &pop[..1] });
    }
    wire
}

/// An anvil falls on a detonator, which blows up the dynamite under the marbles and lights
/// the rockets.
fn finale(make: &mut Maker, wire: usize) -> (Vec<Rocket>, Vec<usize>) {
    let at = v(2.9, 1.05);
    let anvil = make.body(block(0.24, 0.13), at, STEEL);
    let anvil = make.add(anvil.density(8.0));
    make.prop(Look::Anvil, Some(anvil), Vec2::ZERO, 0.0);
    let pin = make.pin(at + Vec2::Y * 0.28);
    let hook = make.hinge(pin, anvil, at);
    let floor = 0.1;
    make.fixed(block(0.26, 0.12), v(at.x, floor + 0.12), 0);
    let plunger = make.prop(Look::Plunger, None, v(at.x, floor + 0.24), 0.0);
    let hot = make.line(&[v(at.x - 0.26, 0.2), v(0.1, 0.2)], 6.0, true);
    make.cue(When::Burnt(wire), 0.0, &[Act::Cut(hook)]);
    let pressed = [v(at.x - 0.6, 0.0), at - Vec2::Y * 0.24];
    make.cue(
        When::Reaches(vec![anvil], pressed),
        0.0,
        &[Act::Switch(plunger), Act::Light(hot)],
    );

    let half = v(0.3, 0.2);
    let pack = make.body(block(half.x, half.y), v(-0.2, floor + half.y), 1);
    let pack = make.add(pack.density(3.0));
    make.prop(Look::Dynamite, Some(pack), Vec2::ZERO, 0.0);
    let boom = make.cue(When::Burnt(hot), 0.0, &[Act::Boom(pack, 0.35)]);
    // Where each rocket starts, and where it bursts.
    let flights = [
        (-4.5, v(-3.0, 13.2)),
        (-2.58, v(2.2, 14.0)),
        (-3.54, v(-0.6, 11.4)),
        (-2.1, v(3.0, 10.2)),
        (-4.02, v(-2.6, 8.4)),
        (-3.06, v(0.4, 14.2)),
    ];
    let rockets = flights.into_iter().enumerate().map(|(k, (x, target))| {
        let rocket = make.body(Shape::Capsule(0.27, 0.11), v(x, 0.62), (k % 6) as u8);
        let rocket = make.add(Body {
            layer: Layer::Ghost,
            weight: 0.0,
            ..rocket
        });
        make.prop(Look::Rocket, Some(rocket), Vec2::ZERO, 0.0);
        make.cue(When::Done(boom), 0.5 + 0.4 * k as f32, &[Act::Launch(k)]);
        Rocket {
            body: rocket,
            target,
            speed: None,
        }
    });
    let rockets = rockets.collect();
    let hidden = make.cues.iter().flat_map(|cue| &cue.acts);
    let hidden = hidden.filter_map(|act| match act {
        Act::Fire(body, _) => Some(*body),
        _ => None,
    });
    (rockets, hidden.collect())
}
