//! What the player draws: parts between the points of a grid, and the levels they span.

use bevy::math::Vec2;

/// How far apart the points of the grid are, in meters.
pub const CELL: f32 = 3.0;
/// The highest points, in cells over the road on the left.
pub const TOP: i8 = 4;

/// A point of the grid. The left end of the gap is at 0, 0.
pub type Spot = (i8, i8);

pub fn cells(at: Spot) -> Vec2 {
    Vec2::new(f32::from(at.0), f32::from(at.1))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Road,
    Wood,
    Steel,
    Cable,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Road, Self::Wood, Self::Steel, Self::Cable];

    pub fn name(self) -> &'static str {
        match self {
            Self::Road => "Road",
            Self::Wood => "Wood",
            Self::Steel => "Steel",
            Self::Cable => "Cable",
        }
    }

    /// The longest piece, in cells.
    pub fn reach(self) -> f32 {
        match self {
            Self::Road | Self::Wood => 2.3,
            Self::Steel => 3.2,
            Self::Cable => 7.1,
        }
    }

    /// What a meter costs.
    pub fn price(self) -> f32 {
        match self {
            Self::Road => 50.0,
            Self::Wood => 25.0,
            Self::Steel => 70.0,
            Self::Cable => 30.0,
        }
    }

    /// What a meter weighs, in kilograms. A cable is too light to matter.
    pub fn weight(self) -> f32 {
        match self {
            Self::Road => 75.0,
            Self::Wood => 22.0,
            Self::Steel => 45.0,
            Self::Cable => 0.0,
        }
    }

    /// What it bears at either end, in newtons.
    pub fn strength(self) -> f32 {
        match self {
            Self::Road => 110_000.0,
            Self::Wood => 42_000.0,
            Self::Steel => 126_000.0,
            Self::Cable => 72_000.0,
        }
    }

    pub fn about(self) -> String {
        let (reach, price) = (self.reach().floor() * CELL, self.price());
        let what = match self {
            Self::Road => "what the truck drives on",
            Self::Wood => "cheap",
            Self::Steel => "three times as strong as wood",
            Self::Cable => "only pulls",
        };
        format!("{}: {what}, up to {reach} m, ${price} a meter", self.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub ends: [Spot; 2],
}

impl Part {
    /// Its ends go from left to right.
    pub fn new(kind: Kind, a: Spot, b: Spot) -> Self {
        Self {
            kind,
            ends: if a <= b { [a, b] } else { [b, a] },
        }
    }

    /// In meters.
    pub fn length(&self) -> f32 {
        cells(self.ends[0]).distance(cells(self.ends[1])) * CELL
    }

    pub fn cost(&self) -> f32 {
        self.length() * self.kind.price()
    }

    /// How far a place is from it, all in cells.
    pub fn distance(&self, at: Vec2) -> f32 {
        let [a, b] = self.ends.map(cells);
        let along = b - a;
        let share = (at - a).dot(along) / along.length_squared().max(0.01);
        at.distance(a + along * share.clamp(0.0, 1.0))
    }
}

/// A drawing with a part on each line: its kind and its two ends.
pub fn text(plan: &[Part]) -> String {
    let lines = plan.iter().map(|part| {
        let [a, b] = part.ends;
        format!("{} {} {} {} {}\n", part.kind.name(), a.0, a.1, b.0, b.1)
    });
    lines.collect()
}

/// Leaves out what makes no sense.
pub fn read(text: &str) -> Vec<Part> {
    let part = |line: &str| {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let kind = Kind::ALL.into_iter().find(|kind| kind.name() == name)?;
        let mut next = || words.next()?.parse::<i8>().ok();
        let (a, b) = ((next()?, next()?), (next()?, next()?));
        Some(Part::new(kind, a, b))
    };
    text.lines().filter_map(part).collect()
}

pub fn cost(plan: &[Part]) -> u32 {
    let sum: f32 = plan.iter().map(Part::cost).sum();
    (sum / 10.0).round() as u32 * 10
}

/// What drives across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Pickup,
    Lorry,
}

/// Water that a boat needs, in cells: from, to, and how high it reaches.
pub type Lane = (i8, i8, i8);

pub struct Level {
    pub span: i8,
    /// How much higher the road goes on, on the right.
    pub rise: i8,
    /// What holds, besides the ends of the road and the tops of the piers.
    pub anchors: &'static [Spot],
    /// Each with the height of its top.
    pub piers: &'static [Spot],
    pub lane: Option<Lane>,
    /// How far the river is below the road.
    pub depth: i8,
    pub load: Load,
    pub kinds: &'static [Kind],
    pub budget: u32,
    /// The most that three stars and two stars may cost.
    pub pars: [u32; 2],
    pub tip: &'static str,
}

impl Level {
    pub fn holds(&self, at: Spot) -> bool {
        at == (0, 0)
            || at == (self.span, self.rise)
            || self.anchors.contains(&at)
            || self.piers.contains(&at)
    }

    /// Whether a joint may be here: over the water, out of the rock and clear of the boat.
    pub fn open(&self, at: Spot) -> bool {
        let (x, y) = at;
        if self.holds(at) {
            return true;
        }
        let rock = x == 0 && y < 0
            || x == self.span && y < self.rise
            || self.piers.iter().any(|&(pier, top)| x == pier && y < top);
        let sails = self
            .lane
            .is_some_and(|(from, to, high)| from < x && x < to && y < high);
        (0..=self.span).contains(&x) && y > -self.depth && y <= TOP && !rock && !sails
    }

    pub fn spots(&self) -> impl Iterator<Item = Spot> {
        (0..=self.span)
            .flat_map(|x| (-self.depth..=TOP).map(move |y| (x, y)))
            .filter(|at| self.open(*at))
    }

    /// Whether a part can be built.
    pub fn fits(&self, part: Part) -> bool {
        let [a, b] = part.ends;
        let (from, to) = (cells(a), cells(b));
        let (wide, high) = (b.0 - a.0, (b.1 - a.1).abs());
        if a == b
            || from.distance(to) > part.kind.reach()
            || !self.kinds.contains(&part.kind)
            || self.holds(a) && self.holds(b) && part.kind != Kind::Road
            // A truck climbs one cell in two, and a longer piece of road would bend.
            || part.kind == Kind::Road && !matches!((wide, high), (1, 0) | (2, 1))
        {
            return false;
        }
        let height = |x: f32| from.y + (to.y - from.y) * (x - from.x) / (to.x - from.x).max(0.01);
        let struck = self
            .piers
            .iter()
            .any(|&(x, top)| a.0 < x && x < b.0 && height(f32::from(x)) < f32::from(top) - 0.01);
        let sails = self.lane.is_some_and(|(left, right, top)| {
            let (left, right) = (f32::from(left), f32::from(right));
            let (enters, leaves) = (from.x.max(left), to.x.min(right));
            let low = if wide == 0 {
                from.y.min(to.y)
            } else {
                height(enters).min(height(leaves))
            };
            let within = if wide == 0 {
                left < from.x && from.x < right
            } else {
                enters < leaves
            };
            within && low < f32::from(top) - 0.01
        });
        !struck && !sails
    }
}

const NO_CABLE: &[Kind] = &[Kind::Road, Kind::Wood, Kind::Steel];
const ALL: &[Kind] = &Kind::ALL;

pub const NAMES: [&str; 9] = [
    "First crossing",
    "Wider water",
    "From above",
    "The old pier",
    "Boats below",
    "Uphill",
    "Two pylons",
    "The lorry",
    "Grand span",
];

/// The parts of the first level, in the order it teaches them.
pub const LESSON: [Part; 9] = [
    Part {
        kind: Kind::Road,
        ends: [(0, 0), (1, 0)],
    },
    Part {
        kind: Kind::Road,
        ends: [(1, 0), (2, 0)],
    },
    Part {
        kind: Kind::Road,
        ends: [(2, 0), (3, 0)],
    },
    Part {
        kind: Kind::Road,
        ends: [(3, 0), (4, 0)],
    },
    Part {
        kind: Kind::Road,
        ends: [(4, 0), (5, 0)],
    },
    Part {
        kind: Kind::Wood,
        ends: [(0, -1), (1, 0)],
    },
    Part {
        kind: Kind::Wood,
        ends: [(0, -1), (2, 0)],
    },
    Part {
        kind: Kind::Wood,
        ends: [(4, 0), (5, -1)],
    },
    Part {
        kind: Kind::Wood,
        ends: [(3, 0), (5, -1)],
    },
];

/// In the order of `NAMES`.
pub const LEVELS: [Level; 9] = [
    Level {
        span: 5,
        rise: 0,
        anchors: &[(0, -1), (5, -1)],
        piers: &[],
        lane: None,
        depth: 3,
        load: Load::Pickup,
        kinds: &[Kind::Road, Kind::Wood],
        budget: 2200,
        pars: [1350, 1700],
        tip: "",
    },
    Level {
        span: 7,
        rise: 0,
        anchors: &[(0, -1), (7, -1), (0, -2), (7, -2)],
        piers: &[],
        lane: None,
        depth: 4,
        load: Load::Pickup,
        kinds: &[Kind::Road, Kind::Wood],
        budget: 4200,
        pars: [2700, 3300],
        tip: "Hold every joint of the road with triangles. They keep their shape.",
    },
    Level {
        span: 7,
        rise: 0,
        anchors: &[],
        piers: &[],
        lane: None,
        depth: 1,
        load: Load::Pickup,
        kinds: NO_CABLE,
        budget: 5600,
        pars: [3600, 4400],
        tip: "The water is too high to build below. Hang the road from triangles above it.",
    },
    Level {
        span: 10,
        rise: 0,
        anchors: &[(0, -1), (10, -1)],
        piers: &[(5, -1)],
        lane: None,
        depth: 4,
        load: Load::Pickup,
        kinds: NO_CABLE,
        budget: 4300,
        pars: [2700, 3300],
        tip: "The pier holds whatever you join to its top.",
    },
    Level {
        span: 9,
        rise: 0,
        anchors: &[(0, -1), (9, -1), (0, -2), (9, -2)],
        piers: &[],
        lane: Some((3, 6, 0)),
        depth: 4,
        load: Load::Pickup,
        kinds: NO_CABLE,
        budget: 5900,
        pars: [3800, 4600],
        tip: "The boat needs the water inside the red frame.",
    },
    Level {
        span: 10,
        rise: 1,
        anchors: &[(0, -1), (10, 0), (10, -1)],
        piers: &[(5, -2)],
        lane: None,
        depth: 4,
        load: Load::Pickup,
        kinds: NO_CABLE,
        budget: 7400,
        pars: [5400, 6200],
        tip: "The road may climb one step over two cells.",
    },
    Level {
        span: 10,
        rise: 0,
        anchors: &[(0, 3), (10, 3)],
        piers: &[],
        lane: None,
        depth: 2,
        load: Load::Pickup,
        kinds: ALL,
        budget: 8200,
        pars: [5500, 6600],
        tip: "Cables from the pylons can hold the road. They pull, but never push.",
    },
    Level {
        span: 7,
        rise: 0,
        anchors: &[(0, -1), (7, -1), (0, -2), (7, -2)],
        piers: &[],
        lane: None,
        depth: 4,
        load: Load::Lorry,
        kinds: ALL,
        budget: 6800,
        pars: [4500, 5400],
        tip: "A loaded lorry weighs three times as much as the pickup.",
    },
    Level {
        span: 12,
        rise: 0,
        anchors: &[(0, 3), (12, 3), (0, -1), (12, -1)],
        piers: &[],
        lane: Some((4, 8, 0)),
        depth: 4,
        load: Load::Lorry,
        kinds: ALL,
        budget: 10500,
        pars: [7000, 8500],
        tip: "All of it at once: the lorry, a boat, and 36 meters of water.",
    },
];
