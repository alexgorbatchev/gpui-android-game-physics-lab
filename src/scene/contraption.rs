//! A machine that runs by itself in 3D: a hammer sets off dominoes on a winding stair, and one
//! thing leads to another until a box is hit and a bulb lights up.
//!
//! It is laid out facing z, a stage at a time from the top, and turned toward the eye at the
//! end.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Mat3, Quat, Vec2, Vec3};

use super::{
    BRASS, Body, DRAG, GEAR_HALF, GLASS, Joint, PADDLE, PALE, RED, Recipe, STEEL, STONE, Shape,
    Trim, WOOD,
};
use crate::works::{Does, Gadget, Works};

/// How far the machine is turned, so that the eye sees it from its usual place.
const FACING: f32 = 0.42;
/// Half as thick as shelves and walls.
const THIN: f32 = 0.05;
/// How much what should not hop about bounces.
const TAME: Option<f32> = Some(0.05);
/// The body that things for show are fixed to.
const FLOOR: usize = 0;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The turn that takes z to `along`, with x level.
fn facing(along: Vec3) -> Quat {
    let side = Vec3::Y.cross(along).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(side, along.cross(side), along))
}

/// Level, across the way from `a` to `b`.
fn side_of(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::Y.cross(b - a).normalize_or(Vec3::X)
}

/// Across the way at one of its points, as far as the sides of a way 1 wide are there.
fn corner(path: &[Vec3], k: usize) -> Vec3 {
    let before = (k > 0).then(|| side_of(path[k - 1], path[k]));
    let after = (k + 1 < path.len()).then(|| side_of(path[k], path[k + 1]));
    let (one, two) = match (before, after) {
        (Some(one), Some(two)) => (one, two),
        (Some(one), None) | (None, Some(one)) => (one, one),
        (None, None) => (Vec3::X, Vec3::X),
    };
    let middle = (one + two).normalize_or(one);
    middle / middle.dot(one).max(0.4)
}

struct Maker<'a> {
    recipe: &'a mut Recipe,
    works: Works,
}

impl Maker<'_> {
    fn add(&mut self, body: Body) -> usize {
        self.recipe.bodies.push(body);
        self.recipe.bodies.len() - 1
    }

    fn fixed(&mut self, half: Vec3, at: Vec3, turn: Quat, color: u8) -> usize {
        self.add(Body {
            turn,
            color,
            bounce: TAME,
            ..Body::wall(Shape::Cuboid(half), at)
        })
    }

    fn block(&mut self, half: Vec3, at: Vec3, color: u8) -> usize {
        self.fixed(half, at, Quat::IDENTITY, color)
    }

    /// A board whose upper side runs from `a` to `b` along its middle.
    fn board(&mut self, a: Vec3, b: Vec3, half: f32, color: u8) -> usize {
        let (along, length) = (b - a).normalize_and_length();
        let turn = facing(along);
        let at = (a + b) / 2.0 - turn * Vec3::Y * THIN;
        self.fixed(v(half, THIN, length / 2.0), at, turn, color)
    }

    /// Something for others to hang on, from `a` to `b`.
    fn beam(&mut self, a: Vec3, b: Vec3) {
        let (along, length) = (b - a).normalize_and_length();
        // A level side for an upright one.
        let turn = if along.y.abs() > 0.99 {
            Quat::from_rotation_x(FRAC_PI_2)
        } else {
            facing(along)
        };
        self.fixed(v(0.08, 0.08, length / 2.0), (a + b) / 2.0, turn, STONE);
    }

    /// An upright board from `a` to `b`, `high` above that line.
    fn rail(&mut self, a: Vec3, b: Vec3, high: f32, color: u8) {
        let (along, length) = (b - a).normalize_and_length();
        let turn = facing(along);
        let half = v(0.03, high / 2.0 + THIN, length / 2.0 + 0.02);
        let at = (a + b) / 2.0 + turn * Vec3::Y * (high / 2.0 - THIN);
        self.fixed(half, at, turn, color);
    }

    /// A way for a ball, `half` as wide as given, with a rail on both sides.
    fn chute(&mut self, path: &[Vec3], half: f32) {
        let side = |k: usize| corner(path, k);
        for k in 0..path.len() - 1 {
            let (a, b) = (path[k], path[k + 1]);
            // Longer where the way bends to the side, to close the gap at the outer edge.
            let along = (b - a).normalize_or(Vec3::X);
            let over = |k: usize| along * half * side(k).cross(side_of(a, b)).length();
            self.board(a - over(k), b + over(k + 1), half, WOOD);
            for way in [-1.0, 1.0] {
                let out = way * (half + 0.03);
                self.rail(a + side(k) * out, b + side(k + 1) * out, 0.2, STEEL);
            }
        }
    }

    /// Two bars for a ball to roll on. Marbles fall through between them.
    fn track(&mut self, path: &[Vec3]) {
        for k in 0..path.len() - 1 {
            for way in [-0.19, 0.19] {
                let a = path[k] + corner(path, k) * way;
                let b = path[k + 1] + corner(path, k + 1) * way;
                let (along, length) = (b - a).normalize_and_length();
                let half = v(0.03, 0.04, length / 2.0 + 0.01);
                let at = (a + b) / 2.0 - Vec3::Y * half.y;
                self.fixed(half, at, facing(along), STEEL);
            }
        }
    }

    /// A chute that winds about a post at `middle`, `radius` away, from the angle `from` by
    /// `by`, from `top` down to `low`.
    fn wind(&mut self, middle: Vec2, radius: f32, (from, by): (f32, f32), (top, low): (f32, f32)) {
        let count = (by.abs() / TAU * 16.0).round() as usize;
        let path: Vec<Vec3> = (0..=count)
            .map(|k| {
                let share = k as f32 / count as f32;
                let at = middle + Vec2::from_angle(from + by * share) * radius;
                v(at.x, top + (low - top) * share, at.y)
            })
            .collect();
        self.chute(&path, 0.34);
        self.block(
            v(0.13, (top + 0.5) / 2.0, 0.13),
            v(middle.x, (top + 0.5) / 2.0, middle.y),
            STONE,
        );
    }

    fn joint(&mut self, a: usize, b: usize, anchor: Vec3) -> &mut Joint {
        self.recipe.joints.push(Joint {
            a,
            b,
            anchor,
            limits: None,
            slide: None,
            axis: None,
            hold: 0.0,
        });
        self.recipe.joints.last_mut().expect("one was just added")
    }

    fn gadget(&mut self, does: Does, power: Option<usize>) -> usize {
        self.works.gadgets.push(Gadget::new(does, power));
        self.works.gadgets.len() - 1
    }

    /// Something for show, at a place in the scene.
    fn show(&mut self, at: Vec3, half: Vec3, color: u8) -> &mut Trim {
        let at = at - self.recipe.bodies[FLOOR].at;
        self.recipe.trims.push(Trim::new(FLOOR, at, half, color));
        self.recipe.trims.last_mut().expect("one was just added")
    }

    fn wire(&mut self, from: usize, points: &[Vec3]) {
        for pair in points.windows(2) {
            let (along, length) = (pair[1] - pair[0]).normalize_and_length();
            let half = v(0.035, 0.035, length / 2.0 + 0.035);
            let trim = self.show((pair[0] + pair[1]) / 2.0, half, STEEL);
            trim.turn = facing(along);
            trim.gadget = Some(from);
        }
    }

    /// A plate to hit, whose middle is at `at` and which faces x or, with `way` -1, away from
    /// it. Gives the gadget that minds it.
    fn target(&mut self, half: Vec3, at: Vec3, way: f32) -> usize {
        let plate = self.block(half, at, PALE);
        let gadget = self.gadget(Does::Button { plate }, None);
        let face = at + Vec3::X * way * half.x;
        let r = half.y.min(half.z);
        for (k, (share, color)) in [(0.85, RED), (0.55, PALE), (0.27, RED)]
            .into_iter()
            .enumerate()
        {
            let half = v(0.02 + k as f32 * 0.012, r * share, r * share);
            let ring = self.show(face, half, color);
            ring.round = true;
            if color == RED {
                ring.gadget = Some(gadget);
            }
        }
        gadget
    }

    /// Shoots what comes to rest in front of its piston at `at` along `way`, which has no
    /// part along z. It is a trough, open above, `long` from there.
    fn launcher(&mut self, at: Vec3, way: Vec3, long: f32, speed: f32) {
        let up = v(-way.y, way.x, 0.0) * way.x.signum();
        let turn = Quat::from_mat3(&Mat3::from_cols(way, up, way.cross(up)));
        let (bore, stroke) = (0.28, 0.6);
        let wall = bore + THIN;
        let (from, middle) = (-0.4, (long - 0.4) / 2.0);
        let length = (long - from) / 2.0;
        // Its floor is open along the middle, so that marbles fall through.
        let (rail, side) = (v(length, THIN, 0.065), Vec3::Z * (bore - 0.065));
        for (half, off) in [
            (rail, way * middle - up * wall + side),
            (rail, way * middle - up * wall - side),
            (v(length, bore, THIN), way * middle + Vec3::Z * wall),
            (v(length, bore, THIN), way * middle - Vec3::Z * wall),
            (v(0.26, THIN, bore), -way * 0.14 + up * wall),
        ] {
            self.fixed(half, at + off, turn, STEEL);
        }
        let back = self.fixed(v(THIN, wall, wall), at - way * 0.45, turn, STEEL);
        let half = v(0.1, 0.24, 0.24);
        let density = 8.0;
        let piston = self.add(Body {
            turn,
            grip: 0.0,
            bounce: TAME,
            color: RED,
            ..Body::new(Shape::Cuboid(half), at).density(density)
        });
        // Enough for itself and a ball to be at full speed halfway.
        let mass = half.x * half.y * half.z * 8.0 * density + 0.3;
        let push = mass * speed * speed / stroke;
        let slide = self.recipe.joints.len();
        *self.joint(back, piston, at) = Joint {
            slide: Some(way),
            limits: Some((0.0, stroke)),
            hold: push,
            a: back,
            b: piston,
            anchor: at,
            axis: None,
        };
        self.gadget(
            Does::Launcher {
                piston,
                slide,
                way,
                stroke,
                speed,
                push,
            },
            None,
        );
    }

    /// A trapdoor with its hinge on its left side, latched until `power` is on.
    fn hatch(&mut self, half: Vec3, at: Vec3, power: usize) {
        let post = self.block(v(0.04, 0.04, half.z), at - Vec3::X * (half.x + 0.05), STEEL);
        let door = self.add(Body {
            color: BRASS,
            bounce: TAME,
            drag: 0.6,
            ..Body::new(Shape::Cuboid(half), at).density(2.0)
        });
        let hinge = self.recipe.joints.len();
        let joint = self.joint(post, door, at - Vec3::X * (half.x + 0.05));
        joint.axis = Some(Vec3::Z);
        joint.limits = Some((0.0, 0.0));
        self.gadget(Does::Hatch { hinge }, Some(power));
    }
}

pub fn build(recipe: &mut Recipe, count: usize) {
    let mut make = Maker {
        recipe,
        works: Works {
            least: 0.07,
            ..Works::default()
        },
    };
    stair(&mut make);
    slide(&mut make);
    let hit = toss(&mut make);
    hopper(&mut make, hit, (count / 4).clamp(20, 60));
    gears(&mut make);
    pegs(&mut make);
    let hit = crates(&mut make);
    finish(&mut make, hit);
    frame(&mut make);
    make.recipe.works = Some(make.works);
    face(make.recipe);
}

/// Holds up what would otherwise float.
fn frame(make: &mut Maker) {
    let back = MILL.z - 0.6;
    let (left, right) = (STAIR.x, 1.25);
    // Two posts behind the gears. The stair, the hopper and the first target hang on the left
    // one, and the shelf of the second ball on the right one.
    make.beam(v(left, 0.0, back), v(left, 12.7, back));
    make.beam(v(left, 12.6, back), v(left, 12.6, STAIR.y));
    make.beam(v(right, 0.0, back), v(right, 10.1, back));
    make.beam(v(left, 10.1, back), v(right, 10.1, back));
    make.beam(v(left, 7.2, back), v(right, 7.2, back));
    make.beam(v(MILL.x + 0.62, 10.1, back), v(MILL.x + 0.62, 10.1, -1.2));
    make.beam(v(right, 6.15, back), v(right, 6.15, SWEEP));
    make.beam(v(left - 0.1, 9.05, back), v(-3.1, 9.05, 2.3));
    // The launchers.
    make.beam(v(SLIDE.x, 7.4, SLIDE.y), v(3.7, 7.4, 2.35));
    make.beam(v(3.7, 7.36, 2.35), v(3.95, 7.75, 2.35));
    make.beam(v(4.17, 7.7, 2.35), v(4.17, 9.0, 2.35));
    make.beam(v(-3.8, 0.0, 1.05), v(-3.8, 3.8, 1.05));
}

/// Turns all of it toward the eye.
fn face(recipe: &mut Recipe) {
    let turn = Quat::from_rotation_y(FACING);
    for body in recipe.bodies.iter_mut().skip(1) {
        body.at = turn * body.at;
        body.turn = turn * body.turn;
    }
    for joint in &mut recipe.joints {
        joint.anchor = turn * joint.anchor;
        joint.slide = joint.slide.map(|way| turn * way);
        joint.axis = joint.axis.map(|way| turn * way);
    }
    for trim in recipe.trims.iter_mut().filter(|trim| trim.body == FLOOR) {
        trim.at = turn * trim.at;
        trim.turn = turn * trim.turn;
    }
    if let Some(works) = &mut recipe.works {
        works.turn(turn);
    }
}

/// How high the ball leaves the stair.
const TOP: f32 = 13.2;
/// How much lower the last domino stands, so that it falls against the edge and not after the
/// ball.
const STEP: f32 = 0.42;
/// Where the post of the stair stands, by x and z.
const STAIR: Vec2 = Vec2::new(-2.6, -0.6);
/// The same for the slide.
const SLIDE: Vec2 = Vec2::new(2.5, -0.45);

/// A hammer and dominoes that fall down a winding stair, up to a ball.
fn stair(make: &mut Maker) {
    let (radius, gap, drop) = (1.45, 0.317, 0.1);
    let count = 18;
    let half = v(0.06, 0.42, 0.3);
    let place = |k: usize| {
        let left = (count - 1 - k) as f32;
        let angle = FRAC_PI_2 + left * gap;
        let at = STAIR + Vec2::from_angle(angle) * radius;
        // The way they fall.
        let along = v(angle.sin(), 0.0, -angle.cos());
        (v(at.x, TOP - STEP + left * drop, at.y), along)
    };
    for k in 0..count {
        let (at, along) = place(k);
        let turn = Quat::from_rotation_y(-along.z.atan2(along.x));
        make.fixed(v(0.24, THIN, 0.42), at - Vec3::Y * THIN, turn, WOOD);
        let body = Body::new(Shape::Cuboid(half), at + Vec3::Y * half.y).color(k);
        make.add(Body {
            turn,
            grip: 0.7,
            bounce: TAME,
            ..body.density(5.0)
        });
    }
    let (first, along) = place(0);
    let length = 1.2;
    let pivot = first - along * 0.32 + Vec3::Y * 1.75;
    let out = (-along * 1.2_f32.sin() - Vec3::Y * 1.2_f32.cos()).normalize();
    let across = along.cross(Vec3::Y);
    let pin = make.block(v(0.09, 0.09, 0.09), pivot, STEEL);
    // The post of the stair, and an arm from it to the hammer.
    let (low, high) = (12.3, pivot.y + 0.08);
    make.block(
        v(0.16, (high - low) / 2.0, 0.16),
        v(STAIR.x, (high + low) / 2.0, STAIR.y),
        STONE,
    );
    make.beam(v(STAIR.x, pivot.y, STAIR.y), pivot);
    let mut hammer = Body::new(Shape::Ball(0.24), pivot + out * length).density(5.0);
    hammer.drag = DRAG;
    hammer.color = STEEL;
    let hammer = make.add(hammer);
    make.joint(pin, hammer, pivot).axis = Some(across);
    let mut rod = Trim::new(
        hammer,
        -out * length / 2.0,
        v(0.04, length / 2.0, 0.04),
        STEEL,
    );
    rod.turn = Quat::from_rotation_arc(Vec3::Y, out);
    make.recipe.trims.push(rod);
}

/// The ball that the dominoes push goes down a slide that winds about a post.
fn slide(make: &mut Maker) {
    let z = STAIR.y + 1.45;
    let r = 0.25;
    let from = STAIR.x + 0.26;
    make.chute(
        &[v(from, TOP, z), v(-2.0, TOP, z), v(SLIDE.x, TOP - 0.6, z)],
        0.34,
    );
    let mut ball = Body::new(Shape::Ball(r), v(from + r + 0.02, TOP + r, z)).density(1.5);
    ball.color = 2;
    ball.drag = 0.25;
    ball.bounce = TAME;
    make.add(ball);
    let low = TOP - 3.6;
    make.wind(
        SLIDE,
        z - SLIDE.y,
        (FRAC_PI_2, -TAU * 2.0),
        (TOP - 0.6, low),
    );
    // Off its end the ball meets a wall and falls into the launcher.
    make.chute(
        &[
            v(SLIDE.x - 0.02, low - 0.02, z),
            v(3.1, low - 0.09, z + 0.12),
            v(3.42, low - 0.17, z + 0.5),
            v(3.45, low - 0.27, z + 0.95),
        ],
        0.34,
    );
}

/// The first launcher, and the target it shoots at. Gives the target's gadget.
fn toss(make: &mut Maker) -> usize {
    let z = 2.35;
    let way = Vec2::from_angle(PI - 0.87).extend(0.0);
    make.launcher(v(3.75, 8.05, z), way, 1.5, 10.4);
    make.block(v(0.05, 0.6, 0.4), v(4.1, 9.2, z), STEEL);
    let target = v(-3.6, 10.3, z);
    let hit = make.target(v(0.06, 1.0, 0.9), target, 1.0);
    // A tray for the ball afterward.
    let low = target.y - 1.15;
    make.block(v(0.55, THIN, 0.6), v(-3.1, low, z), WOOD);
    make.block(v(THIN, 0.22, 0.6), v(-2.5, low + 0.2, z), WOOD);
    for side in [-0.6, 0.6] {
        make.block(v(0.55, 0.22, THIN), v(-3.1, low + 0.2, z + side), WOOD);
    }
    hit
}

/// Where the middle of the first gear is. The bars in front of it are what the marbles turn.
const MILL: Vec3 = Vec3::new(-2.35, 7.3, -1.17);
/// The middle of what the bars sweep, along z.
const SWEEP: f32 = MILL.z + GEAR_HALF + PADDLE / 2.0;

/// Marbles over a trapdoor.
fn hopper(make: &mut Maker, hit: usize, count: usize) {
    let (x, y) = (MILL.x + 0.62, 9.75);
    let half = Vec2::new(0.62, 0.5);
    make.hatch(v(half.x, 0.04, half.y), v(x, y, SWEEP), hit);
    let high = 0.7;
    for side in [-1.0, 1.0] {
        make.block(
            v(THIN, high, half.y + THIN * 2.0),
            v(x + side * (half.x + 0.07 + THIN), y + high, SWEEP),
            WOOD,
        );
        let color = if side > 0.0 { GLASS } else { WOOD };
        make.block(
            v(half.x + 0.07, high, THIN),
            v(x, y + high, SWEEP + side * (half.y + 0.02 + THIN)),
            color,
        );
    }
    let r = 0.135;
    for k in 0..count {
        let (layer, k3) = (k / 12, k % 12);
        let (row, column) = (k3 / 4, k3 % 4);
        let at = v(
            x + (column as f32 - 1.5) * 0.285 + (layer % 2) as f32 * 0.03,
            y + 0.05 + r + layer as f32 * 0.275,
            SWEEP + (row as f32 - 1.0) * 0.29,
        );
        let marble = Body::new(Shape::Ball(r), at).color(k + layer);
        make.add(Body {
            grip: 0.4,
            bounce: Some(0.1),
            drag: 0.4,
            ..marble.density(4.0)
        });
    }
    // Glass keeps them from hopping out in front of the mill.
    make.block(v(1.15, 1.07, 0.02), v(MILL.x + 0.1, 7.38, -0.07), GLASS);
    // Led onto the near side of the mill.
    let (from, to) = (v(x + 0.78, y - 0.8, SWEEP), v(x + 0.3, y - 1.26, SWEEP));
    make.board(from, to, 0.45, WOOD);
    for side in [-0.48, 0.48] {
        let side = Vec3::Z * side;
        make.rail(from + side, to + side, 0.25, WOOD);
    }
    // The target's wire.
    let back = SWEEP - half.y - 0.2;
    make.wire(
        hit,
        &[
            v(-3.7, 10.3, 2.35),
            v(-3.7, 10.3, back),
            v(x - half.x - 0.05, 10.3, back),
            v(x - half.x - 0.05, y, back),
        ],
    );
}

/// The mill turns two more gears. Bars on the last one push a ball off its shelf.
fn gears(make: &mut Maker) {
    let first = 10;
    // Each gear: its teeth, which way it lies from the last one, and its color.
    let train = [(16, -0.18, BRASS), (10, 0.26, RED)];
    let axle = |make: &mut Maker, shape: Shape, at: Vec3, turn: f32, color: u8| {
        let pin = make.block(v(0.07, 0.07, 0.3), at - Vec3::Z * 0.35, STONE);
        let gear = make.add(Body {
            turn: Quat::from_rotation_z(turn),
            color,
            grip: 0.3,
            bounce: TAME,
            drag: 0.2,
            ..Body::new(shape, at).density(0.5)
        });
        make.joint(pin, gear, at).axis = Some(Vec3::Z);
        make.recipe.trims.push(Trim::new(
            gear,
            Vec3::Z * GEAR_HALF,
            v(0.12, 0.12, 0.05),
            STONE,
        ));
    };
    axle(make, Shape::Gear(first, 8, 1.0), MILL, 0.0, STEEL);
    let (mut at, mut teeth, mut turn) = (MILL, first, 0.0_f32);
    let mut wheels = vec![(at, Shape::pitch(first))];
    for (k, (next, toward, color)) in train.into_iter().enumerate() {
        let way = Vec2::from_angle(toward).extend(0.0);
        at += way * (Shape::pitch(teeth) + Shape::pitch(next) + 0.012);
        // A tooth of one meets a gap of the other.
        let phase = (toward - turn) * f32::from(teeth) / TAU;
        turn = toward + PI - (0.5 - phase) * TAU / f32::from(next);
        teeth = next;
        let last = k == 1;
        if last {
            // The bars start level. Whole teeth keep the gears in mesh.
            let tooth = TAU / f32::from(next);
            turn += ((0.1 - turn) / tooth).round() * tooth;
        }
        let shape = Shape::Gear(next, if last { 2 } else { 0 }, if last { 1.0 } else { 0.0 });
        axle(make, shape, at, turn, color);
        wheels.push((at, Shape::pitch(next)));
    }
    // A mudguard close over all three keeps marbles off the teeth.
    let guard = |x: f32| {
        let over = |&(at, pitch): &(Vec3, f32)| {
            let reach = pitch + 0.27;
            at.y + (reach * reach - (x - at.x).powi(2)).max(0.0).sqrt()
        };
        let high = wheels.iter().map(over).fold(f32::MIN, f32::max);
        v(x, high, MILL.z - 0.1)
    };
    let (from, to, parts) = (MILL.x - 0.7, at.x + 0.7, 26);
    let step = (to - from) / parts as f32;
    for k in 0..parts {
        let x = from + step * k as f32;
        make.board(guard(x), guard(x + step), 0.17, STEEL);
    }
    let r = 0.25;
    let shelf = at.y - 1.18;
    make.board(
        v(at.x + 0.5, shelf + 0.02, SWEEP),
        v(at.x - 0.35, shelf, SWEEP),
        0.34,
        WOOD,
    );
    make.block(v(0.02, 0.025, 0.3), v(at.x - 0.17, shelf, SWEEP), WOOD);
    let mut ball = Body::new(Shape::Ball(r), v(at.x + 0.08, shelf + r + 0.02, SWEEP)).density(3.0);
    ball.color = 1;
    ball.drag = 0.3;
    ball.bounce = TAME;
    make.add(ball);
    let edge = v(at.x + 0.5, shelf + 0.02, SWEEP);
    for side in [-0.37, 0.37] {
        let side = Vec3::Z * side;
        make.rail(edge + side, v(at.x - 0.35, shelf, SWEEP) + side, 0.1, STEEL);
    }
    // A bend from the shelf to the way toward the launcher.
    let (start, end) = (v(at.x - 0.36, shelf, SWEEP), v(-3.25, shelf - 0.85, 1.05));
    let mut path = vec![start];
    let (a, b) = (v(-0.35, 0.0, SWEEP), v(-0.75, 0.0, end.z));
    let bend = [start, a, b, end];
    for k in 1..=12 {
        let t = k as f32 / 12.0;
        let u = 1.0 - t;
        let share = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let at: Vec3 = bend.iter().zip(share).map(|(at, share)| *at * share).sum();
        let fallen = (start.x - at.x) / (start.x - end.x);
        path.push(v(at.x, start.y + (end.y - start.y) * fallen, at.z));
    }
    make.track(&path);
}

/// The middle of the pin board, by x.
const PEGS: f32 = -1.25;

/// The marbles run down a leaning board of pins into a tray.
fn pegs(make: &mut Maker) {
    let (a, b) = (v(PEGS, 5.7, -1.2), v(PEGS, 2.2, 0.0));
    let half = 1.5;
    let board = make.board(a, b, half, STONE);
    let along = (b - a).normalize();
    let turn = facing(along);
    let up = turn * Vec3::Y;
    for side in [-1.0, 1.0] {
        let out = Vec3::X * side * half;
        make.rail(a + out, b + out, 0.42, WOOD);
    }
    let (open, high) = (along * 0.8, up * 0.47);
    make.board(a + open + high, b + high, half, GLASS);
    let pin = Quat::from_rotation_arc(Vec3::Y, up);
    for row in 0..6 {
        for k in 0..6 - row % 2 {
            let x = (k as f32 - (5 - row % 2) as f32 / 2.0) * 0.52;
            let at = a + along * (0.6 + row as f32 * 0.5) + Vec3::X * x;
            // Two paddles take the place of some pins.
            let middle = (row, k) == (2, 1) || (row, k) == (2, 4) || (row, k) == (4, 2);
            if middle {
                let mut paddle =
                    Body::new(Shape::Cuboid(v(0.3, 0.13, 0.05)), at + up * 0.2).color(row + k);
                paddle.turn = Quat::from_mat3(&Mat3::from_cols(
                    turn * Vec3::X,
                    up,
                    (turn * Vec3::X).cross(up),
                ));
                paddle.drag = 0.6;
                paddle.grip = 0.3;
                let paddle = make.add(paddle);
                make.joint(board, paddle, at + up * 0.2).axis = Some(up);
                continue;
            }
            let shape = Shape::Capsule(0.13, 0.045);
            make.add(Body {
                turn: pin,
                color: BRASS,
                bounce: Some(0.3),
                ..Body::wall(shape, at + up * 0.13)
            });
        }
    }
    let (middle, deep, half) = (v(PEGS, 0.0, 0.65), 0.95, half + 0.2);
    for side in [-1.0, 1.0] {
        make.block(
            v(THIN, 0.42, deep),
            middle + v(side * (half + THIN), 0.42, 0.0),
            WOOD,
        );
        make.block(
            v(half + THIN * 2.0, 0.42, THIN),
            middle + v(0.0, 0.42, side * deep),
            WOOD,
        );
    }
}

/// The second launcher shoots a ball into a wall of crates, and they fall against a target.
/// Gives its gadget.
fn crates(make: &mut Maker) -> usize {
    let z = 1.05;
    let way = Vec2::from_angle(0.2).extend(0.0);
    make.launcher(v(-3.95, 4.1, z), way, 1.9, 12.0);
    make.block(v(0.05, 0.5, 0.4), v(-4.0, 5.0, z), STEEL);
    let floor = 3.0;
    let (x, wide) = (3.0, 0.86);
    make.block(v(1.1, THIN, wide), v(x, floor - THIN, z), STONE);
    for side in [-1.0, 1.0] {
        make.block(
            v(1.1, 0.3, THIN),
            v(x, floor + 0.2, z + side * (wide + THIN)),
            WOOD,
        );
    }
    make.block(v(THIN, 0.16, wide), v(x - 1.05, floor + 0.1, z), WOOD);
    for side in [-0.9, 0.9] {
        make.block(
            v(0.08, floor / 2.0, 0.08),
            v(x + side, floor / 2.0 - THIN, z - 0.6),
            STONE,
        );
    }
    let half = 0.255;
    for layer in 0..4 {
        for row in 0..3 {
            for column in 0..2 {
                let at = v(
                    x - 0.45 + column as f32 * 0.52,
                    floor + half + layer as f32 * (half * 2.0 + 0.002),
                    z + (row as f32 - 1.0) * 0.52,
                );
                let mut crate_ = Body::new(Shape::Cuboid(Vec3::splat(half)), at).density(0.8);
                crate_.color = WOOD;
                crate_.bounce = TAME;
                let crate_ = make.add(crate_);
                // A strap about it.
                make.recipe.trims.push(Trim::new(
                    crate_,
                    Vec3::ZERO,
                    v(half + 0.008, 0.06, half + 0.008),
                    BRASS,
                ));
            }
        }
    }
    make.target(v(0.06, 1.1, wide), v(x + 1.05, floor + 1.15, z), -1.0)
}

/// A ball over a second trapdoor winds down to dominoes that grow, up to the box that lights
/// the bulb.
fn finish(make: &mut Maker, hit: usize) {
    let post = Vec2::new(3.0, 3.35);
    let (radius, top, low) = (0.95, 2.65, 0.3);
    let start = post - Vec2::Y * radius;
    let door = v(start.x, 3.42, start.y);
    make.hatch(v(0.32, 0.04, 0.32), door, hit);
    for side in [-1.0, 1.0] {
        make.block(v(0.4, 0.2, 0.04), door + v(0.0, 0.22, side * 0.38), WOOD);
        make.block(v(0.04, 0.2, 0.34), door + v(side * 0.42, 0.24, 0.0), WOOD);
    }
    let r = 0.27;
    let mut ball = Body::new(Shape::Ball(r), door + Vec3::Y * (r + 0.05)).density(5.0);
    ball.color = 4;
    ball.drag = 0.35;
    ball.bounce = TAME;
    make.add(ball);
    make.wire(
        hit,
        &[
            v(4.1, 3.6, 1.95),
            v(4.1, 3.42, door.z),
            v(door.x + 0.45, 3.42, door.z),
        ],
    );
    make.wind(post, radius, (-FRAC_PI_2, TAU * 1.5), (top, low));
    let z = post.y + radius;
    make.chute(&[v(post.x + 0.02, low, z), v(2.1, 0.07, z)], 0.34);

    // The dominoes stand on a base, whose edge stops the ball and keeps marbles away.
    let (edge, base) = (1.85, 0.16);
    let bend = |x: f32| z - 0.25 * (1.0 - ((edge - x) * 1.4).cos());
    let way = |x: f32| {
        let slope = (bend(x - 0.05) - bend(x + 0.05)) / 0.1;
        Quat::from_rotation_y(slope.atan())
    };
    let count = 11;
    let mut x = edge;
    for k in 0..count {
        let half = 0.3 * 1.07_f32.powi(k);
        let thick = half * 0.13;
        if k == 0 {
            x -= thick + 0.01;
        }
        let shape = Shape::Cuboid(v(thick, half, half * 0.7));
        let body = Body::new(shape, v(x, base + half, bend(x))).color(k as usize);
        make.add(Body {
            turn: way(x),
            grip: 1.0,
            bounce: TAME,
            ..body.density(3.0)
        });
        x -= half * 0.92 + 0.05;
    }
    let half = v(0.3, 0.55, 0.5);
    x -= 0.12 + half.x * 0.5;
    let end = x - 0.5;
    let parts = 14;
    let step = (edge - end) / parts as f32;
    for k in 0..parts {
        let from = edge - step * k as f32;
        let (a, b) = (
            v(from, base, bend(from)),
            v(from - step, base, bend(from - step)),
        );
        let turn = way(from - step / 2.0);
        // Overlaps the next one, but not the edge.
        let long = a.distance(b) / 2.0 + if k == 0 { 0.0 } else { 0.05 };
        // A hair lower each, so that none shines through another.
        let half = v(long, base / 2.0, 0.5);
        let sunk = v(0.0, base / 2.0 + (k % 2) as f32 * 0.002, 0.0);
        make.fixed(half, (a + b) / 2.0 - sunk, turn, STONE);
    }
    let at = v(x, base + half.y, bend(x));
    let lit = make.target(half, at, 1.0);
    let bulb = make.gadget(Does::Bulb, Some(lit));
    let lamp = v(at.x - 0.4, 1.75, at.z - 0.9);
    make.wire(
        lit,
        &[
            v(at.x, 0.04, at.z - half.z),
            v(at.x, 0.04, lamp.z),
            v(lamp.x, 0.04, lamp.z),
        ],
    );
    make.block(v(0.32, 0.06, 0.32), v(lamp.x, 0.06, lamp.z), STONE);
    make.show(v(lamp.x, 0.65, lamp.z), v(0.09, 0.6, 0.09), STONE);
    make.show(v(lamp.x, 1.22, lamp.z), v(0.2, 0.16, 0.2), BRASS);
    let glass = make.show(lamp, Vec3::splat(0.52), PALE);
    glass.round = true;
    glass.gadget = Some(bulb);
}
