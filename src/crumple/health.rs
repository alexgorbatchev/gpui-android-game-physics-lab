//! What damage does to a car beyond its looks: a radiator that leaks until the engine seizes,
//! steering that is bent, tires that torn metal cuts, and doors that no longer shut. And a list
//! of all that is wrong with it.

use super::{
    car::Shot,
    lattice::{Class, Node, lattice},
    make::Make,
    shell::Owner,
};

/// How a door, the hood or the hatch is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Held {
    #[default]
    Shut,
    /// Its latch gave way. How far it is open, in radians.
    Loose(f32),
    Torn,
}

/// In degrees Celsius: as it runs, once it loses power, and when it seizes.
const WARM: f32 = 90.0;
pub const HOT: f32 = 112.0;
const SEIZES: f32 = 150.0;
/// How bent what is around the radiator must be for it to leak.
const LEAKS: f32 = 0.12;
/// How far bent metal rubs along a tire before it is through, in meters.
const TOUGH: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct Health {
    /// How much coolant is left, and how fast it runs out, in shares a second.
    pub coolant: f32,
    pub leak: f32,
    pub heat: f32,
    pub seized: bool,
    /// How much of its way the steering lost, from 0 to 1, and how far it pulls to the left when
    /// it is let go, in radians.
    pub stuck: f32,
    pub pull: f32,
    /// How much of the cabin's room is left.
    pub room: f32,
    /// How far through each tire is, and which are flat.
    cut: [f32; 4],
    pub flat: [bool; 4],
    pub gates: [Held; 6],
}

impl Default for Health {
    fn default() -> Self {
        Self {
            coolant: 1.0,
            leak: 0.0,
            heat: WARM,
            seized: false,
            stuck: 0.0,
            pull: 0.0,
            room: 1.0,
            cut: [0.0; 4],
            flat: [false; 4],
            gates: [Held::Shut; 6],
        }
    }
}

impl Health {
    /// Goes on for `dt` seconds. `bent` is how bent the front around the radiator is, and `load`
    /// how hard the engine works, from 0 to 1.
    pub fn run(&mut self, dt: f32, bent: f32, load: f32, runs: bool) {
        self.leak = ((bent - LEAKS) * 0.22).clamp(0.0, 0.12);
        self.coolant = (self.coolant - self.leak * dt).max(0.0);
        let cools = (self.coolant / 0.45).min(1.0);
        let gain = if runs { 1.4 + 4.2 * load } else { 0.0 };
        // Without coolant only the air is left.
        self.heat += gain * (1.0 - cools) * dt;
        let sheds = 0.35 * cools + 0.012;
        self.heat += (WARM - self.heat) * sheds * dt;
        self.seized |= self.heat > SEIZES;
    }

    /// How much of its power the engine has left.
    pub fn power(&self) -> f32 {
        1.0 - 0.65 * ((self.heat - HOT) / (SEIZES - HOT)).clamp(0.0, 1.0)
    }

    /// Metal goes `far` meters along a tire. Says whether that is the end of it.
    pub fn rub(&mut self, wheel: usize, far: f32) -> bool {
        self.cut[wheel] += far / TOUGH;
        self.cut[wheel] >= 1.0 && self.burst(wheel)
    }

    pub fn burst(&mut self, wheel: usize) -> bool {
        !std::mem::replace(&mut self.flat[wheel], true)
    }
}

/// How bad something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Fine,
    Light,
    Bad,
    Gone,
}

fn average(make: Make, bent: &[u8], of: impl Fn(&Node) -> bool) -> f32 {
    let nodes = lattice(make).nodes.iter().zip(bent);
    let (sum, count) = nodes
        .filter(|(node, _)| of(node))
        .fold((0.0, 0.0), |(sum, count), (_, &bent)| {
            (sum + f32::from(bent) * (1.0 / 255.0), count + 1.0)
        });
    sum / f32::max(count, 1.0)
}

/// How bent the front is where the radiator sits.
pub fn radiator(make: Make, bent: &[u8]) -> f32 {
    average(make, bent, |Node { like, .. }| {
        like.z > 1.75 && like.x.abs() < 0.45 && (0.35..0.8).contains(&like.y)
    })
}

fn word(bent: f32) -> (&'static str, Grade) {
    match bent {
        bent if bent < 0.012 => ("Fine", Grade::Fine),
        bent if bent < 0.12 => ("Dented", Grade::Light),
        bent if bent < 0.35 => ("Bent", Grade::Bad),
        _ => ("Crushed", Grade::Gone),
    }
}

const WHEELS: [&str; 4] = [
    "Wheel, front left",
    "Wheel, front right",
    "Wheel, rear left",
    "Wheel, rear right",
];

/// One line of the list.
#[derive(Clone, Debug)]
pub struct Line {
    pub part: &'static str,
    pub state: String,
    pub grade: Grade,
}

fn line(part: &'static str, (state, grade): (impl Into<String>, Grade)) -> Line {
    Line {
        part,
        state: state.into(),
        grade,
    }
}

/// What still works, and what does not.
pub fn works(shot: &Shot) -> Vec<Line> {
    let (health, wear) = (&shot.health, &shot.wear);
    let engine = if wear.charred() {
        ("Burnt out".to_owned(), Grade::Gone)
    } else if health.seized {
        ("Seized".to_owned(), Grade::Gone)
    } else if !shot.runs {
        ("Off".to_owned(), Grade::Bad)
    } else if health.heat > HOT {
        let left = health.power() * 100.0;
        (format!("Overheats, {left:.0}% power"), Grade::Bad)
    } else {
        ("Runs".to_owned(), Grade::Fine)
    };
    let coolant = health.coolant * 100.0;
    let radiator = if health.coolant <= 0.0 {
        ("Empty".to_owned(), Grade::Gone)
    } else if health.leak > 0.0 {
        (format!("Leaks, {coolant:.0}% left"), Grade::Bad)
    } else {
        ("Tight".to_owned(), Grade::Fine)
    };
    let pull = health.pull.to_degrees();
    let steering = if wear.lost[0] || wear.lost[1] {
        ("Gone".to_owned(), Grade::Gone)
    } else if pull.abs() > 0.8 {
        let side = if pull > 0.0 { "left" } else { "right" };
        (format!("Pulls {side} by {:.0}°", pull.abs()), Grade::Bad)
    } else if health.stuck > 0.1 {
        ("Turns less far".to_owned(), Grade::Light)
    } else {
        ("Straight".to_owned(), Grade::Fine)
    };
    let mut all = vec![
        line("Engine", engine),
        line("Temperature", {
            let grade = if health.heat > HOT {
                Grade::Bad
            } else {
                Grade::Fine
            };
            (format!("{:.0} °C", health.heat), grade)
        }),
        line("Radiator", radiator),
        line("Steering", steering),
    ];
    for (k, part) in WHEELS.into_iter().enumerate() {
        let state = if wear.lost[k] {
            ("Came off", Grade::Gone)
        } else if health.flat[k] {
            ("Flat tire", Grade::Bad)
        } else {
            ("Fine", Grade::Fine)
        };
        all.push(line(part, state));
    }
    all
}

/// How each part of the body looks.
pub fn body(shot: &Shot) -> Vec<Line> {
    let (wear, make) = (&shot.wear, shot.moment.make());
    let lattice = lattice(make);
    let bent = |of: &dyn Fn(&Node) -> bool| average(make, wear.bent_bytes(), |node| of(node));
    let own = |owner: Owner| bent(&|node| node.owner == owner && !node.class.glass());
    let mut all = vec![line("Front bumper", word(own(Owner::Front)))];
    for (gate, held) in lattice.gates.iter().zip(&shot.health.gates) {
        let name = match gate.owner {
            Owner::FrontLeft => "Door, front left",
            Owner::FrontRight => "Door, front right",
            Owner::RearLeft if make == Make::Van => "Back door, left",
            Owner::RearRight if make == Make::Van => "Back door, right",
            Owner::RearLeft => "Door, rear left",
            Owner::RearRight => "Door, rear right",
            Owner::Hood => "Hood",
            _ if make == Make::Sedan => "Trunk lid",
            _ => "Hatch",
        };
        let state = match *held {
            Held::Torn => ("Torn off", Grade::Gone),
            Held::Loose(open) if open > 0.12 => ("Hangs open", Grade::Bad),
            Held::Loose(_) => ("Latch broken", Grade::Bad),
            Held::Shut => match word(own(gate.owner)) {
                (_, Grade::Bad | Grade::Gone) if gate.owner.door() => ("Jammed", Grade::Bad),
                state => state,
            },
        };
        all.push(line(name, state));
    }
    all.push(line("Rear bumper", word(own(Owner::Back))));
    all.push(line(
        "Roof",
        word(bent(&|node| {
            node.owner == Owner::Frame && node.like.y > 1.5 && !node.class.glass()
        })),
    ));
    let room = shot.health.room * 100.0;
    let grade = match room {
        room if room > 98.5 => Grade::Fine,
        room if room > 92.0 => Grade::Light,
        room if room > 75.0 => Grade::Bad,
        _ => Grade::Gone,
    };
    all.push(line("Cabin", (format!("{room:.0}% of its room"), grade)));
    let panes = lattice.panes.iter().zip(&wear.gone);
    let gone = panes.clone().filter(|(_, gone)| **gone).count();
    let count = panes.len();
    let cracked = lattice
        .nodes
        .iter()
        .zip(wear.cracked_bytes())
        .any(|(node, &cracked)| node.class == Class::Screen && cracked > 0);
    all.push(line(
        "Windows",
        match (gone, cracked) {
            (0, false) => ("Whole".to_owned(), Grade::Fine),
            (0, true) => ("Windshield cracked".to_owned(), Grade::Light),
            _ => (format!("{gone} of {count} broken"), Grade::Bad),
        },
    ));
    all
}
