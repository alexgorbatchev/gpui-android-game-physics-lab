//! Mini golf. Each hole is a map of cells a meter wide, seen from above.

use bevy::math::{Mat3, Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Reach, Verdict};
use crate::{
    camera::Orbit,
    scene::{Body, GRASS, Joint, PALE, POND, RED, RUBBER, Recipe, SAND, STEEL, Shape, Trim, WOOD},
};

pub const NAMES: [&str; 9] = [
    "Straight in",
    "Dogleg",
    "Up the ramp",
    "The gate",
    "Sand trap",
    "Island",
    "Pinball",
    "Drop shot",
    "The works",
];

/// What the cells mean:
///
/// `.` grass, `s` sand, `o` a bumper, `#` a block, `G` where a gate slides, `~` water,
/// `T` the tee, `H` the hole, `1` raised grass, `h` a hole there,
/// `^ v < >` a ramp that rises that way, and a space is nothing at all.
///
/// The far end is at the top.
const MAPS: [&[&str]; 9] = [
    &[
        ".....", //
        "..H..", ".....", ".....", ".....", ".....", ".....", ".....", ".....", "..T..", ".....",
    ],
    &[
        "..........",
        "........H.",
        "..........",
        "..........",
        ".....     ",
        ".....     ",
        ".....     ",
        ".....     ",
        "..T..     ",
        ".....     ",
    ],
    &[
        "11111", "11h11", "11111", "11111", "^^^^^", "^^^^^", ".....", ".....", ".....", "..T..",
        ".....",
    ],
    &[
        ".....", "..H..", ".....", ".....", "GGGGG", ".....", ".....", ".....", ".....", "..T..",
        ".....",
    ],
    &[
        ".......", "...H...", ".......", "ss...ss", "sssssss", "sssssss", "ss#..ss", ".......",
        ".......", "...T...", ".......",
    ],
    &[
        "~~~~~~~", "~.....~", "~..H..~", "~.....~", "~~...~~", "~~~.~~~", "~~~.~~~", "~~...~~",
        "~.....~", "~..T..~", "~.....~",
    ],
    &[
        ".......", "...H...", ".......", ".o...o.", "...o...", ".o...o.", "...o...", ".......",
        ".......", "...T...", ".......",
    ],
    &[
        ".......", ".H.....", ".......", ".......", "####~~~", "1111111", "1111111", "1111111",
        "   ^^^^", "   ^^^^", "   ....", "   ....", "   .T..", "   ....",
    ],
    &[
        "11111111", "11h11111", "11111111", "11111111", "    ^^^^", "    ^^^^", "    GGGG",
        "........", "..o.....", "........", "~~....~~", "~~....~~", "...ss...", "........",
        "...T....", "........",
    ],
];

/// The strokes a good player needs.
const PARS: [u32; 9] = [2, 3, 2, 2, 2, 3, 3, 3, 4];

/// How high raised grass is, and how far down slabs go.
const RISE: f32 = 0.8;
const DEPTH: f32 = 0.7;
/// Half as wide as the hole, and how deep it is.
const CUP: f32 = 0.42;
const CUP_DEPTH: f32 = 0.55;
pub const BALL: f32 = 0.21;
/// How far the walls stand out of the grass, and half as thick as they are.
const RAIL: f32 = 0.36;
const THICK: f32 = 0.14;
/// The hardest stroke, in m/s, and how far to pull for it, in points.
const HARDEST: f32 = 11.0;
const PULL: f32 = 170.0;
/// A pull shorter than this plays nothing.
const SLACK: f32 = 14.0;
/// How grass and sand slow a rolling ball, in m/s².
const GRASS_DRAG: f32 = 1.7;
const SAND_DRAG: f32 = 7.5;
/// How fast a gate slides, in m/s, and how hard.
const GATE: f32 = 1.5;
/// Strokes over par after which the ball is picked up.
const MERCY: u32 = 5;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// What the ground is like.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ground {
    Nothing,
    Water,
    Grass,
    Sand,
    Ramp,
}

struct Map {
    rows: &'static [&'static str],
    wide: i32,
    long: i32,
}

impl Map {
    fn new(level: usize) -> Self {
        let rows = MAPS[level % MAPS.len()];
        Self {
            rows,
            wide: rows.iter().map(|row| row.len()).max().unwrap_or(0) as i32,
            long: rows.len() as i32,
        }
    }

    fn cell(&self, x: i32, z: i32) -> u8 {
        let row = usize::try_from(z).ok().and_then(|z| self.rows.get(z));
        let cell = usize::try_from(x).ok();
        row.zip(cell)
            .and_then(|(row, x)| row.as_bytes().get(x).copied())
            .unwrap_or(b' ')
    }

    /// The low corner of a cell.
    fn corner(&self, x: i32, z: i32) -> Vec2 {
        Vec2::new(
            x as f32 - self.wide as f32 / 2.0,
            z as f32 - self.long as f32 / 2.0,
        )
    }

    fn middle(&self, x: i32, z: i32) -> Vec2 {
        self.corner(x, z) + Vec2::splat(0.5)
    }

    fn under(&self, at: Vec3) -> (i32, i32) {
        let from = self.corner(0, 0);
        (
            (at.x - from.x).floor() as i32,
            (at.z - from.y).floor() as i32,
        )
    }

    fn find(&self, wanted: &[u8]) -> Option<(i32, i32)> {
        (0..self.long)
            .flat_map(|z| (0..self.wide).map(move |x| (x, z)))
            .find(|&(x, z)| wanted.contains(&self.cell(x, z)))
    }
}

fn ground(cell: u8) -> Ground {
    match cell {
        b' ' => Ground::Nothing,
        b'~' => Ground::Water,
        b's' => Ground::Sand,
        b'^' | b'v' | b'<' | b'>' => Ground::Ramp,
        _ => Ground::Grass,
    }
}

/// How high the ground is, at the top of a ramp.
fn height(cell: u8) -> f32 {
    match cell {
        b'1' | b'h' | b'^' | b'v' | b'<' | b'>' => RISE,
        _ => 0.0,
    }
}

fn block(recipe: &mut Recipe, low: Vec3, high: Vec3, color: u8) -> usize {
    let mut body = Body::wall(Shape::Cuboid((high - low) / 2.0), (low + high) / 2.0);
    body.color = color;
    recipe.bodies.push(body);
    recipe.bodies.len() - 1
}

/// Covers what `wanted` picks with rectangles, the largest first. A ball feels the seams
/// between them, so there should be few, and none where it rolls most.
///
/// The rectangles may end between cells: at the edges of the cup, the middle of which `hole`
/// gives, so that nothing covers it.
fn cover(
    map: &Map,
    hole: Option<Vec2>,
    wanted: impl Fn(u8) -> bool,
    mut place: impl FnMut(Vec2, Vec2),
) {
    let lines = |count: i32, from: f32, cup: Option<f32>| {
        let mut lines: Vec<f32> = (0..=count).map(|k| from + k as f32).collect();
        lines.extend(cup.into_iter().flat_map(|at| [at - CUP, at + CUP]));
        lines.sort_by(f32::total_cmp);
        lines
    };
    let from = map.corner(0, 0);
    let xs = lines(map.wide, from.x, hole.map(|at| at.x));
    let zs = lines(map.long, from.y, hole.map(|at| at.y));
    let (across, down) = (xs.len() - 1, zs.len() - 1);
    let mut free: Vec<bool> = (0..across * down)
        .map(|k| {
            let (x, z) = (k % across, k / across);
            let at = Vec2::new(xs[x] + xs[x + 1], zs[z] + zs[z + 1]) / 2.0;
            let in_cup = hole.is_some_and(|hole| (at - hole).abs().max_element() < CUP);
            let (x, z) = map.under(v(at.x, 0.0, at.y));
            !in_cup && wanted(map.cell(x, z))
        })
        .collect();
    loop {
        let mut best = (0.0, [0; 4]);
        for z in 0..down {
            for x in 0..across {
                // How far right every row down to this one goes.
                let mut right = across;
                for near in z..down {
                    let row = near * across;
                    right = (x..right).find(|x| !free[row + x]).unwrap_or(right);
                    if right <= x {
                        break;
                    }
                    let area = (xs[right] - xs[x]) * (zs[near + 1] - zs[z]);
                    if area > best.0 + 1e-4 {
                        best = (area, [x, z, right, near + 1]);
                    }
                }
            }
        }
        let (area, [x, z, right, near]) = best;
        if area == 0.0 {
            return;
        }
        for z in z..near {
            free[z * across + x..z * across + right].fill(false);
        }
        place(Vec2::new(xs[x], zs[z]), Vec2::new(xs[right], zs[near]));
    }
}

fn lay(recipe: &mut Recipe, map: &Map, hole: Vec2) {
    for top in [0.0, RISE] {
        let wanted =
            |cell: u8| matches!(ground(cell), Ground::Grass | Ground::Sand) && height(cell) == top;
        cover(map, Some(hole), wanted, |low, high| {
            let (low, high) = (v(low.x, -DEPTH, low.y), v(high.x, top, high.y));
            block(recipe, low, high, GRASS);
        });
    }
    // Sand is only another color. What it does to the ball is up to the game.
    let wanted = |cell: u8| ground(cell) == Ground::Sand;
    cover(map, None, wanted, |low, high| {
        let (half, middle) = ((high - low) / 2.0, (low + high) / 2.0);
        let at = v(middle.x, 0.0, middle.y) - recipe.bodies[0].at;
        let half = v(half.x, 0.012, half.y);
        recipe.trims.push(Trim::new(0, at, half, SAND));
    });
    let wanted = |cell: u8| ground(cell) == Ground::Water;
    cover(map, None, wanted, |low, high| {
        let (low, high) = (v(low.x, -DEPTH, low.y), v(high.x, -0.42, high.y));
        block(recipe, low, high, POND);
    });
    for (cell, way) in [
        (b'^', Vec3::NEG_Z),
        (b'v', Vec3::Z),
        (b'<', Vec3::NEG_X),
        (b'>', Vec3::X),
    ] {
        let wanted = |found: u8| found == cell;
        cover(map, None, wanted, |low, high| {
            let size = v(high.x - low.x, 0.0, high.y - low.y);
            let run = (size * way).length();
            let side = way.cross(Vec3::Y);
            let wide = (size * side).length();
            let middle = (low + high) / 2.0;
            let middle = v(middle.x, RISE / 2.0, middle.y);
            let slope = (way * run + Vec3::Y * RISE).normalize();
            let out = side.cross(slope);
            let half = v(wide / 2.0, 0.3, run.hypot(RISE) / 2.0);
            let mut body = Body::wall(Shape::Cuboid(half), middle - out * half.y);
            body.turn = Quat::from_mat3(&Mat3::from_cols(side, out, -slope));
            body.color = GRASS;
            recipe.bodies.push(body);
        });
    }
}

/// The walls around the course. They keep the ball in, except where there is water.
fn fence(recipe: &mut Recipe, map: &Map) {
    let solid = |x, z| !matches!(ground(map.cell(x, z)), Ground::Nothing);
    // Whether there is a wall between a cell and the one a step away, and how high.
    let wall = |x: i32, z: i32, (dx, dz): (i32, i32)| {
        (solid(x, z) && !solid(x + dx, z + dz)).then(|| height(map.cell(x, z)) + RAIL)
    };
    for (step, along) in [
        ((-1, 0), (0, 1)),
        ((1, 0), (0, 1)),
        ((0, -1), (1, 0)),
        ((0, 1), (1, 0)),
    ] {
        let (lines, length) = if along.0 == 1 {
            (map.long, map.wide)
        } else {
            (map.wide, map.long)
        };
        for line in 0..lines {
            let cell = |k: i32| {
                if along.0 == 1 { (k, line) } else { (line, k) }
            };
            let at = |k: i32| wall(cell(k).0, cell(k).1, step);
            let mut k = 0;
            while k < length {
                let Some(top) = at(k) else {
                    k += 1;
                    continue;
                };
                let from = k;
                while k < length && at(k) == Some(top) {
                    k += 1;
                }
                let (first, last) = (cell(from), cell(k - 1));
                let mut low = map.corner(first.0, first.1);
                let mut high = map.corner(last.0 + 1, last.1 + 1);
                // The strip just outside of that edge, longer by the corners.
                if along.0 == 1 {
                    let edge = if step.1 < 0 {
                        low.y - THICK
                    } else {
                        high.y + THICK
                    };
                    (low.y, high.y) = (edge - THICK, edge + THICK);
                    low.x -= THICK * 2.0;
                    high.x += THICK * 2.0;
                } else {
                    let edge = if step.0 < 0 {
                        low.x - THICK
                    } else {
                        high.x + THICK
                    };
                    (low.x, high.x) = (edge - THICK, edge + THICK);
                }
                let wall = block(
                    recipe,
                    v(low.x, -DEPTH, low.y),
                    v(high.x, top, high.y),
                    WOOD,
                );
                recipe.bodies[wall].bounce = Some(0.55);
            }
        }
    }
}

/// The hole, with a flag beside it.
fn dig(recipe: &mut Recipe, map: &Map, (x, z): (i32, i32)) -> Vec3 {
    let top = height(map.cell(x, z));
    let middle = map.middle(x, z);
    let (left, right) = (middle.x - CUP, middle.x + CUP);
    let (far, near) = (middle.y - CUP, middle.y + CUP);
    let cup = v(middle.x, top - CUP_DEPTH, middle.y);
    let floor = block(
        recipe,
        v(left, -DEPTH - 0.1, far),
        v(right, cup.y, near),
        STEEL,
    );
    let on = |at: Vec3| at - recipe.bodies[floor].at;
    let mut trims = vec![Trim::new(
        floor,
        on(cup + Vec3::Y * 0.01),
        v(CUP - 0.002, 0.012, CUP - 0.002),
        RUBBER,
    )];
    // A light rim makes it stand out from the grass.
    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let out = v(dx, 0.0, dz) * (CUP + 0.03) + v(0.0, CUP_DEPTH - 0.02, 0.0);
        let half = if dx == 0.0 {
            v(CUP + 0.06, 0.026, 0.03)
        } else {
            v(0.03, 0.026, CUP + 0.06)
        };
        trims.push(Trim::new(floor, on(cup + out), half, PALE));
        // Dark inside.
        let side = v(dx, 0.0, dz) * CUP + v(0.0, CUP_DEPTH / 2.0 - 0.02, 0.0);
        let half = v(dx.abs(), 0.0, dz.abs()) * 0.012
            + v(dz.abs() * CUP, CUP_DEPTH / 2.0 - 0.02, dx.abs() * CUP);
        trims.push(Trim::new(floor, on(cup + side), half, RUBBER));
    }
    let pole = cup + v(0.0, CUP_DEPTH / 2.0 + 0.95, -CUP + 0.04);
    trims.push(Trim::new(floor, on(pole), v(0.025, 1.2, 0.025), PALE));
    trims.push(Trim::new(
        floor,
        on(pole + v(0.33, 0.95, 0.0)),
        v(0.32, 0.2, 0.02),
        RED,
    ));
    recipe.trims.extend(trims);
    cup
}

/// Something that slides from side to side, and the joint whose motor moves it.
struct Gate {
    body: usize,
    slide: usize,
    /// How far it goes from its middle.
    room: f32,
    home: f32,
    way: f32,
}

fn obstacles(recipe: &mut Recipe, map: &Map) -> Vec<Gate> {
    let mut gates = Vec::new();
    for z in 0..map.long {
        for x in 0..map.wide {
            let at = map.middle(x, z);
            match map.cell(x, z) {
                b'#' => {
                    let (low, high) = (map.corner(x, z), map.corner(x + 1, z + 1));
                    let block = block(
                        recipe,
                        v(low.x, 0.0, low.y),
                        v(high.x, RISE + RAIL, high.y),
                        WOOD,
                    );
                    recipe.bodies[block].bounce = Some(0.55);
                }
                b'o' => {
                    let mut post = Body::wall(Shape::Ball(0.42), v(at.x, 0.1, at.y));
                    post.color = RED;
                    post.bounce = Some(1.0);
                    recipe.bodies.push(post);
                }
                b'G' if map.cell(x - 1, z) != b'G' => {
                    let mut end = x;
                    while map.cell(end, z) == b'G' {
                        end += 1;
                    }
                    let wide = (end - x) as f32;
                    let middle = (map.corner(x, z).x + map.corner(end, z).x) / 2.0;
                    let half = v(wide * 0.24, 0.3, 0.14);
                    let home = v(middle, half.y + 0.03, at.y);
                    let mut gate = Body::new(Shape::Cuboid(half), home);
                    gate.color = RED;
                    gate.density = 30.0;
                    gate.grip = 0.0;
                    let body = recipe.bodies.len();
                    recipe.bodies.push(gate);
                    let room = wide / 2.0 - half.x - 0.05;
                    gates.push(Gate {
                        body,
                        slide: recipe.joints.len(),
                        room: room - 0.12,
                        home: middle,
                        way: 1.0,
                    });
                    recipe.joints.push(Joint {
                        a: 0,
                        b: body,
                        anchor: home,
                        limits: Some((-room, room)),
                        slide: Some(Vec3::X),
                        axis: None,
                        hold: 2000.0,
                    });
                }
                _ => {}
            }
        }
    }
    gates
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let map = Map::new(level);
    let mut recipe = Recipe::default();
    let hole = map.find(b"Hh").unwrap_or_default();
    lay(&mut recipe, &map, map.middle(hole.0, hole.1));
    fence(&mut recipe, &map);
    let cup = dig(&mut recipe, &map, hole);
    let gates = obstacles(&mut recipe, &map);
    let tee = map.find(b"T").unwrap_or_default();
    let tee = map.middle(tee.0, tee.1);
    let spot = v(tee.x, BALL, tee.y);
    let mut ball = Body::new(Shape::Ball(BALL), spot);
    ball.color = PALE;
    ball.density = 8.0;
    // It slides rather than rolls: spin would work against how the grass slows it, and nobody
    // sees a white ball turn.
    ball.grip = 0.0;
    let index = recipe.bodies.len();
    recipe.bodies.push(ball);
    let golf = Golf {
        par: PARS[level % PARS.len()],
        map,
        cup,
        gates,
        ball: index,
        at: spot,
        spot,
        strokes: 0,
        state: State::Ready,
        pull: None,
        note: None,
        verdict: None,
    };
    (recipe, Box::new(golf))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ready,
    /// How long it has been on its way, and how long it has hardly moved.
    Rolling(f32, f32),
    /// How long it has been in the cup.
    Sunk(f32),
    Over,
}

struct Golf {
    map: Map,
    par: u32,
    cup: Vec3,
    gates: Vec<Gate>,
    ball: usize,
    /// Where the ball is, and where it was played from.
    at: Vec3,
    spot: Vec3,
    strokes: u32,
    state: State,
    /// The stroke being aimed, as a velocity.
    pull: Option<Vec3>,
    /// What just happened, and for how much longer to say so.
    note: Option<(&'static str, f32)>,
    verdict: Option<Verdict>,
}

impl Golf {
    fn finish(&mut self) {
        self.state = State::Over;
        let over = self.strokes as i32 - self.par as i32;
        let title = match (self.strokes, over) {
            (1, _) => "Hole in one!".into(),
            (_, -2) => "Eagle!".into(),
            (_, -1) => "Birdie!".into(),
            (_, 0) => "Par".into(),
            (_, 1) => "Bogey".into(),
            (_, over) => format!("{over} over par"),
        };
        self.verdict = Some(Verdict {
            title,
            text: match self.strokes {
                1 => format!("One stroke. Par is {}.", self.par),
                k => format!("{k} strokes. Par is {}.", self.par),
            },
            stars: Some(match over {
                ..=0 => 3,
                1 => 2,
                _ => 1,
            }),
            score: Some(self.strokes),
        });
    }

    fn give_up(&mut self) {
        self.state = State::Over;
        self.verdict = Some(Verdict {
            title: "Picked up".into(),
            text: format!("{} strokes without finding the hole.", self.strokes),
            stars: Some(0),
            score: None,
        });
    }

    /// The ball lies still, so the next stroke can be played.
    fn settle(&mut self) {
        if self.strokes >= self.par + MERCY {
            self.give_up();
        } else {
            self.state = State::Ready;
        }
    }
}

impl Game for Golf {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        for gate in &mut self.gates {
            let off = field.at(gate.body).x - gate.home;
            if off * gate.way > gate.room {
                gate.way = -gate.way;
            }
            field.world.drive(gate.slide, gate.way * GATE, 2000.0);
        }
        self.at = field.at(self.ball);
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left < 0.0 {
                self.note = None;
            }
        }
        let off = self.at - self.cup;
        let sunk = off.x.abs() < CUP && off.z.abs() < CUP && off.y < CUP_DEPTH - 0.05;
        match self.state {
            State::Over => {}
            State::Sunk(since) if since > 0.8 => self.finish(),
            State::Sunk(since) => self.state = State::Sunk(since + dt),
            _ if sunk => self.state = State::Sunk(0.0),
            State::Ready => {}
            State::Rolling(since, still) => {
                let (x, z) = self.map.under(self.at);
                let on = ground(self.map.cell(x, z));
                if self.at.y < -0.12 || on == Ground::Nothing && self.at.y < 0.1 {
                    self.strokes += 1;
                    self.note = Some((
                        if on == Ground::Water {
                            "Splash. One stroke more."
                        } else {
                            "Out of bounds. One stroke more."
                        },
                        4.0,
                    ));
                    field.world.place(self.ball, self.spot, Quat::IDENTITY);
                    self.at = self.spot;
                    return self.settle();
                }
                let velocity = field.world.velocity(self.ball);
                let flat = velocity.with_y(0.0);
                let drag = match on {
                    Ground::Sand => SAND_DRAG,
                    Ground::Grass => GRASS_DRAG,
                    _ => 0.0,
                };
                // Grass and sand give way under a ball, which no engine knows.
                let lies = velocity.y.abs() < 0.6;
                if lies && drag > 0.0 {
                    let slower = flat.clamp_length_max((flat.length() - drag * dt).max(0.0));
                    field.world.push(self.ball, slower.with_y(velocity.y));
                }
                let still = if velocity.length() < 0.12 && on != Ground::Ramp {
                    still + dt
                } else {
                    0.0
                };
                self.state = State::Rolling(since + dt, still);
                if still > 0.25 || since > 30.0 {
                    field.world.place(self.ball, self.at, Quat::IDENTITY);
                    self.settle();
                }
            }
        }
    }

    fn reach(&self) -> Reach {
        match self.state {
            State::Ready => Reach::Near(self.at),
            _ => Reach::Nowhere,
        }
    }

    fn aim(&mut self, by: Vec2, yaw: f32) {
        let long = by.length();
        self.pull = (long > SLACK).then(|| {
            let share = ((long - SLACK) / PULL).min(1.0);
            // The ball goes the other way, as from a slingshot.
            let way = Quat::from_rotation_y(yaw) * v(-by.x, 0.0, -by.y).normalize();
            way * HARDEST * (0.06 + 0.94 * share)
        });
    }

    fn release(&mut self, field: &mut Field) {
        let Some(velocity) = self.pull.take() else {
            return;
        };
        if self.state != State::Ready {
            return;
        }
        self.spot = self.at;
        self.strokes += 1;
        self.note = None;
        self.state = State::Rolling(0.0, 0.0);
        field.world.push(self.ball, velocity);
    }

    fn cancel(&mut self) {
        self.pull = None;
    }

    fn view(&self) -> (Vec3, f32) {
        // Toward the hole, so that both are in view.
        let way = (self.cup - self.at).with_y(0.0);
        // Farther from a course that is wider than the screen.
        let off = 0.58 * (self.map.wide as f32 / 7.0).max(1.0);
        (self.at + way.clamp_length_max(3.4) + Vec3::Y * 0.2, off)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.0,
            pitch: 0.85,
            ..Orbit::default()
        }
    }

    fn trace(&self, _gravity: f32) -> Vec<Vec3> {
        let Some(velocity) = self.pull else {
            return Vec::new();
        };
        let share = velocity.length() / HARDEST;
        let way = velocity.normalize();
        let dots = (share * 14.0).ceil() as usize;
        (1..=dots)
            .map(|k| self.at + way * (BALL + 0.32 * k as f32))
            .collect()
    }

    fn hud(&self) -> Hud {
        let hint = match (self.note, self.state) {
            (Some((note, _)), _) => Some(note.into()),
            (None, State::Ready) if self.strokes == 0 => {
                Some("Pull back from the ball, let go, and find the hole.".into())
            }
            _ => None,
        };
        Hud {
            facts: vec![
                ("Par", self.par.to_string()),
                ("Strokes", self.strokes.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
