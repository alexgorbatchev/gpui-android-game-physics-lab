//! What there is to run into, level by level. The road goes along z, and the car begins at its
//! start, facing the far end.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::{
    bomb::{self, Bomb, ROUND},
    road,
    side::{
        Alpine, Belt, Catapult, Chute, Jaw, Lever, Paddle, Pendulum, Plank, Ram, Shredder, Span,
        Stomp, Trap, Viaduct,
    },
    toys::{
        Arm, BALL_SIZE, Cannon, Crane, Drop, GLOVE, HANGS, HEAD, Launch, Press, Rush, Stack, Tool,
        Toy, WEIGHT, Winch,
    },
};
use crate::{
    crumple::make::Make,
    scene::{Body, Layer, Recipe, Scene, Shape, UNSEEN, Weld},
};

/// What there is to do in one level of one of the scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Punch,
    Swing,
    Hammer,
    Cannon,
    Drop(Under),
    Press,
    Winch,
    Stack,
    Pileup,
    Grenade,
    Cliff(CliffKind),
    Shredder(ShredderKind),
    Alpine(AlpineKind),
    Viaduct(ViaductKind),
    Catapult(CatapultKind),
    Lever(LeverKind),
    Chute(ChuteKind),
    Ram(RamKind),
    Street,
    Wall,
    Pole,
    Head,
    Side,
    Jump,
    Deck,
    Yard,
}

/// What the car is dropped on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Ground,
    Car,
    Posts,
}

/// Which realistic side-view cliff course is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliffKind {
    Terraces,
    Chute,
    Ramp,
}

/// Which realistic side-view shredder factory layout is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShredderKind {
    StompLine,
    PendulumGauntlet,
    TwoTier,
}

/// Which realistic side-view alpine jump valley is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlpineKind {
    JunkerValley,
    ContainerLeap,
    MegaJump,
}

/// Which realistic side-view collapsing viaduct layout is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViaductKind {
    CanyonViaduct,
    TwinDeck,
    WideGorge,
}

/// Which realistic side-view car catapult tower layout is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatapultKind {
    ContainerStack,
    TwinTowers,
    ScrapFortress,
}

/// Which realistic side-view seesaw chain-reaction layout is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeverKind {
    DoubleCatapult,
    DominoRelay,
    CanyonSeesaw,
}

/// Which realistic side-view vertical drop shaft layout is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChuteKind {
    PlinkoChute,
    PaddleShaft,
    JawsPit,
}

/// Which realistic side-view downhill scrapyard plow course is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RamKind {
    JunkyardRun,
    ShackAlley,
    MegaGauntlet,
}

/// Framing bounds for a 2.5D side-view Crash scene.
#[derive(Clone, Copy, Debug)]
pub struct SideCam {
    pub start_focus: Vec2,
    pub start_dist: f32,
    pub z_bounds: (f32, f32),
    pub y_bounds: (f32, f32),
    pub follow_dist: (f32, f32),
}

impl Stand {
    pub fn of(scene: Scene, level: usize) -> Self {
        let pick = |all: &[Self]| all[level % all.len()];
        match scene {
            Scene::Punch => Self::Punch,
            Scene::Swing => Self::Swing,
            Scene::Hammer => Self::Hammer,
            Scene::Cannon => Self::Cannon,
            Scene::Drop => pick(&[
                Self::Drop(Under::Ground),
                Self::Drop(Under::Car),
                Self::Drop(Under::Posts),
            ]),
            Scene::Crusher => Self::Press,
            Scene::Winch => Self::Winch,
            Scene::Stack => Self::Stack,
            Scene::Pileup => Self::Pileup,
            Scene::Grenade => Self::Grenade,
            Scene::Cliff => pick(&[
                Self::Cliff(CliffKind::Terraces),
                Self::Cliff(CliffKind::Chute),
                Self::Cliff(CliffKind::Ramp),
            ]),
            Scene::Shredder => pick(&[
                Self::Shredder(ShredderKind::StompLine),
                Self::Shredder(ShredderKind::PendulumGauntlet),
                Self::Shredder(ShredderKind::TwoTier),
            ]),
            Scene::Alpine => pick(&[
                Self::Alpine(AlpineKind::JunkerValley),
                Self::Alpine(AlpineKind::ContainerLeap),
                Self::Alpine(AlpineKind::MegaJump),
            ]),
            Scene::Viaduct => pick(&[
                Self::Viaduct(ViaductKind::CanyonViaduct),
                Self::Viaduct(ViaductKind::TwinDeck),
                Self::Viaduct(ViaductKind::WideGorge),
            ]),
            Scene::Catapult => pick(&[
                Self::Catapult(CatapultKind::ContainerStack),
                Self::Catapult(CatapultKind::TwinTowers),
                Self::Catapult(CatapultKind::ScrapFortress),
            ]),
            Scene::Lever => pick(&[
                Self::Lever(LeverKind::DoubleCatapult),
                Self::Lever(LeverKind::DominoRelay),
                Self::Lever(LeverKind::CanyonSeesaw),
            ]),
            Scene::Chute => pick(&[
                Self::Chute(ChuteKind::PlinkoChute),
                Self::Chute(ChuteKind::PaddleShaft),
                Self::Chute(ChuteKind::JawsPit),
            ]),
            Scene::Ram => pick(&[
                Self::Ram(RamKind::JunkyardRun),
                Self::Ram(RamKind::ShackAlley),
                Self::Ram(RamKind::MegaGauntlet),
            ]),
            Scene::Street => Self::Street,
            Scene::Stunts => pick(&[Self::Jump, Self::Deck, Self::Yard]),
            _ => pick(&[Self::Wall, Self::Pole, Self::Head, Self::Side]),
        }
    }

    /// Whether the player drives, rather than sets something on the car.
    pub fn drives(self) -> bool {
        matches!(
            self,
            Self::Street
                | Self::Wall
                | Self::Pole
                | Self::Head
                | Self::Side
                | Self::Jump
                | Self::Deck
                | Self::Yard
        )
    }

    /// Whether there are so many cars that they can only be light ones.
    pub fn crowded(self) -> bool {
        matches!(self, Self::Stack | Self::Pileup)
    }

    /// Whether the cars must come apart, which light ones do not.
    pub fn tears(self) -> bool {
        matches!(
            self,
            Self::Winch
                | Self::Grenade
                | Self::Cliff(_)
                | Self::Shredder(_)
                | Self::Alpine(_)
                | Self::Viaduct(_)
                | Self::Catapult(_)
                | Self::Lever(_)
                | Self::Chute(_)
                | Self::Ram(_)
        )
    }

    /// Whether the scene runs as a 2.5D side-scroller camera along the z-y plane.
    pub fn side_view(self) -> bool {
        matches!(
            self,
            Self::Cliff(_)
                | Self::Shredder(_)
                | Self::Alpine(_)
                | Self::Viaduct(_)
                | Self::Catapult(_)
                | Self::Lever(_)
                | Self::Chute(_)
                | Self::Ram(_)
        )
    }

    /// Camera framing and tracking bounds for side-view scenes.
    pub fn side_cam(self, start: Vec3) -> SideCam {
        match self {
            Self::Shredder(_) => SideCam {
                start_focus: Vec2::new(start.z + 3.4, start.y + 2.4),
                start_dist: 44.0,
                z_bounds: (-4.0, 76.0),
                y_bounds: (2.2, 14.5),
                follow_dist: (30.0, 39.0),
            },
            Self::Alpine(_) => SideCam {
                start_focus: Vec2::new(start.z + 4.5, start.y - 3.5),
                start_dist: 52.0,
                z_bounds: (-12.0, 128.0),
                y_bounds: (2.0, 34.0),
                follow_dist: (34.0, 50.0),
            },
            Self::Viaduct(_) => SideCam {
                start_focus: Vec2::new(start.z + 3.5, start.y - 3.0),
                start_dist: 46.0,
                z_bounds: (-8.0, 88.0),
                y_bounds: (2.0, 20.0),
                follow_dist: (34.0, 46.0),
            },
            Self::Catapult(_) => SideCam {
                start_focus: Vec2::new(start.z + 2.8, start.y + 1.4),
                start_dist: 46.0,
                z_bounds: (-4.0, 62.0),
                y_bounds: (2.0, 22.0),
                follow_dist: (32.0, 44.0),
            },
            Self::Lever(_) => SideCam {
                start_focus: Vec2::new(start.z - 4.2, start.y + 3.8),
                start_dist: 54.0,
                z_bounds: (-8.0, 70.0),
                y_bounds: (2.0, 24.0),
                follow_dist: (32.0, 44.0),
            },
            Self::Chute(_) => SideCam {
                start_focus: Vec2::new(0.0, 11.2),
                start_dist: 60.0,
                z_bounds: (0.0, 0.0),
                y_bounds: (8.5, 13.5),
                follow_dist: (56.0, 60.0),
            },
            Self::Ram(_) => SideCam {
                start_focus: Vec2::new(start.z + 2.6, start.y + 0.4),
                start_dist: 48.0,
                z_bounds: (-4.0, 86.0),
                y_bounds: (2.0, 16.0),
                follow_dist: (32.0, 44.0),
            },
            _ => SideCam {
                start_focus: Vec2::new(start.z + 2.6, start.y - 3.0),
                start_dist: 37.5,
                z_bounds: (-6.0, 74.0),
                y_bounds: (1.2, 18.0),
                follow_dist: (28.0, 38.0),
            },
        }
    }
}

/// The names of a scene's levels, if it has several.
pub fn names(scene: Scene) -> &'static [&'static str] {
    match scene {
        Scene::Drop => &["On the ground", "On another car", "On bollards"],
        Scene::Cliff => &["Stepped cliff", "Container chute", "Sky ramp"],
        Scene::Shredder => &["Stomp line", "Pendulum gauntlet", "Two-tier shredder"],
        Scene::Alpine => &["Junker valley", "Container leap", "Mega jump"],
        Scene::Viaduct => &["Canyon viaduct", "Twin trestle", "Wide gorge"],
        Scene::Catapult => &["Container stack", "Twin towers", "Scrap fortress"],
        Scene::Lever => &["Double catapult", "Domino relay", "Canyon seesaw"],
        Scene::Chute => &["Plinko chute", "Paddle shaft", "Crusher jaws"],
        Scene::Ram => &["Junkyard run", "Shack alley", "Mega gauntlet"],
        Scene::Crash => &["Wall", "Pole", "Head-on", "Broadside"],
        Scene::Stunts => &["Big jump", "Off the deck", "Junkyard"],
        _ => &[],
    }
}

/// How far the ground reaches from the middle of the road, and along it.
pub const SIDE: f32 = 34.0;
pub const BACK: f32 = -26.0;
pub const FAR: f32 = 150.0;
/// The deck that one drives off: how high it is and where it ends.
const DECK: (f32, f32) = (8.0, 42.0);
/// How low the plate of the press goes.
pub const LOW: f32 = 0.4;

/// What a body looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Ground,
    Concrete,
    /// A crash wall, with a target on the side that faces the start.
    Target,
    Pole,
    Ramp,
    Deck,
    Cliff,
    Container,
    Barrel,
    Tire,
    Crate,
    /// The part of the press that moves, its bed, and what guides it.
    Plate,
    Post,
    Crown,
    /// A wheel that came off a car.
    Wheel,
    /// The cart of a fist or a mallet, the housing of its arm, and what it hits with.
    Stand,
    Housing,
    Glove,
    Mallet,
    /// A wrecking ball and the block that its rope runs over.
    Ball,
    Hook,
    Cannon,
    Shot,
    Magnet,
    /// A winch on wheels, what clamps the car to the ground for it, and what weighs on a stack.
    Winch,
    Clamp,
    Weight,
    Bollard,
    Grenade,
    /// What stands along a street.
    Street(Thing),
}

/// What stands along a street, and most of what a car can knock over there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Post,
    Stop,
    Limit,
    Plate,
    MailPost,
    Mailbox,
    Bin,
    Drum,
    Cone,
    Barricade,
    Hydrant,
    LampPost,
    Lamp,
    Fence,
    Cart,
    Bagel,
    News,
    Bench,
    Sapling,
    Gnome,
    Pumpkin,
    House,
}

/// Something that stands fast until it is pushed harder than `bears`, in newtons.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub body: usize,
    pub at: Vec3,
    pub turn: Quat,
    pub bears: f32,
    /// What gives way together.
    pub group: usize,
    pub loose: bool,
}

pub struct Plan {
    pub recipe: Recipe,
    pub props: Vec<Prop>,
    /// What cars there are, where they stand, and how they are turned. The first is the player's.
    pub cars: Vec<(Make, Vec3, Quat)>,
    pub toy: Toy,
    pub plants: Vec<Plant>,
}

impl Plan {
    pub fn add(&mut self, prop: Prop, shape: Shape, at: Vec3, turn: Quat) -> usize {
        let density = match prop {
            Prop::Barrel => 90.0,
            Prop::Tire => 110.0,
            Prop::Crate => 120.0,
            Prop::Street(thing) => thing.density(),
            _ => 1000.0,
        };
        let loose = match prop {
            Prop::Barrel | Prop::Tire | Prop::Crate => true,
            Prop::Street(thing) => thing != Thing::House,
            _ => false,
        };
        let moved = matches!(
            prop,
            Prop::Plate
                | Prop::Stand
                | Prop::Housing
                | Prop::Glove
                | Prop::Mallet
                | Prop::Ball
                | Prop::Hook
                | Prop::Cannon
                | Prop::Magnet
                | Prop::Winch
                | Prop::Clamp
                | Prop::Weight
                | Prop::Grenade
        );
        let mut body = Body::new(shape, at);
        body.turn = turn;
        body.density = density;
        body.fixed = !loose && !moved;
        body.guided = moved;
        if matches!(
            prop,
            Prop::Stand
                | Prop::Housing
                | Prop::Hook
                | Prop::Cannon
                | Prop::Magnet
                | Prop::Winch
                | Prop::Clamp
                | Prop::Grenade
        ) {
            // Nothing runs into these.
            body.layer = Layer::Ghost;
        }
        body.bounce = Some(0.05);
        body.drag = if matches!(prop, Prop::Barrel | Prop::Tire | Prop::Crate) {
            0.65
        } else {
            0.1
        };
        if prop == Prop::Ground {
            body.color = UNSEEN;
        }
        self.recipe.bodies.push(body);
        self.props.push(prop);
        self.recipe.bodies.len() - 1
    }

    /// Stands on the ground.
    pub fn block(&mut self, prop: Prop, x: f32, z: f32, half: Vec3, yaw: f32) -> usize {
        self.add(
            prop,
            Shape::Cuboid(half),
            vec3(x, half.y, z),
            Quat::from_rotation_y(yaw),
        )
    }

    fn pole(&mut self, x: f32, z: f32) {
        let upright = Quat::from_rotation_z(FRAC_PI_2);
        let shape = Shape::Wheel(2.6, 0.16);
        self.add(Prop::Pole, shape, vec3(x, 2.6, z), upright);
    }

    /// A ramp that curves up, for a car would knock its nose on a straight one.
    fn rise(&mut self, x: f32, z: f32, wide: f32) {
        const LONG: f32 = 2.6;
        let mut low = 0.0;
        for k in 0..13 {
            let high = LONG * ((k as f32 + 0.7) * 0.016).tan();
            self.ramp(x, z + k as f32 * LONG, (LONG, low, high), wide);
            low += high;
        }
    }

    /// Goes up by `high` over `long` meters, beginning at `z` and `low` above the ground.
    fn ramp(&mut self, x: f32, z: f32, (long, low, high): (f32, f32, f32), wide: f32) {
        let slope = (high / long).atan();
        let half = vec3(wide, 0.4, long.hypot(high) / 2.0);
        let turn = Quat::from_rotation_x(-slope);
        let top = vec3(x, low + high / 2.0, z + long / 2.0);
        let at = top - turn * Vec3::Y * half.y;
        self.add(Prop::Ramp, Shape::Cuboid(half), at, turn);
    }

    fn barrel(&mut self, x: f32, y: f32, z: f32) {
        let upright = Quat::from_rotation_z(FRAC_PI_2);
        let shape = Shape::Wheel(0.44, 0.29);
        self.add(Prop::Barrel, shape, vec3(x, y + 0.44, z), upright);
    }

    fn tires(&mut self, x: f32, z: f32, count: usize) {
        self.tires_at(x, 0.0, z, count);
    }

    fn tires_at(&mut self, x: f32, y: f32, z: f32, count: usize) {
        for k in 0..count {
            let flat = Quat::from_rotation_z(FRAC_PI_2);
            let at = vec3(x, y + 0.11 + k as f32 * 0.221, z);
            self.add(Prop::Tire, Shape::Wheel(0.11, 0.33), at, flat);
        }
    }

    /// Solid concrete quarry terrace extending from the ground (`y = 0`) up to `top_y`.
    fn cliff(&mut self, z_from: f32, z_to: f32, top_y: f32, wide: f32) -> usize {
        let half_y = top_y * 0.5;
        let half_z = (z_to - z_from) * 0.5;
        let z = (z_from + z_to) * 0.5;
        self.add(
            Prop::Cliff,
            Shape::Cuboid(vec3(wide, half_y, half_z)),
            vec3(0.0, half_y, z),
            Quat::IDENTITY,
        )
    }

    /// Wooden shipping crate resting on height `y`.
    fn crate_at(&mut self, x: f32, y: f32, z: f32, half: f32, yaw: f32) {
        self.add(
            Prop::Crate,
            Shape::Cuboid(Vec3::splat(half)),
            vec3(x, y + half, z),
            Quat::from_rotation_y(yaw),
        );
    }

    /// A wall of barrels, six at the bottom.
    fn stack(&mut self, x: f32, z: f32) {
        for row in 0..3 {
            for k in 0..6 - row {
                let off = k as f32 - (5 - row) as f32 / 2.0;
                self.barrel(x + off * 0.62, row as f32 * 0.885, z);
            }
        }
    }

    /// Something that breaks off where it stands once it is pushed harder than `bears`.
    pub fn plant(&mut self, thing: Thing, shape: Shape, at: Vec3, turn: Quat, bears: f32) -> usize {
        let body = self.add(Prop::Street(thing), shape, at, turn);
        self.plants.push(Plant {
            body,
            at,
            turn,
            bears,
            group: body,
            loose: false,
        });
        body
    }

    /// Fastens a planted thing to another one, with which it breaks off.
    pub fn mount(&mut self, thing: Thing, shape: Shape, at: Vec3, turn: Quat, on: usize) {
        let post = self.plants.iter().find(|plant| plant.body == on);
        let bears = post.map_or(0.0, |post| post.bears);
        let body = self.plant(thing, shape, at, turn, bears);
        let own = self.plants.last_mut().expect("it was just planted");
        own.group = on;
        self.recipe.welds.push(Weld { a: on, b: body, at });
    }

    pub fn car(&mut self, x: f32, y: f32, z: f32, yaw: f32) {
        let place = (vec3(x, y, z), Quat::from_rotation_y(yaw));
        self.cars.push((Make::Suv, place.0, place.1));
    }
}

impl Stand {
    /// What stands or drives there beside the player's car.
    fn others(self) -> &'static [Make] {
        use Make::{Sedan, Suv, Van};
        match self {
            Self::Pileup => &[Van, Suv, Sedan, Sedan, Suv, Van, Sedan, Suv, Sedan],
            Self::Cliff(_)
            | Self::Shredder(_)
            | Self::Alpine(_)
            | Self::Viaduct(_)
            | Self::Catapult(_)
            | Self::Lever(_)
            | Self::Chute(_)
            | Self::Ram(_) => &[Sedan, Van, Suv],
            Self::Yard | Self::Street => &[Van, Sedan],
            Self::Deck => &[Sedan, Van],
            _ => &[Sedan, Suv],
        }
    }
}

/// `make` is what the player has.
pub fn plan(stand: Stand, make: Make) -> Plan {
    let mut plan = lay(stand, make);
    plan.cars[0].0 = make;
    let others = stand.others().iter().cycle();
    for (car, other) in plan.cars.iter_mut().skip(1).zip(others) {
        car.0 = *other;
    }
    plan
}

fn lay(stand: Stand, make: Make) -> Plan {
    let size = make.figures().size;
    let mut plan = Plan {
        recipe: Recipe::default(),
        props: Vec::new(),
        cars: Vec::new(),
        toy: Toy::None,
        plants: Vec::new(),
    };
    let middle = (BACK + FAR) / 2.0;
    let ground = Shape::Cuboid(vec3(120.0, 1.0, 200.0));
    plan.add(
        Prop::Ground,
        ground,
        vec3(0.0, -1.0, middle),
        Quat::IDENTITY,
    );
    // Barriers all around, for cars that nothing stopped.
    let (wide, long) = (SIDE - 3.0, (FAR - BACK) / 2.0 - 3.0);
    for side in [-1.0, 1.0] {
        let along = vec3(0.32, 0.5, long);
        plan.block(Prop::Concrete, side * wide, middle, along, 0.0);
        let across = vec3(0.32, 0.5, wide);
        plan.block(Prop::Concrete, 0.0, middle + side * long, across, FRAC_PI_2);
    }
    let deck = stand == Stand::Deck;
    plan.car(0.0, if deck { DECK.0 } else { 0.0 }, 0.0, 0.0);
    match stand {
        Stand::Wall => {
            plan.block(Prop::Target, 0.0, 62.0, vec3(2.6, 1.1, 0.9), 0.0);
        }
        Stand::Pole => {
            plan.pole(0.0, 60.0);
            plan.pole(-5.0, 78.0);
            plan.pole(5.0, 78.0);
        }
        Stand::Head => {
            plan.car(0.0, 0.0, 118.0, PI);
            for side in [-1.0, 1.0] {
                for k in 0..7 {
                    let z = 25.0 + k as f32 * 11.0;
                    plan.block(Prop::Concrete, side * 6.0, z, vec3(0.3, 0.42, 2.0), 0.0);
                }
            }
        }
        Stand::Side => {
            plan.car(0.0, 0.0, 60.0, -FRAC_PI_2);
            plan.tires(-6.0, 80.0, 4);
            plan.tires(6.0, 80.0, 4);
        }
        Stand::Jump => {
            plan.rise(0.0, 28.0, 2.4);
            plan.car(0.0, 0.0, 111.0, FRAC_PI_2);
            plan.car(0.3, 0.0, 114.6, -FRAC_PI_2);
            plan.stack(0.0, 124.0);
        }
        Stand::Deck => {
            let (high, end) = DECK;
            let half = vec3(5.0, high / 2.0, (end + 14.0) / 2.0);
            plan.block(Prop::Deck, 0.0, end - half.z, half, 0.0);
            plan.car(0.4, 0.0, end + 17.0, 0.35);
            plan.car(-0.5, 0.0, end + 33.0, FRAC_PI_2);
            plan.stack(0.0, end + 42.0);
        }
        Stand::Press => {
            // It hangs over the car from the start.
            let half = vec3(1.75, 0.35, size.z + 0.7);
            let at = vec3(0.0, size.y + 0.9 + half.y, 0.25);
            let plate = plan.add(Prop::Plate, Shape::Cuboid(half), at, Quat::IDENTITY);
            plan.toy = Toy::Press(Press::new(plate, at));
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let at = vec3(x * 2.0, 2.5, 0.25 + z * 2.4);
                let half = vec3(0.16, 2.5, 0.16);
                plan.add(Prop::Post, Shape::Cuboid(half), at, Quat::IDENTITY);
            }
            // The plate's rods go up through a beam on top of the posts.
            let half = vec3(2.16, 0.24, 2.56);
            let at = vec3(0.0, 5.0 + half.y, 0.25);
            plan.add(Prop::Crown, Shape::Cuboid(half), at, Quat::IDENTITY);
        }
        Stand::Winch => {
            let shape = Shape::Cuboid(vec3(0.45, 0.6, 0.6));
            let stand = plan.add(Prop::Winch, shape, Vec3::Y, Quat::IDENTITY);
            let half = Shape::Cuboid(vec3(0.16, 0.15, 0.2));
            let clamps = [(); 4].map(|()| plan.add(Prop::Clamp, half, Vec3::Y, Quat::IDENTITY));
            plan.toy = Toy::Winch(Winch::new(stand, clamps, make));
        }
        Stand::Stack => {
            for k in 0..4 {
                plan.car(5.4 + k as f32 * 2.5, 0.0, 0.0, 0.0);
            }
            // Rails that keep it from sliding apart.
            const HIGH: f32 = 4.6;
            let end = size.z.max(2.3) + 0.14;
            for (x, z) in [(1.2, 1.5), (1.2, -1.5), (0.7, end), (0.7, -end)] {
                for x in [x, -x] {
                    let half = vec3(0.07, HIGH, 0.07);
                    plan.add(
                        Prop::Post,
                        Shape::Cuboid(half),
                        vec3(x, HIGH, z),
                        Quat::IDENTITY,
                    );
                }
            }
            let up = Vec3::Y * HANGS;
            let magnet = plan.add(Prop::Magnet, Shape::Wheel(0.12, 0.62), up, Quat::IDENTITY);
            let weight = plan.add(Prop::Weight, Shape::Cuboid(WEIGHT), up, Quat::IDENTITY);
            plan.toy = Toy::Stack(Stack::new(magnet, weight));
        }
        Stand::Pileup => {
            // Two that came to a halt, a truck's load all over the road, and those who come.
            plan.cars.clear();
            plan.car(1.5, 0.0, 77.0, 0.9);
            plan.car(-2.5, 0.0, 85.0, -0.25);
            for lane in 0..2 {
                for k in 0..4 {
                    let x = [-1.9, 1.9][lane] + 0.3 * ((k * 7 + lane * 3) as f32).sin();
                    let z = 46.0 - k as f32 * 13.0 - lane as f32 * 5.0;
                    plan.car(x, 0.0, z, 0.0);
                }
            }
            for side in [-1.0, 1.0] {
                for k in 0..30 {
                    let z = -12.0 + k as f32 * 4.05;
                    plan.block(Prop::Concrete, side * 4.7, z, vec3(0.3, 0.42, 2.0), 0.0);
                }
            }
            plan.block(Prop::Container, 1.2, 93.0, vec3(1.22, 1.3, 6.1), 0.55);
            for (x, z) in [
                (-0.6, 74.0),
                (0.4, 81.6),
                (-2.6, 77.5),
                (3.2, 83.0),
                (-3.4, 89.0),
            ] {
                plan.barrel(x, 0.0, z);
            }
            for (x, z) in [(-1.6, 80.0), (2.6, 74.5), (3.4, 80.2), (-3.3, 80.8)] {
                let shape = Shape::Cuboid(Vec3::splat(0.4));
                let turn = Quat::from_rotation_y(x + z);
                plan.add(Prop::Crate, shape, vec3(x, 0.4, z), turn);
            }
            plan.toy = Toy::Rush(Rush::new());
        }
        Stand::Yard => {
            plan.rise(-9.0, 20.0, 2.2);
            plan.car(-9.0, 0.0, 70.0, 1.2);
            plan.block(Prop::Target, 10.0, 48.0, vec3(2.6, 1.1, 0.9), 0.0);
            plan.block(Prop::Container, 16.0, 26.0, vec3(1.22, 1.3, 6.1), 0.12);
            plan.block(
                Prop::Container,
                -19.0,
                66.0,
                vec3(1.22, 1.3, 6.1),
                FRAC_PI_2,
            );
            plan.car(1.0, 0.0, 74.0, 2.3);
            plan.pole(3.5, 36.0);
            plan.pole(-3.0, 92.0);
            plan.stack(4.0, 60.0);
            for (x, z) in [(-4.0, 24.0), (-3.2, 24.4), (7.0, 70.0), (-14.0, 80.0)] {
                plan.tires(x, z, 5);
            }
            for k in 0..9 {
                let at = vec3(
                    12.0 + (k % 3) as f32 * 1.05,
                    0.5,
                    78.0 + (k / 3) as f32 * 1.05,
                );
                let shape = Shape::Cuboid(Vec3::splat(0.5));
                plan.add(Prop::Crate, shape, at, Quat::IDENTITY);
            }
        }
        Stand::Punch | Stand::Hammer => {
            let ground = Vec3::Y;
            let still = Quat::IDENTITY;
            let post = Shape::Cuboid(vec3(0.3, 0.6, 0.3));
            let cart = plan.add(Prop::Stand, post, ground, still);
            let housing = plan.add(Prop::Housing, post, ground, still);
            let (tool, prop, shape) = if stand == Stand::Punch {
                (Tool::Fist, Prop::Glove, Shape::Ball(GLOVE))
            } else {
                (Tool::Mallet, Prop::Mallet, Shape::Cuboid(HEAD))
            };
            let head = plan.add(prop, shape, ground, still);
            plan.toy = Toy::Arm(Arm::new(tool, head, cart, housing));
        }
        Stand::Swing => {
            let up = Vec3::Y * 8.0;
            let ball = plan.add(Prop::Ball, Shape::Ball(BALL_SIZE), up, Quat::IDENTITY);
            let shape = Shape::Cuboid(vec3(0.2, 0.3, 0.2));
            let hook = plan.add(Prop::Hook, shape, up, Quat::IDENTITY);
            plan.toy = Toy::Crane(Crane::new(ball, hook));
        }
        Stand::Cannon => {
            let shape = Shape::Cuboid(vec3(0.4, 0.4, 1.0));
            let cannon = plan.add(Prop::Cannon, shape, Vec3::Y, Quat::IDENTITY);
            plan.toy = Toy::Cannon(Cannon::new(cannon));
            // What misses should hit something as well.
            plan.stack(0.0, 9.0);
            plan.stack(-9.0, 0.0);
        }
        Stand::Drop(under) => {
            let shape = Shape::Wheel(0.12, 0.62);
            let magnet = plan.add(Prop::Magnet, shape, Vec3::Y * 9.0, Quat::IDENTITY);
            plan.toy = Toy::Drop(Drop::new(magnet));
            match under {
                Under::Ground => {}
                Under::Car => plan.car(0.25, 0.0, 0.3, 0.5),
                Under::Posts => {
                    for (x, z) in [
                        (-0.7, 0.9),
                        (0.45, 1.3),
                        (0.1, -0.2),
                        (-0.4, -1.2),
                        (0.8, -1.0),
                    ] {
                        let upright = Quat::from_rotation_z(FRAC_PI_2);
                        let shape = Shape::Wheel(0.5, 0.13);
                        plan.add(Prop::Bollard, shape, vec3(x, 0.5, z), upright);
                    }
                }
            }
        }
        Stand::Grenade => {
            let shape = Shape::Ball(ROUND);
            let body = plan.add(Prop::Grenade, shape, Vec3::Y, Quat::IDENTITY);
            plan.toy = Toy::Bomb(Bomb::new(body));
            bomb::yard(&mut plan);
        }
        Stand::Cliff(kind) => {
            plan.cars.clear();
            plan.toy = Toy::Launch(Launch::new());
            // Rear concrete safety curb along the far side of the demolition lane (+x).
            for k in 0..22 {
                let z = -10.0 + k as f32 * 4.5;
                plan.block(Prop::Concrete, 4.7, z, vec3(0.32, 0.55, 2.2), 0.0);
            }
            match kind {
                CliffKind::Terraces => {
                    // Towering concrete launch cliff + three stepped quarry terraces.
                    let top = 14.0;
                    plan.cliff(-14.0, 4.0, top, 4.2);
                    plan.car(0.0, top, -0.5, 0.0);

                    // Terrace 1 (y = 10.0) with kicker lip, oil drums & crates.
                    plan.cliff(8.5, 19.0, 10.0, 4.1);
                    plan.ramp(0.0, 15.0, (4.2, 10.0, 1.05), 3.6);
                    for &(x, z) in &[(-0.7, 10.9), (0.0, 11.7), (0.7, 12.5)] {
                        plan.barrel(x, 10.0, z);
                    }
                    plan.crate_at(-0.4, 10.0, 13.2, 0.45, 0.1);
                    plan.crate_at(0.55, 10.0, 13.4, 0.45, -0.15);

                    // Terrace 2 (y = 6.0) with kicker lip, tire stack & barrels.
                    plan.cliff(24.0, 35.0, 6.0, 4.1);
                    plan.ramp(0.0, 31.0, (4.2, 6.0, 1.0), 3.6);
                    plan.tires_at(-0.8, 6.0, 26.8, 4);
                    plan.tires_at(0.8, 6.0, 26.8, 4);
                    for &(x, z) in &[(-0.4, 29.0), (0.4, 29.0)] {
                        plan.barrel(x, 6.0, z);
                    }

                    // Terrace 3 (y = 2.6) with stacked crates & barrels.
                    plan.cliff(40.5, 50.5, 2.6, 4.1);
                    for &(x, z) in &[(-0.6, 42.9), (0.0, 43.7), (0.6, 44.5)] {
                        plan.barrel(x, 2.6, z);
                    }
                    plan.crate_at(0.0, 2.6, 46.5, 0.48, 0.05);
                    plan.crate_at(0.0, 3.56, 46.5, 0.48, -0.1);

                    // Asphalt landing zone: parked Sedan & Van before a corrugated container wall.
                    plan.car(0.0, 0.0, 58.0, FRAC_PI_2);
                    plan.car(0.0, 0.0, 64.5, PI);
                    plan.stack(0.0, 53.5);
                    plan.block(Prop::Container, 0.0, 73.0, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 77.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                CliffKind::Chute => {
                    // Steep industrial demolition chute with angled shipping containers & bollards.
                    let top = 15.5;
                    plan.cliff(-14.0, 4.0, top, 4.2);
                    plan.car(0.0, top, -0.5, 0.0);

                    // Concrete ledges + tilted steel container baffles stepping down.
                    plan.cliff(8.5, 18.0, 11.2, 4.1);
                    plan.add(
                        Prop::Container,
                        Shape::Cuboid(vec3(3.8, 1.15, 2.6)),
                        vec3(0.0, 12.2, 13.5),
                        Quat::from_rotation_x(0.24),
                    );
                    plan.cliff(23.0, 33.0, 7.0, 4.1);
                    plan.add(
                        Prop::Container,
                        Shape::Cuboid(vec3(3.8, 1.15, 2.8)),
                        vec3(0.0, 8.0, 28.0),
                        Quat::from_rotation_x(-0.22),
                    );
                    plan.cliff(38.0, 48.0, 3.2, 4.1);
                    for &(x, z) in &[(-0.7, 41.0), (0.7, 41.0), (0.0, 43.5)] {
                        plan.barrel(x, 3.2, z);
                    }
                    plan.crate_at(-0.5, 3.2, 45.5, 0.48, 0.1);
                    plan.crate_at(0.5, 3.2, 45.5, 0.48, -0.1);
                    plan.pole(0.0, 52.5);
                    plan.car(0.0, 0.0, 59.0, FRAC_PI_2);
                    plan.car(0.0, 0.0, 66.0, PI);
                    plan.block(Prop::Target, 0.0, 75.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                CliffKind::Ramp => {
                    // Elevated concrete cliff feeding onto a steel jump ramp over a quarry drop.
                    let top = 11.5;
                    plan.cliff(-18.0, 4.0, top, 4.2);
                    plan.car(0.0, top, -6.5, 0.0);
                    // Rising steel launch ramp at the end of the overpass.
                    plan.ramp(0.0, 3.8, (5.0, top, 1.1), 3.6);
                    plan.ramp(0.0, 8.6, (5.2, top + 1.05, 1.9), 3.6);

                    // Mid-drop quarry mesa with a parked Sedan, barrels, and crates.
                    plan.cliff(30.0, 43.0, 5.2, 4.2);
                    plan.car(0.0, 5.2, 36.5, FRAC_PI_2);
                    for &(x, z) in &[(-0.6, 32.5), (0.6, 32.5), (0.0, 40.5)] {
                        plan.barrel(x, 5.2, z);
                    }
                    plan.crate_at(-0.5, 5.2, 41.2, 0.45, 0.08);
                    plan.crate_at(0.5, 5.2, 41.2, 0.45, -0.08);

                    // Lower floor crash yard.
                    plan.stack(0.0, 52.0);
                    plan.car(0.0, 0.0, 59.5, PI);
                    plan.block(Prop::Container, 0.0, 68.5, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 73.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
            }
        }
        Stand::Shredder(kind) => {
            plan.cars.clear();
            // Rear concrete curb behind the factory line (+x).
            for k in 0..22 {
                let z = -10.0 + k as f32 * 4.5;
                plan.block(Prop::Concrete, 4.7, z, vec3(0.32, 0.55, 2.2), 0.0);
            }
            let add_stomp = |plan: &mut Plan, z: f32, deck_y: f32, rate: f32, phase: f32| {
                // C-frame guide columns placed on the far side (+x) so the side view stays clear.
                for dz in [-2.35, 2.35] {
                    plan.add(
                        Prop::Post,
                        Shape::Cuboid(vec3(0.28, 4.25, 0.28)),
                        vec3(2.8, deck_y + 4.25, z + dz),
                        Quat::IDENTITY,
                    );
                }
                plan.add(
                    Prop::Crown,
                    Shape::Cuboid(vec3(2.3, 0.45, 2.75)),
                    vec3(0.7, deck_y + 8.45, z),
                    Quat::IDENTITY,
                );
                let plate = plan.add(
                    Prop::Plate,
                    Shape::Cuboid(vec3(2.0, 0.45, 2.05)),
                    vec3(0.0, deck_y + 3.85, z),
                    Quat::IDENTITY,
                );
                Stomp::new(plate, z, deck_y, rate, phase)
            };
            let add_pendulum = |plan: &mut Plan, z: f32, deck_y: f32, rate: f32, phase: f32| {
                let pivot = vec3(0.0, deck_y + 10.2, z);
                let len = 8.4;
                let ball = plan.add(
                    Prop::Ball,
                    Shape::Ball(1.32),
                    pivot - Vec3::Y * len,
                    Quat::IDENTITY,
                );
                Pendulum::new(ball, pivot, len, 0.72, rate, phase)
            };

            let mut belts = Vec::new();
            let mut stomps = Vec::new();
            let mut pendulums = Vec::new();
            match kind {
                ShredderKind::StompLine => {
                    let deck_y = 4.0;
                    plan.cliff(-8.0, 54.0, deck_y, 3.8);
                    plan.car(0.0, deck_y, -1.5, 0.0);
                    belts.push(Belt {
                        z_from: -8.0,
                        z_to: 54.0,
                        top_y: deck_y,
                    });
                    stomps.push(add_stomp(&mut plan, 11.0, deck_y, 0.48, 0.48));
                    stomps.push(add_stomp(&mut plan, 25.0, deck_y, 0.54, 0.14));
                    stomps.push(add_stomp(&mut plan, 39.5, deck_y, 0.58, 0.74));
                    // Scrap pit at the end of the conveyor.
                    for &(x, z) in &[(-0.6, 58.0), (0.0, 58.8), (0.6, 59.6)] {
                        plan.barrel(x, 0.0, z);
                    }
                    plan.crate_at(-0.4, 0.0, 61.5, 0.48, 0.1);
                    plan.crate_at(0.5, 0.0, 61.8, 0.48, -0.15);
                    plan.car(0.0, 0.0, 65.5, FRAC_PI_2);
                    plan.block(Prop::Container, 0.0, 72.0, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 76.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                ShredderKind::PendulumGauntlet => {
                    let deck_y = 4.0;
                    plan.cliff(-8.0, 58.0, deck_y, 3.8);
                    plan.car(0.0, deck_y, -1.5, 0.0);
                    belts.push(Belt {
                        z_from: -8.0,
                        z_to: 58.0,
                        top_y: deck_y,
                    });
                    pendulums.push(add_pendulum(&mut plan, 11.5, deck_y, 0.44, 0.05));
                    pendulums.push(add_pendulum(&mut plan, 24.5, deck_y, 0.48, 0.52));
                    pendulums.push(add_pendulum(&mut plan, 37.5, deck_y, 0.52, 0.25));
                    stomps.push(add_stomp(&mut plan, 50.0, deck_y, 0.56, 0.62));
                    plan.stack(0.0, 63.0);
                    plan.car(0.0, 0.0, 68.5, PI);
                    plan.block(Prop::Container, 0.0, 74.5, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                }
                ShredderKind::TwoTier => {
                    let hi = 9.5;
                    let lo = 4.0;
                    plan.cliff(-8.0, 29.0, hi, 3.8);
                    plan.car(0.0, hi, -1.5, 0.0);
                    belts.push(Belt {
                        z_from: -8.0,
                        z_to: 29.0,
                        top_y: hi,
                    });
                    stomps.push(add_stomp(&mut plan, 10.5, hi, 0.50, 0.46));
                    pendulums.push(add_pendulum(&mut plan, 21.5, hi, 0.48, 0.12));

                    plan.cliff(30.5, 64.0, lo, 3.8);
                    belts.push(Belt {
                        z_from: 30.5,
                        z_to: 64.0,
                        top_y: lo,
                    });
                    stomps.push(add_stomp(&mut plan, 42.5, lo, 0.54, 0.20));
                    stomps.push(add_stomp(&mut plan, 55.5, lo, 0.60, 0.72));
                    for &(x, z) in &[(-0.5, 35.0), (0.5, 35.5)] {
                        plan.barrel(x, lo, z);
                    }
                    plan.stack(0.0, 69.0);
                    plan.car(0.0, 0.0, 74.0, FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 79.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
            }
            plan.toy = Toy::Shredder(Shredder::new(belts, stomps, pendulums));
        }
        Stand::Alpine(kind) => {
            plan.cars.clear();
            // Far-side distance posts every 20 m along the landing valley.
            for k in 0..6 {
                let z = 30.0 + k as f32 * 20.0;
                plan.add(
                    Prop::Post,
                    Shape::Cuboid(vec3(0.24, 1.8, 0.24)),
                    vec3(4.2, 1.8, z),
                    Quat::IDENTITY,
                );
            }
            // High launch tower + smooth curved downhill ski-jump in-run.
            let drop_h = match kind {
                AlpineKind::JunkerValley => 19.0,
                AlpineKind::ContainerLeap => 21.0,
                AlpineKind::MegaJump => 25.0,
            };
            let lip_y = match kind {
                AlpineKind::MegaJump => 9.5,
                _ => 7.0,
            };
            // Top start deck + solid concrete support tower under the ramp.
            plan.cliff(-20.0, -10.0, drop_h, 4.0);
            plan.car(0.0, drop_h, -13.5, 0.0);

            // Smooth 5-segment concave in-run transitioning from top deck down to lip_y at z = 18.
            let segs = 5;
            let z0 = -10.0;
            let z1 = 18.0;
            let span_z = (z1 - z0) / segs as f32;
            let mut prev_y = drop_h;
            for i in 0..segs {
                let t = (i + 1) as f32 / segs as f32;
                // Smooth steep-to-flat curve: (1 - t)^1.85
                let next_y = lip_y + (drop_h - lip_y) * (1.0 - t).powf(1.85);
                let z_start = z0 + i as f32 * span_z;
                plan.ramp(0.0, z_start, (span_z, prev_y, next_y - prev_y), 3.8);
                // Concrete support pillar under the middle of each span.
                if next_y > 1.0 {
                    plan.cliff(z_start + 0.6, z_start + span_z - 0.6, next_y - 0.4, 3.6);
                }
                prev_y = next_y;
            }
            // Guided adjustable kicker lip hinged at (0, lip_y, 18.0).
            let lip_half = vec3(3.8, 0.4, 3.2);
            let lip_hinge = vec3(0.0, lip_y, z1);
            let lip_body = plan.add(
                Prop::Ramp,
                Shape::Cuboid(lip_half),
                lip_hinge + vec3(0.0, -lip_half.y, lip_half.z),
                Quat::IDENTITY,
            );
            plan.recipe.bodies[lip_body].fixed = false;
            plan.recipe.bodies[lip_body].guided = true;

            match kind {
                AlpineKind::JunkerValley => {
                    // Valley of stacked barrels, crates, and parked junker cars.
                    plan.stack(0.0, 44.0);
                    plan.car(0.0, 0.0, 54.0, FRAC_PI_2);
                    plan.crate_at(-0.5, 0.0, 62.0, 0.55, 0.05);
                    plan.crate_at(0.5, 0.0, 62.0, 0.55, -0.08);
                    plan.crate_at(0.0, 1.1, 62.0, 0.55, 0.02);
                    plan.car(0.0, 0.0, 69.0, PI);
                    plan.stack(0.0, 78.0);
                    plan.car(0.0, 0.0, 86.0, FRAC_PI_2);
                    plan.block(Prop::Container, 0.0, 98.0, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 106.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                AlpineKind::ContainerLeap => {
                    // Corrugated container obstacles to clear or smash through, with barrels on top.
                    for &(z, height) in &[(42.0, 1.3), (54.0, 2.6), (66.0, 1.3)] {
                        plan.add(
                            Prop::Container,
                            Shape::Cuboid(vec3(1.22, 1.3, 4.0)),
                            vec3(0.0, 1.3, z),
                            Quat::from_rotation_y(FRAC_PI_2),
                        );
                        if height > 2.0 {
                            plan.add(
                                Prop::Container,
                                Shape::Cuboid(vec3(1.22, 1.3, 4.0)),
                                vec3(0.0, 3.9, z),
                                Quat::from_rotation_y(FRAC_PI_2),
                            );
                            plan.barrel(-0.5, 5.2, z);
                            plan.barrel(0.5, 5.2, z);
                        } else {
                            plan.crate_at(0.0, 2.6, z, 0.5, 0.05);
                        }
                    }
                    plan.car(0.0, 0.0, 78.0, FRAC_PI_2);
                    plan.car(0.0, 0.0, 86.0, PI);
                    plan.block(Prop::Target, 0.0, 98.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                AlpineKind::MegaJump => {
                    // Mid-flight quarry mesa + distant massive junkyard landing.
                    plan.cliff(54.0, 66.0, 6.2, 4.2);
                    plan.car(0.0, 6.2, 60.0, FRAC_PI_2);
                    for &(x, z) in &[(-0.6, 56.5), (0.6, 56.5)] {
                        plan.barrel(x, 6.2, z);
                    }
                    plan.stack(0.0, 82.0);
                    plan.car(0.0, 0.0, 92.0, FRAC_PI_2);
                    plan.car(0.0, 0.0, 102.0, PI);
                    plan.block(Prop::Container, 0.0, 114.0, vec3(1.22, 1.3, 4.2), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 122.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
            }
            plan.toy = Toy::Alpine(Alpine::new(lip_body, lip_hinge, lip_half));
        }
        Stand::Viaduct(kind) => {
            plan.cars.clear();
            let add_span = |plan: &mut Plan,
                            z_from: f32,
                            z_to: f32,
                            top_y: f32,
                            with_pier: bool,
                            delay: f32,
                            tilt_dir: f32| {
                let half_y = 0.55;
                let half_z = (z_to - z_from) * 0.5 - 0.08;
                let z = (z_from + z_to) * 0.5;
                let at = vec3(0.0, top_y - half_y, z);
                let deck = plan.add(
                    Prop::Deck,
                    Shape::Cuboid(vec3(3.8, half_y, half_z)),
                    at,
                    Quat::IDENTITY,
                );
                plan.recipe.bodies[deck].fixed = false;
                plan.recipe.bodies[deck].guided = true;

                let pier_half_y = (top_y - half_y * 2.0) * 0.5;
                let pier_at = vec3(0.0, pier_half_y, z_to - 0.7);
                let pier = if with_pier && pier_half_y > 0.5 {
                    let body = plan.add(
                        Prop::Post,
                        Shape::Cuboid(vec3(0.85, pier_half_y, 0.7)),
                        pier_at,
                        Quat::IDENTITY,
                    );
                    plan.recipe.bodies[body].fixed = false;
                    plan.recipe.bodies[body].guided = true;
                    Some((body, pier_at, pier_half_y))
                } else {
                    None
                };
                Span::new(deck, pier, at, half_y, delay, tilt_dir)
            };

            let mut spans = Vec::new();
            let (deck_y, convoy_speed) = match kind {
                ViaductKind::CanyonViaduct => {
                    let top = 14.0;
                    // Left & right canyon cliff abutments.
                    plan.cliff(-24.0, 6.0, top, 4.0);
                    plan.cliff(62.0, 90.0, top, 4.0);
                    // 3-car realistic convoy on the left approach.
                    plan.car(0.0, top, 2.0, 0.0);
                    plan.car(0.0, top, -5.5, 0.0);
                    plan.car(0.0, top, -13.0, 0.0);
                    // 4 collapsible bridge spans across the 56 m gorge.
                    for i in 0..4 {
                        let z0 = 6.0 + i as f32 * 14.0;
                        let tilt = if i % 2 == 0 { 1.0 } else { -1.0 };
                        spans.push(add_span(
                            &mut plan,
                            z0,
                            z0 + 14.0,
                            top,
                            i < 3,
                            1.15 + i as f32 * 0.42,
                            tilt,
                        ));
                    }
                    // Gorge debris & containers at the bottom.
                    plan.block(Prop::Container, 0.0, 26.0, vec3(1.22, 1.3, 4.0), FRAC_PI_2);
                    plan.stack(0.0, 40.0);
                    plan.block(Prop::Container, 0.0, 50.0, vec3(1.22, 1.3, 4.0), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 84.0, vec3(3.4, 1.6, 0.9), 0.0);
                    (top, 16.5)
                }
                ViaductKind::TwinDeck => {
                    let hi = 17.0;
                    let lo = 10.5;
                    plan.cliff(-24.0, 6.0, hi, 4.0);
                    plan.cliff(62.0, 90.0, hi, 4.0);
                    plan.car(0.0, hi, 2.0, 0.0);
                    plan.car(0.0, hi, -6.0, 0.0);
                    plan.car(0.0, lo, 14.0, 0.0);
                    // Upper & lower collapsible spans.
                    for i in 0..4 {
                        let z0 = 6.0 + i as f32 * 14.0;
                        let tilt = if i % 2 == 0 { 1.0 } else { -1.0 };
                        spans.push(add_span(
                            &mut plan,
                            z0,
                            z0 + 14.0,
                            hi,
                            false,
                            1.05 + i as f32 * 0.36,
                            tilt,
                        ));
                        spans.push(add_span(
                            &mut plan,
                            z0,
                            z0 + 14.0,
                            lo,
                            i < 3,
                            1.45 + i as f32 * 0.40,
                            -tilt,
                        ));
                    }
                    for &(x, z) in &[(-0.5, 24.0), (0.5, 24.5), (0.0, 38.0)] {
                        plan.barrel(x, lo, z);
                    }
                    plan.stack(0.0, 34.0);
                    plan.block(Prop::Container, 0.0, 48.0, vec3(1.22, 1.3, 4.0), FRAC_PI_2);
                    (hi, 15.5)
                }
                ViaductKind::WideGorge => {
                    let top = 16.0;
                    plan.cliff(-24.0, 6.0, top, 4.0);
                    plan.cliff(76.0, 102.0, top, 4.0);
                    plan.car(0.0, top, 2.0, 0.0);
                    plan.car(0.0, top, -5.5, 0.0);
                    plan.car(0.0, top, -13.0, 0.0);
                    for i in 0..5 {
                        let z0 = 6.0 + i as f32 * 14.0;
                        let tilt = if i % 2 == 0 { 1.0 } else { -1.0 };
                        spans.push(add_span(
                            &mut plan,
                            z0,
                            z0 + 14.0,
                            top,
                            i < 4,
                            0.95 + i as f32 * 0.38,
                            tilt,
                        ));
                    }
                    plan.stack(0.0, 24.0);
                    plan.block(Prop::Container, 0.0, 40.0, vec3(1.22, 1.3, 4.0), FRAC_PI_2);
                    plan.stack(0.0, 56.0);
                    plan.block(Prop::Target, 0.0, 94.0, vec3(3.4, 1.6, 0.9), 0.0);
                    (top, 19.0)
                }
            };
            plan.toy = Toy::Viaduct(Viaduct::new(deck_y, convoy_speed, spans));
        }
        Stand::Catapult(kind) => {
            plan.cars.clear();
            let pad_y = 3.0;
            // Concrete launch pedestal at z = -8..4, with car poised at z = -1.5.
            plan.cliff(-8.0, 3.0, pad_y, 3.8);
            plan.car(0.0, pad_y, -1.5, 0.0);

            // Dynamic corrugated container helper (loose heavy prop so impacts topple towers!).
            let loose_container = |plan: &mut Plan, z: f32, y_bottom: f32| {
                let half = vec3(1.22, 1.3, 3.8);
                let id = plan.add(
                    Prop::Container,
                    Shape::Cuboid(half),
                    vec3(0.0, y_bottom + half.y, z),
                    Quat::from_rotation_y(FRAC_PI_2),
                );
                plan.recipe.bodies[id].fixed = false;
                plan.recipe.bodies[id].density = 350.0;
                id
            };

            match kind {
                CatapultKind::ContainerStack => {
                    // Two-tier container stack with crates, barrels and a perched Sedan on top.
                    loose_container(&mut plan, 26.0, 0.0);
                    loose_container(&mut plan, 31.0, 0.0);
                    loose_container(&mut plan, 28.5, 2.6);
                    for &(x, z) in &[(-0.6, 25.0), (0.6, 25.0), (0.0, 32.5)] {
                        plan.barrel(x, 2.6, z);
                    }
                    plan.crate_at(-0.5, 5.2, 26.2, 0.5, 0.05);
                    plan.crate_at(0.5, 5.2, 26.2, 0.5, -0.05);
                    plan.car(0.0, 5.2, 29.2, FRAC_PI_2);
                    plan.stack(0.0, 37.0);
                    plan.car(0.0, 0.0, 42.5, PI);
                    plan.block(Prop::Target, 0.0, 50.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                CatapultKind::TwinTowers => {
                    // Twin container towers with crates, barrels and perched target cars.
                    loose_container(&mut plan, 22.0, 0.0);
                    loose_container(&mut plan, 22.0, 2.6);
                    plan.crate_at(0.0, 5.2, 22.0, 0.55, 0.04);
                    plan.crate_at(0.0, 6.3, 22.0, 0.55, -0.04);

                    plan.stack(0.0, 28.5);
                    plan.car(0.0, 0.0, 29.0, FRAC_PI_2);

                    loose_container(&mut plan, 35.5, 0.0);
                    loose_container(&mut plan, 35.5, 2.6);
                    loose_container(&mut plan, 35.5, 5.2);
                    plan.car(0.0, 7.8, 35.5, FRAC_PI_2);
                    plan.barrel(-0.6, 7.8, 33.8);
                    plan.barrel(0.6, 7.8, 37.2);
                    plan.block(Prop::Target, 0.0, 46.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                CatapultKind::ScrapFortress => {
                    // Three-story scrapyard fortress with perched target cars on tiers 2 and 3.
                    loose_container(&mut plan, 24.0, 0.0);
                    loose_container(&mut plan, 31.0, 0.0);
                    loose_container(&mut plan, 38.0, 0.0);
                    loose_container(&mut plan, 27.5, 2.6);
                    loose_container(&mut plan, 34.5, 2.6);
                    loose_container(&mut plan, 31.0, 5.2);
                    plan.car(0.0, 5.2, 25.5, FRAC_PI_2);
                    plan.car(0.0, 7.8, 31.0, PI);
                    for &(x, z) in &[(-0.5, 35.5), (0.5, 35.5), (0.0, 38.5)] {
                        plan.barrel(x, 2.6, z);
                    }
                    plan.stack(0.0, 44.0);
                    plan.block(Prop::Target, 0.0, 52.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
            }
            plan.toy = Toy::Catapult(Catapult::new(2.0, pad_y));
        }
        Stand::Lever(kind) => {
            plan.cars.clear();
            let add_seesaw = |plan: &mut Plan,
                              z: f32,
                              base_y: f32,
                              half_z: f32,
                              rider: usize,
                              impulse: (f32, f32)| {
                let pivot_y = base_y + 1.9;
                // Concrete fulcrum pedestal beneath the plank center.
                plan.add(
                    Prop::Concrete,
                    Shape::Cuboid(vec3(2.4, 0.85, 0.75)),
                    vec3(0.0, base_y + 0.85, z),
                    Quat::IDENTITY,
                );
                let plank = plan.add(
                    Prop::Deck,
                    Shape::Cuboid(vec3(3.2, 0.28, half_z)),
                    vec3(0.0, pivot_y, z),
                    Quat::from_rotation_x(0.20),
                );
                plan.recipe.bodies[plank].fixed = false;
                plan.recipe.bodies[plank].guided = true;
                Plank::new(plank, vec3(0.0, pivot_y, z), half_z, rider, impulse)
            };

            let base_y = if matches!(kind, LeverKind::CanyonSeesaw) {
                6.0
            } else {
                0.0
            };
            if base_y > 0.0 {
                plan.cliff(-10.0, 9.5, base_y, 4.0);
            }
            let half_z = 6.2;
            let pivot_y = base_y + 1.9;
            // Player's car perched on the front end (+z) of seesaw #1.
            let front_y = pivot_y - (half_z * 0.62) * 0.20_f32.sin() + 0.35;
            plan.car(0.0, front_y, half_z * 0.62, 0.0);

            let anvil_z = -half_z * 0.72;
            let anvil = plan.add(
                Prop::Weight,
                Shape::Cuboid(WEIGHT),
                vec3(0.0, pivot_y + 9.5, anvil_z),
                Quat::IDENTITY,
            );
            plan.recipe.bodies[anvil].fixed = false;
            plan.recipe.bodies[anvil].guided = true;

            let mut planks = Vec::new();
            match kind {
                LeverKind::DoubleCatapult => {
                    // Primary seesaw flings the car onto a second relay seesaw holding a parked Sedan.
                    planks.push(add_seesaw(&mut plan, 0.0, 0.0, half_z, 0, (9.5, 11.5)));
                    let z2 = 27.0;
                    planks.push(add_seesaw(&mut plan, z2, 0.0, 5.8, 1, (9.5, 13.0)));
                    let front2_y = 1.9 - (5.8 * 0.62) * 0.20_f32.sin() + 0.35;
                    plan.car(0.0, front2_y, z2 + 5.8 * 0.62, 0.0);
                    plan.stack(0.0, 42.0);
                    plan.car(0.0, 0.0, 48.0, FRAC_PI_2);
                    plan.block(Prop::Container, 0.0, 55.0, vec3(1.22, 1.3, 4.0), FRAC_PI_2);
                    plan.block(Prop::Target, 0.0, 61.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                LeverKind::DominoRelay => {
                    // Primary seesaw flings car into a chain of five towering loose concrete dominoes.
                    planks.push(add_seesaw(&mut plan, 0.0, 0.0, half_z, 0, (7.6, 14.0)));
                    for k in 0..5 {
                        let dz = 22.0 + k as f32 * 5.2;
                        let dom = plan.add(
                            Prop::Concrete,
                            Shape::Cuboid(vec3(2.5, 3.2, 0.42)),
                            vec3(0.0, 3.2, dz),
                            Quat::IDENTITY,
                        );
                        plan.recipe.bodies[dom].fixed = false;
                        plan.recipe.bodies[dom].density = 420.0;
                    }
                    plan.car(0.0, 0.0, 49.0, FRAC_PI_2);
                    plan.stack(0.0, 55.0);
                    plan.block(Prop::Target, 0.0, 62.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
                LeverKind::CanyonSeesaw => {
                    // Elevated cliff seesaw launches across the gorge into a stacked container tower.
                    planks.push(add_seesaw(&mut plan, 0.0, base_y, half_z, 0, (8.2, 12.5)));
                    for &(z, y) in &[(31.0, 0.0), (36.0, 0.0), (33.5, 2.6)] {
                        let c = plan.add(
                            Prop::Container,
                            Shape::Cuboid(vec3(1.22, 1.3, 3.8)),
                            vec3(0.0, y + 1.3, z),
                            Quat::from_rotation_y(FRAC_PI_2),
                        );
                        plan.recipe.bodies[c].fixed = false;
                        plan.recipe.bodies[c].density = 350.0;
                    }
                    plan.car(0.0, 5.2, 33.5, FRAC_PI_2);
                    plan.stack(0.0, 43.0);
                    plan.car(0.0, 0.0, 49.0, PI);
                    plan.block(Prop::Target, 0.0, 58.0, vec3(3.4, 1.6, 0.9), 0.0);
                }
            }
            plan.toy = Toy::Lever(Lever::new(anvil, anvil_z, pivot_y, planks));
        }
        Stand::Chute(kind) => {
            plan.cars.clear();
            // Towering concrete walls forming the vertical scrap chute (`z = -8.2..+8.2`).
            for side in [-1.0, 1.0] {
                plan.add(
                    Prop::Cliff,
                    Shape::Cuboid(vec3(3.8, 12.5, 1.2)),
                    vec3(0.0, 12.5, side * 8.6),
                    Quat::IDENTITY,
                );
            }
            // Three staggered release bays below the 20 t overhead block.
            let mut traps = Vec::new();
            for (k, &(z, y, delay)) in [(-2.6, 14.8, 0.0), (2.6, 16.6, 0.65), (-0.5, 18.6, 1.3)]
                .iter()
                .enumerate()
            {
                let trap_at = vec3(0.0, y - 0.25, z);
                let body = plan.add(
                    Prop::Crown,
                    Shape::Cuboid(vec3(2.8, 0.25, 2.5)),
                    trap_at,
                    Quat::IDENTITY,
                );
                plan.recipe.bodies[body].fixed = false;
                plan.recipe.bodies[body].guided = true;
                traps.push(Trap {
                    body,
                    at: trap_at,
                    delay,
                    open: false,
                });
                let yaw = if k % 2 == 0 { 0.0 } else { PI };
                plan.car(0.0, y, z, yaw);
            }

            // Overhead 20 t crusher anvil poised above the shaft.
            let anvil = plan.add(
                Prop::Weight,
                Shape::Cuboid(vec3(2.2, 0.85, 3.2)),
                vec3(0.0, 21.8, 0.0),
                Quat::IDENTITY,
            );
            plan.recipe.bodies[anvil].fixed = false;
            plan.recipe.bodies[anvil].guided = true;

            let mut paddles = Vec::new();
            let mut jaws = Vec::new();
            match kind {
                ChuteKind::PlinkoChute => {
                    // Alternating angled steel wall baffles + horizontal steel Plinko pins.
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 3.2)),
                        vec3(0.0, 11.4, -4.8),
                        Quat::from_rotation_x(0.42),
                    );
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 3.2)),
                        vec3(0.0, 8.0, 4.8),
                        Quat::from_rotation_x(-0.42),
                    );
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 3.0)),
                        vec3(0.0, 4.6, -4.8),
                        Quat::from_rotation_x(0.42),
                    );
                    // Horizontal Plinko pins spanning x across the shaft.
                    for &(y, z) in &[(9.8, 0.0), (6.5, -1.6), (6.5, 2.0), (3.4, 1.4)] {
                        plan.add(
                            Prop::Post,
                            Shape::Cuboid(vec3(3.2, 0.38, 0.38)),
                            vec3(0.0, y, z),
                            Quat::IDENTITY,
                        );
                    }
                    for &(x, z) in &[(-0.5, -2.2), (0.5, 0.0), (-0.4, 2.2), (0.4, 3.6)] {
                        plan.barrel(x, 0.0, z);
                    }
                }
                ChuteKind::PaddleShaft => {
                    // Two counter-rotating steel striker paddles + angled top funnels.
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 2.6)),
                        vec3(0.0, 12.6, -5.0),
                        Quat::from_rotation_x(0.48),
                    );
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 2.6)),
                        vec3(0.0, 12.6, 5.0),
                        Quat::from_rotation_x(-0.48),
                    );
                    for &(y, z, omega) in &[(9.6, -1.4, 2.4), (5.6, 1.6, -2.7)] {
                        let body = plan.add(
                            Prop::Crown,
                            Shape::Cuboid(vec3(2.8, 0.35, 3.1)),
                            vec3(0.0, y, z),
                            Quat::IDENTITY,
                        );
                        plan.recipe.bodies[body].fixed = false;
                        plan.recipe.bodies[body].guided = true;
                        paddles.push(Paddle::new(body, vec3(0.0, y, z), omega));
                    }
                    for &(x, z) in &[(-0.5, -1.5), (0.5, 1.5)] {
                        plan.barrel(x, 0.0, z);
                    }
                }
                ChuteKind::JawsPit => {
                    // Twin reciprocating horizontal hydraulic jaws clamping across the shaft!
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 2.6)),
                        vec3(0.0, 12.4, -5.0),
                        Quat::from_rotation_x(0.45),
                    );
                    plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(3.2, 0.35, 2.6)),
                        vec3(0.0, 12.4, 5.0),
                        Quat::from_rotation_x(-0.45),
                    );
                    for &(y, phase) in &[(8.8, 0.0), (4.6, 0.5)] {
                        for side in [-1.0, 1.0] {
                            let body = plan.add(
                                Prop::Plate,
                                Shape::Cuboid(vec3(2.2, 0.45, 1.6)),
                                vec3(0.0, y, side * 5.8),
                                Quat::IDENTITY,
                            );
                            plan.recipe.bodies[body].fixed = false;
                            plan.recipe.bodies[body].guided = true;
                            jaws.push(Jaw::new(body, side, y, side * 5.8, side * 1.9, phase));
                        }
                    }
                    for &(x, z) in &[(-0.5, -1.2), (0.5, 1.2)] {
                        plan.barrel(x, 0.0, z);
                    }
                }
            }
            plan.toy = Toy::Chute(Chute::new(anvil, traps, paddles, jaws));
        }
        Stand::Ram(kind) => {
            plan.cars.clear();
            let ram_y = |z: f32| -> f32 {
                match kind {
                    RamKind::JunkyardRun => {
                        let base = if z <= 2.0 {
                            8.5
                        } else {
                            (8.5 - (z - 2.0) * 0.135).max(0.0)
                        };
                        let bump1 = 0.85 * (-((z - 29.0) / 3.8).powi(2)).exp();
                        let bump2 = 0.95 * (-((z - 54.0) / 4.0).powi(2)).exp();
                        base + bump1 + bump2
                    }
                    RamKind::ShackAlley => {
                        let base = if z <= 2.0 {
                            10.0
                        } else {
                            (10.0 - (z - 2.0) * 0.145).max(0.0)
                        };
                        let bump = 0.9 * (-((z - 35.0) / 3.8).powi(2)).exp();
                        base + bump
                    }
                    RamKind::MegaGauntlet => {
                        let base = if z <= 2.0 {
                            12.0
                        } else {
                            (12.0 - (z - 2.0) * 0.16).max(0.0)
                        };
                        let bump1 = 1.05 * (-((z - 26.0) / 3.6).powi(2)).exp();
                        let bump2 = 1.1 * (-((z - 55.0) / 3.8).powi(2)).exp();
                        base + bump1 + bump2
                    }
                }
            };
            let track_end = match kind {
                RamKind::JunkyardRun => 84.0,
                RamKind::ShackAlley => 88.0,
                RamKind::MegaGauntlet => 90.0,
            };

            // Build smooth downhill concrete scrapyard hillside with solid bedrock beneath.
            let seg_z: f32 = 4.0;
            let mut z: f32 = -10.0;
            while z < track_end - 2.0 {
                let z0 = z;
                let z1 = (z + seg_z).min(track_end - 2.0);
                let y0 = ram_y(z0);
                let y1 = ram_y(z1);
                if y0 > 0.05 || y1 > 0.05 {
                    let dz = z1 - z0;
                    let dy = y1 - y0;
                    let slope = (dy / dz).atan();
                    let len = dz.hypot(dy);
                    let half = vec3(3.6, 0.36, len * 0.5 + 0.08);
                    let turn = Quat::from_rotation_x(-slope);
                    let top = vec3(0.0, (y0 + y1) * 0.5, (z0 + z1) * 0.5);
                    let at = top - turn * Vec3::Y * half.y;
                    plan.add(Prop::Concrete, Shape::Cuboid(half), at, turn);
                    // Solid concrete support underneath, tucked cleanly below the sloped deck.
                    let fill_top = y0.min(y1) - 0.34;
                    if fill_top > 0.2 {
                        let half_y = fill_top * 0.5;
                        let half_z = (z1 - z0) * 0.5 + 0.05;
                        plan.add(
                            Prop::Concrete,
                            Shape::Cuboid(vec3(3.4, half_y, half_z)),
                            vec3(0.0, half_y, (z0 + z1) * 0.5),
                            Quat::IDENTITY,
                        );
                    }
                }
                z = z1;
            }
            // Roadside steel distance posts every 20 m behind the lane.
            for k in 0..4 {
                let pz = 20.0 + k as f32 * 20.0;
                let py = ram_y(pz);
                plan.add(
                    Prop::Post,
                    Shape::Cuboid(vec3(0.22, 1.8, 0.22)),
                    vec3(4.2, py + 1.8, pz),
                    Quat::IDENTITY,
                );
            }
            // End-of-line concrete target backstop.
            plan.block(Prop::Target, 0.0, track_end, vec3(3.6, 2.0, 0.9), 0.0);

            // Helper to spawn a destructible scrapyard shack on the hillside.
            let add_shack = |plan: &mut Plan, sz: f32| {
                let y_back = ram_y(sz - 1.9);
                let y_front = ram_y(sz + 1.9);
                let y_mid = ram_y(sz);
                let top = y_back.max(y_front) + 3.2;
                // Left and right timber walls (along z).
                plan.add(
                    Prop::Crate,
                    Shape::Cuboid(vec3(1.15, 1.55, 0.24)),
                    vec3(0.0, y_back + 1.55, sz - 1.9),
                    Quat::IDENTITY,
                );
                plan.add(
                    Prop::Crate,
                    Shape::Cuboid(vec3(1.15, 1.55, 0.24)),
                    vec3(0.0, y_front + 1.55, sz + 1.9),
                    Quat::IDENTITY,
                );
                // Loose overhead timber crossbeam and pitched steel roof planks.
                let beam = plan.add(
                    Prop::Crate,
                    Shape::Cuboid(vec3(1.25, 0.24, 2.4)),
                    vec3(0.0, top, sz),
                    Quat::IDENTITY,
                );
                plan.recipe.bodies[beam].fixed = false;
                plan.recipe.bodies[beam].density = 110.0;
                for (dz, ang) in [(-1.1, -0.34_f32), (1.1, 0.34_f32)] {
                    let roof = plan.add(
                        Prop::Crown,
                        Shape::Cuboid(vec3(1.25, 0.16, 1.35)),
                        vec3(0.0, top + 0.65, sz + dz),
                        Quat::from_rotation_x(ang),
                    );
                    plan.recipe.bodies[roof].fixed = false;
                    plan.recipe.bodies[roof].density = 110.0;
                }
                plan.crate_at(-0.35, y_mid, sz - 0.55, 0.45, 0.04);
                plan.crate_at(0.35, y_mid, sz + 0.55, 0.45, -0.05);
                plan.barrel(0.0, y_mid, sz + 0.05);
            };

            let start_y = ram_y(-3.0);
            plan.car(0.0, start_y, -3.0, 0.0);

            // Guided steel wedge plow riding in front of the player's car.
            let plow = plan.add(
                Prop::Crown,
                Shape::Cuboid(vec3(1.18, 0.52, 0.22)),
                vec3(0.0, start_y + 0.54, -3.0 + size.z + 0.55),
                Quat::from_rotation_x(-0.34),
            );
            plan.recipe.bodies[plow].fixed = false;
            plan.recipe.bodies[plow].guided = true;

            match kind {
                RamKind::JunkyardRun => {
                    // Crate barricade, parked junkers, wooden shack, and final scrap pile.
                    let y1 = ram_y(10.0);
                    plan.crate_at(-0.4, y1, 10.0, 0.52, 0.04);
                    plan.crate_at(0.4, y1, 10.0, 0.52, -0.06);
                    plan.crate_at(0.0, y1 + 1.04, 10.0, 0.52, 0.02);
                    plan.barrel(0.0, ram_y(14.0), 14.0);
                    plan.car(0.0, ram_y(20.0) + 0.05, 20.0, FRAC_PI_2);
                    add_shack(&mut plan, 40.0);
                    plan.car(0.0, ram_y(52.0) + 0.05, 52.0, PI);
                    plan.barrel(-0.5, ram_y(60.0), 60.0);
                    plan.barrel(0.5, ram_y(60.0), 60.0);
                    plan.car(0.0, ram_y(67.0) + 0.05, 67.0, FRAC_PI_2);
                    let y2 = ram_y(75.0);
                    plan.crate_at(0.0, y2, 75.0, 0.55, 0.0);
                    plan.crate_at(0.0, y2 + 1.1, 75.0, 0.55, 0.05);
                }
                RamKind::ShackAlley => {
                    // Three timber-and-steel shacks alternating with parked junker cars.
                    add_shack(&mut plan, 15.0);
                    plan.car(0.0, ram_y(27.0) + 0.05, 27.0, FRAC_PI_2);
                    add_shack(&mut plan, 43.0);
                    plan.car(0.0, ram_y(55.0) + 0.05, 55.0, PI);
                    add_shack(&mut plan, 68.0);
                    plan.car(0.0, ram_y(78.0) + 0.05, 78.0, FRAC_PI_2);
                }
                RamKind::MegaGauntlet => {
                    // Steep downhill with stacked crates, container jump, heavy shack, and 2-car blockade.
                    let y1 = ram_y(10.0);
                    for row in 0..3 {
                        plan.crate_at(0.0, y1 + row as f32 * 0.96, 10.0, 0.48, 0.03 * row as f32);
                    }
                    plan.car(0.0, ram_y(19.0) + 0.05, 19.0, FRAC_PI_2);
                    add_shack(&mut plan, 39.0);
                    plan.car(0.0, ram_y(52.0) + 0.05, 52.0, PI);
                    plan.car(0.0, ram_y(64.0) + 0.05, 64.0, FRAC_PI_2);
                    add_shack(&mut plan, 75.0);
                }
            }
            plan.toy = Toy::Ram(Ram::new(plow, vec3(0.0, start_y, -3.0), track_end));
        }
        Stand::Street => road::lay(&mut plan),
    }
    plan
}
