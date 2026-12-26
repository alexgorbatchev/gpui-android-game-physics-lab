//! Truck parking: drive an 18-wheeler and stand its 53-foot trailer where it belongs.

mod cab;
mod drive;
mod eye;
mod lots;

use std::sync::Arc;

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::{Field, Game, Hud, Reach, Sight, Sign, Tip, Touch, Verdict};
use crate::{
    camera::Orbit,
    scene::{
        LAMP, PALE, RED, Recipe, Trim, UNSEEN,
        semi::{Bay, HALF_WIDTH, Look, NOSE, TAIL, Yard, ahead},
    },
};
pub use cab::{Cab, GEARS, HUB, Places, RIM, Spot, TURNS};
pub use drive::{Controls, Gear};
use drive::{Drive, wrap};
use eye::{Eye, Truck};
use lots::{Kind, PARS};

pub use lots::NAMES;

/// How far off the trailer may stand: its back to the side, short of the line and past it, in
/// meters, and how far it may be turned, in radians.
const ASIDE: f32 = 0.45;
const SHORT: [f32; 2] = [0.45, 1.0];
const PAST: f32 = 0.8;
const TURNED: f32 = 0.06;
/// As straight as anyone could want.
const NEAT: (f32, f32) = (0.2, 0.021);
/// What costs points, as on a driving test: a cone, a touch, a fold and each further pull-up.
const CONE: u32 = 2;
const TOUCH: u32 = 4;
const FOLDED: u32 = 2;
/// How many times the driver may pull ahead again for nothing.
const FREE: u32 = 2;
/// More points than this end the level.
const MOST: u32 = 12;
/// How many seconds a point counts for in the record.
const WORTH: u32 = 5;
/// How fast a truck may meet what stands still before something breaks, in m/s, and how fast
/// it may meet a dock without a point.
const CRASH: f32 = 1.35;
const BUMP: f32 = 0.6;
/// How long it must stand in the bay, and how long news stays on the screen, in seconds.
const REST: f32 = 0.7;
const NEWS: f32 = 3.2;
/// Lighter things are not the truck, in kilograms.
const HEAVY: f32 = 5_000.0;

struct Thing {
    body: usize,
    kind: Kind,
    from: Vec3,
    /// A cone that fell, or something the truck touches now.
    met: bool,
}

/// How the trailer stands in its bay.
#[derive(Clone, Copy, Debug, Default)]
struct Fit {
    /// How far its back is off to the side, and how far it still has to go, in meters.
    aside: f32,
    left: f32,
    turned: f32,
}

impl Fit {
    fn straight(self) -> bool {
        self.aside.abs() < ASIDE && self.turned.abs() < TURNED
    }

    fn deep(self, dock: bool) -> bool {
        self.left < SHORT[usize::from(!dock)] && self.left > -PAST
    }
}

struct Parking {
    level: usize,
    bay: Bay,
    yard: Arc<Yard>,
    things: Vec<Thing>,
    /// The first of the trims that mark the bay.
    marks: usize,
    drive: Drive,
    hands: Hands,
    eye: Eye,
    truck: Truck,
    fit: Fit,
    /// Seconds since the player first did something.
    clock: f32,
    begun: bool,
    points: u32,
    touches: u32,
    cones: u32,
    /// How often it pulled ahead after backing up, and what tells.
    pulls: u32,
    /// Meters gone in one direction: above 0 ahead.
    run: f32,
    backed: bool,
    folded: bool,
    /// How fast it went one step ago, for a crash stops it at once.
    pace: f32,
    news: Option<(String, f32)>,
    rest: f32,
    verdict: Option<Verdict>,
}

use cab::Hands;

/// How a time reads.
pub fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Marks the bay on the ground: two sides, the line at its end, and an arrow for the way in.
fn mark(recipe: &mut Recipe, bay: Bay) {
    let turn = Quat::from_rotation_y(bay.heading);
    let mut strip = |x: f32, z: f32, half: Vec2, slant: f32| {
        let mut trim = Trim::new(
            0,
            bay.at + turn * vec3(x, 0.02, z) + Vec3::Y * 0.5,
            vec3(half.x, 0.012, half.y),
            PALE,
        );
        trim.turn = turn * Quat::from_rotation_y(slant);
        recipe.trims.push(trim);
    };
    let long = (NOSE - TAIL) / 2.0;
    for side in [-1.0, 1.0] {
        strip(side * bay.half, long, Vec2::new(0.11, long), 0.0);
    }
    let end = if bay.through { 2.0 * long } else { 0.0 };
    let way = if bay.through { -1.0 } else { 1.0 };
    strip(0.0, end - way * 0.25, Vec2::new(bay.half + 0.11, 0.16), 0.0);
    for z in [4.0, 7.0, 10.0] {
        for side in [-1.0, 1.0] {
            strip(side * 0.55, z, Vec2::new(0.12, 0.85), way * side * 0.75);
        }
    }
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let mut lot = lots::lot(level);
    let marks = lot.recipe.trims.len();
    mark(&mut lot.recipe, lot.bay);
    let things = lot.things.iter().map(|&(body, kind)| Thing {
        body,
        kind,
        from: lot.recipe.bodies[body].at,
        met: false,
    });
    let truck = [lot.tractor, lot.trailer].map(|k| {
        let body = &lot.recipe.bodies[k];
        (body.at, body.turn)
    });
    let mut game = Parking {
        level,
        bay: lot.bay,
        things: things.collect(),
        yard: Arc::new(lot.yard),
        marks,
        drive: Drive::new(lot.tractor, lot.trailer),
        hands: Hands::new(lot.gear),
        eye: Eye::new(0.0),
        truck,
        fit: Fit::default(),
        clock: 0.0,
        begun: false,
        points: 0,
        touches: 0,
        cones: 0,
        pulls: 0,
        run: 0.0,
        backed: false,
        folded: false,
        pace: 0.0,
        news: None,
        rest: 0.0,
        verdict: None,
    };
    game.measure();
    game.look(1.0);
    (lot.recipe, Box::new(game))
}

impl Parking {
    /// The middle of the trailer's back, on the ground.
    fn tail(&self) -> Vec3 {
        let (at, turn) = self.truck[1];
        at + turn * (Vec3::Z * TAIL)
    }

    fn measure(&mut self) {
        let way = ahead(self.bay.heading);
        let off = self.tail() - self.bay.at;
        let nose = self.truck[1].1 * Vec3::Z;
        // It may go in either way ahead only if it is driven through.
        let on = if self.through() { -1.0 } else { 1.0 };
        self.fit = Fit {
            aside: off.dot(Vec3::Y.cross(way)),
            left: off.dot(way) * on,
            turned: wrap(nose.x.atan2(nose.z) - self.bay.heading),
        };
    }

    /// Whether the bay is entered ahead.
    fn through(&self) -> bool {
        self.level == 0
    }

    fn look(&mut self, dt: f32) {
        let far = self.tail().distance(self.bay.at);
        // A bay that is far off comes into view as the truck nears it.
        let near = 1.0 - ((far - 48.0) / 14.0).clamp(0.0, 1.0);
        let turn = Quat::from_rotation_y(self.bay.heading);
        let middle = self.truck[1].0;
        let points: Vec<Vec3> = [
            vec3(-HALF_WIDTH, 0.0, -1.0),
            vec3(HALF_WIDTH, 0.0, -1.0),
            vec3(0.0, 0.0, 9.0),
        ]
        .iter()
        .map(|&at| middle.lerp(self.bay.at + turn * at, near))
        .collect();
        let area = self.hands.area();
        let fold = self.drive.state.fold;
        self.eye.follow(self.truck, &points, area, fold, dt);
    }

    fn say(&mut self, news: impl Into<String>) {
        self.news = Some((news.into(), NEWS));
    }

    fn fail(&mut self, title: &str, text: String) {
        self.verdict = Some(Verdict {
            title: title.into(),
            text,
            stars: Some(0),
            score: None,
        });
    }

    /// Notices what the truck knocks over and touches.
    fn mind(&mut self, field: &mut Field) {
        let pace = self.pace;
        let mut hit = None;
        for k in 0..self.things.len() {
            let Thing {
                body,
                kind,
                from,
                met,
            } = self.things[k];
            if kind == Kind::Cone {
                if met {
                    continue;
                }
                let (at, turn) = field.world.pose(body);
                if at.distance(from) > 0.35 || (turn * Vec3::Y).y < 0.8 {
                    self.things[k].met = true;
                    self.cones += 1;
                    self.points += CONE;
                    field.thump(0.3);
                    self.say(format!("A cone. {CONE} points."));
                }
                continue;
            }
            let touching = field.world.touched(body, HEAVY);
            if touching && !met {
                hit = Some(kind);
            }
            self.things[k].met = touching;
        }
        let Some(kind) = hit else { return };
        field.thump((pace / CRASH).clamp(0.25, 1.0));
        let what = if kind == Kind::Dock { "dock" } else { "side" };
        if pace > CRASH {
            self.fail(
                "Crunch",
                "That was too fast to call it a touch. Creep when something is near.".into(),
            );
        } else if kind == Kind::Dock && pace < BUMP {
            // What the rubber on a dock is for.
            if self.fit.straight() {
                self.say("Against the dock. Set the brake: P.");
            }
        } else {
            self.touches += 1;
            self.points += TOUCH;
            self.say(format!("You hit the {what}. {TOUCH} points."));
        }
    }

    /// Counts how often it goes ahead again after it went back.
    fn count(&mut self, dt: f32) {
        let step = self.drive.state.speed * dt;
        self.run = if self.run * step < 0.0 && step.abs() > 1e-4 {
            step
        } else {
            self.run + step
        };
        if self.run < -1.5 {
            self.backed = true;
        }
        if self.backed && self.run > 0.6 {
            self.backed = false;
            self.pulls += 1;
            if self.pulls > FREE {
                self.points += 1;
                self.say(format!("Pull-up {}. 1 point.", self.pulls));
            } else {
                self.say(format!("Pull-up {} of {FREE} free ones.", self.pulls));
            }
        }
        let jammed = self.drive.state.jammed;
        if jammed && !self.folded {
            self.points += FOLDED;
            self.say(format!("Jackknifed. {FOLDED} points. Pull ahead."));
        }
        // Once more only after it has opened up again.
        self.folded = jammed || self.folded && self.drive.state.fold.abs() > drive::FOLD - 0.2;
    }

    /// Lights up the lines the trailer is right with.
    fn light(&self, field: &mut Field) {
        let (straight, deep) = (self.fit.straight(), self.fit.deep(self.bay.dock));
        let near = self.fit.left < 20.0;
        for (k, trim) in field.trims[self.marks..].iter_mut().enumerate() {
            trim.color = match k {
                0 | 1 if straight => LAMP,
                // Over a line, or on its way over it.
                0 | 1 if near && self.over(k) => RED,
                2 if straight && deep => LAMP,
                0..=2 => PALE,
                // The arrow is in the way once the trailer is over it.
                _ if self.fit.left < 14.0 && self.fit.aside.abs() < 3.0 => UNSEEN,
                _ => PALE,
            };
            if trim.color == UNSEEN {
                trim.half = Vec3::ZERO;
            }
        }
    }

    /// Whether the trailer's back is over one of the bay's sides.
    fn over(&self, side: usize) -> bool {
        let side = side as f32 * 2.0 - 1.0;
        self.fit.left > -1.0 && self.fit.aside * side + HALF_WIDTH > self.bay.half
    }

    fn decide(&mut self) {
        let neat = self.fit.aside.abs() < NEAT.0 && self.fit.turned.abs() < NEAT.1;
        let quick = self.clock <= PARS[self.level];
        let mut lost = Vec::new();
        if self.points > 0 {
            lost.push(match self.points {
                1 => "1 point".to_string(),
                k => format!("{k} points"),
            });
        }
        if !neat {
            lost.push("a little crooked".into());
        }
        if !quick {
            lost.push(format!("over {}", clock(PARS[self.level] as u32)));
        }
        let stars = match (self.points, neat, quick) {
            (0, true, true) => 3,
            (0..=4, ..) => 2,
            _ => 1,
        };
        let seconds = self.clock.ceil() as u32;
        let how = if lost.is_empty() {
            "No penalty, straight and in good time.".to_string()
        } else {
            format!("It cost you: {}.", lost.join(", "))
        };
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Parked like a pro".into(),
                2 => "Parked".into(),
                _ => "Parked, somehow".into(),
            },
            text: format!(
                "{}, {:.0} cm off and {:.1}° turned. {how}",
                clock(seconds),
                self.fit.aside.abs() * 100.0,
                self.fit.turned.abs().to_degrees(),
            ),
            stars: Some(stars),
            score: Some(seconds + self.points * WORTH),
        });
    }

    /// Whether it stands where it belongs.
    fn home(&self) -> bool {
        self.fit.straight() && self.fit.deep(self.bay.dock)
    }

    fn hint(&self) -> Option<String> {
        if let Some((news, _)) = &self.news {
            return Some(news.clone());
        }
        let gear = self.hands.gear;
        let still = self.drive.state.speed.abs() < 0.1;
        if self.home() {
            return Some(
                match gear {
                    Gear::Park => "Hold still…",
                    _ if still => "In the bay. Set the brake: P.",
                    _ => "In the bay. Stop, then P.",
                }
                .into(),
            );
        }
        if gear == Gear::Park && self.begun {
            return Some(format!("Not there yet: {}. D or R goes on.", self.gap()));
        }
        if self.fit.left.abs() < 13.0 && self.fit.turned.abs() < 0.9 && self.begun {
            let gap = self.gap();
            return Some(gap[..1].to_uppercase() + &gap[1..]);
        }
        let text = match (self.level, self.begun) {
            (0, false) => "Left thumb steers, right thumb pushes GO up.",
            (0, true) => "Swing wide: the trailer cuts the corner.",
            (1, false) => "GO backs up in R. Steer to where the tail should go.",
            (1, true) => "Small turns, undone early. Lost it? D, pull ahead.",
            (2, false) => "Send the tail across, then straighten behind it.",
            (3, false) => "In R, steer right first, then left to catch the tail.",
            (4, false) => "Drive past the free door, then back in with R.",
            (5, false) => "The blind side. VIEW looks along the trailer.",
            (6, false) => "Drive past the space, then back in along the curb.",
            (7, false) => "One space left. Mind your neighbors, they sleep.",
            (8, false) => "The dock is behind the barriers. Swing wide.",
            (9, false) => "The last door, and little room. Fold it early.",
            _ => return None,
        };
        Some(text.into())
    }

    /// What is still wrong, in words.
    fn gap(&self) -> String {
        let Fit {
            aside,
            left,
            turned,
        } = self.fit;
        let left = if left < -PAST {
            format!("{:.1} m too far", -left)
        } else {
            format!("{:.1} m to go", left.max(0.0))
        };
        format!(
            "{:.1} m off, turned {:.0}°, {left}",
            aside.abs(),
            turned.abs().to_degrees()
        )
    }
}

impl Game for Parking {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.hands.step(dt);
        let asked = self.hands.controls();
        let over = self.verdict.is_some();
        let to = if over {
            Controls {
                brake: 0.5,
                throttle: 0.0,
                ..asked
            }
        } else {
            asked
        };
        self.drive.step(field.world, to, dt, gravity);
        let tail = self.tail();
        self.truck = [self.drive.tractor, self.drive.trailer].map(|k| field.world.pose(k));
        let swing = self.tail().distance(tail) / dt;
        self.measure();
        self.look(dt);
        if let Some((_, left)) = &mut self.news {
            *left -= dt;
            if *left <= 0.0 {
                self.news = None;
            }
        }
        if over {
            return;
        }
        self.begun |= asked.throttle > 0.0;
        if self.begun {
            self.clock += dt;
        }
        self.count(dt);
        self.mind(field);
        self.light(field);
        self.pace = swing.max(self.drive.state.speed.abs());
        if self.verdict.is_none() && self.points > MOST {
            self.fail(
                "Too many points",
                format!("More than {MOST} points fail the test. Slow down and look twice."),
            );
        }
        let set = self.hands.gear == Gear::Park && self.drive.state.speed.abs() < 0.05;
        self.rest = if set && self.home() {
            self.rest + dt
        } else {
            0.0
        };
        if self.verdict.is_none() && self.rest > REST {
            self.decide();
        }
        if self.verdict.is_some() {
            self.hands.drop();
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, field: &mut Field) -> bool {
        self.hands.latch = field.feel.fingers.is_none();
        if touch == Touch::Press {
            // A quick tap may be over before the next frame.
            self.hands.land(tip.at, tip.area);
        }
        true
    }

    fn fingers(&mut self, at: &[Vec2], area: Vec2) {
        self.hands.follow(at, area);
        let look = std::mem::take(&mut self.hands.look);
        self.eye.turn(look.by);
        self.eye.near(look.nearer);
        if look.next {
            self.eye.view = self.eye.view.next();
        }
    }

    fn typed(&mut self, key: &str, down: bool) -> bool {
        self.hands.latch = true;
        self.hands.typed(key, down)
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::Y, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.eye.sight(self.truck))
    }

    fn sun(&self) -> Option<Vec3> {
        Some(vec3(-9.0, 16.0, 7.0))
    }

    fn signs(&self) -> Vec<Sign> {
        let far = self.tail().distance(self.bay.at) > 55.0;
        let at = self.bay.at + ahead(self.bay.heading) * 8.0;
        let sign = Sign {
            at,
            size: 2.4,
            color: 0xc8_ff_3a,
        };
        if far && self.verdict.is_none() {
            vec![sign]
        } else {
            Vec::new()
        }
    }

    fn semi(&self) -> Option<Look> {
        Some(Look {
            tractor: self.drive.tractor,
            trailer: self.drive.trailer,
            tires: self.drive.tires(),
            braking: self.drive.braking(),
            backing: self.hands.gear == Gear::Back,
            yard: self.yard.clone(),
        })
    }

    fn cab(&self) -> Option<Cab> {
        if self.verdict.is_some() {
            return None;
        }
        let controls = self.hands.controls();
        let still = self.drive.state.speed.abs() < 0.1;
        Some(Cab {
            places: self.hands.places(),
            turned: self.hands.turned,
            lock: self.drive.lock / drive::LOCK,
            throttle: controls.throttle,
            brake: controls.brake,
            gear: self.hands.gear,
            view: self.eye.view.name(),
            speed: self.drive.state.speed * 3.6,
            wanted: (self.home() && still && self.hands.gear != Gear::Park).then_some(Gear::Park),
        })
    }

    fn hud(&self) -> Hud {
        let seconds = self.clock.ceil() as u32;
        Hud {
            facts: vec![
                ("Penalty", self.points.to_string()),
                ("Time", clock(seconds)),
            ],
            hint: self.hint(),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
