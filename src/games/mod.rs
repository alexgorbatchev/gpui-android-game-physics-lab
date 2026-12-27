//! Games on top of the physics engines. A game lays out bodies, gives one a push when the
//! player lets go, and watches what comes of it. The engine moves everything.

mod construction;
pub mod crash;
pub mod dice;
pub mod elevators;
mod flight;
mod fold;
pub mod gadgets;
mod golf;
mod hourglass;
mod kit;
mod labyrinth;
pub mod parking;
mod pinball;
pub mod race;
pub mod side;
mod siege;
mod space;
mod span;
mod tower;
mod tray;
mod workshop;

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    camera::{Camera, Orbit},
    feel::Feel,
    form::Model,
    panel::Panel,
    scene::{Body, Recipe, Scene, Trim, semi},
    settings::Tweaks,
    sim::Ray,
    worlds::World,
};

/// What a game may see and touch.
pub struct Field<'a> {
    pub world: &'a mut dyn World,
    pub bodies: &'a mut Vec<Body>,
    pub trims: &'a mut Vec<Trim>,
    /// Bangs to show: where, and how far they reach.
    pub bangs: &'a mut Vec<(Vec3, f32)>,
    pub feel: &'a Feel,
    /// The hardest knock that the hand did not feel yet, up to 1.
    pub knock: &'a mut f32,
}

impl Field<'_> {
    fn add(&mut self, body: Body) -> usize {
        self.world.add(&body);
        self.bodies.push(body);
        self.bodies.len() - 1
    }

    fn at(&self, body: usize) -> Vec3 {
        self.world.pose(body).0
    }

    fn speed(&self, body: usize) -> f32 {
        self.world.velocity(body).length()
    }

    /// Lets the hand feel a knock, as hard as `strength`, up to 1.
    fn thump(&mut self, strength: f32) {
        *self.knock = self.knock.max(strength.min(1.0));
    }

    /// Takes a body out of the game.
    fn remove(&mut self, body: usize) {
        self.world.remove(body);
    }
}

/// What the player reads while playing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hud {
    /// Figures, each with its name.
    pub facts: Vec<(&'static str, String)>,
    /// What to do, until the player has done it, or what just happened.
    pub hint: Option<String>,
}

/// How a level ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub title: String,
    pub text: String,
    /// Up to 3, in games that give any.
    pub stars: Option<u8>,
    /// What counts as a record, if the level was finished.
    pub score: Option<u32>,
}

/// A round light, brightest in the middle.
#[derive(Clone, Copy, Debug)]
pub struct Halo {
    pub at: Vec3,
    /// How far it reaches.
    pub size: f32,
    /// Linear, and brighter than 1 where it glares.
    pub color: [f32; 3],
}

/// A band of light along a line.
#[derive(Clone, Debug)]
pub struct Streak {
    /// Each point with half the width and how bright it is there.
    pub points: Vec<(Vec3, f32, f32)>,
    pub color: [f32; 3],
}

/// The lights over a scene in space.
#[derive(Clone, Debug, Default)]
pub struct Shine {
    pub halos: Vec<Halo>,
    pub streaks: Vec<Streak>,
    /// Halos around bodies, by body, size and color.
    pub near: Vec<(usize, f32, [f32; 3])>,
    /// Streaks behind bodies, by body, half their width and color.
    pub tails: Vec<(usize, f32, [f32; 3])>,
}

/// An eye that goes where the game takes it.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub at: Vec3,
    pub turn: Quat,
    /// How much it sees from top to bottom, in radians.
    pub field: f32,
}

/// Something to find: ringed on the screen, or pointed at from its edge.
#[derive(Clone, Copy, Debug)]
pub struct Sign {
    pub at: Vec3,
    /// How far it reaches.
    pub size: f32,
    /// As 0xRRGGBB.
    pub color: u32,
}

/// Where a finger must land to play. Elsewhere it turns the eye.
#[derive(Clone, Copy, Debug)]
pub enum Reach {
    Nowhere,
    Anywhere,
    Near(Vec3),
}

/// A button that a game lays over the bottom of the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    /// What `Game::strike` is told.
    pub id: usize,
    pub label: String,
    /// Chosen, so it stays lit.
    pub on: bool,
    /// Of any use now.
    pub live: bool,
    /// What the player will most likely want next.
    pub main: bool,
    /// The first of another kind than those before it in its row.
    pub apart: bool,
}

impl Key {
    pub fn new(id: usize, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            on: false,
            live: true,
            main: false,
            apart: false,
        }
    }
}

/// Where a finger is.
#[derive(Clone, Copy, Debug)]
pub struct Tip {
    /// From the eye through that point.
    pub ray: Ray,
    /// In points from the top left of the scene, and how large the scene is.
    pub at: Vec2,
    pub area: Vec2,
    /// What the ray came from, to go from there to the scene and back.
    pub camera: Camera,
}

/// What a finger on the scene just did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Press,
    Move,
    Lift,
    /// The system took it away, which plays nothing.
    Cancel,
}

/// The last while of a game that can be gone back to, in seconds as watched.
#[derive(Clone, Debug, PartialEq)]
pub struct Reel {
    pub at: f32,
    pub length: f32,
    /// Shows the present.
    pub live: bool,
    pub plays: bool,
    /// When something worth a look happened.
    pub marks: Vec<f32>,
}

/// Where to go on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wind {
    To(f32),
    /// Plays on from where it is, or from a little before the last mark.
    Play,
    Pause,
    /// To the next moment.
    Next,
    Live,
}

pub trait Game {
    /// Watches what the last step of the engine did.
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32);
    fn reach(&self) -> Reach;
    /// A finger landed.
    fn press(&mut self) {}
    /// It is `by` points from there now, to the right and down, seen by an eye turned by `yaw`.
    /// Where it works as a stick, `by` is how far that leans, up to 1.
    fn aim(&mut self, _by: Vec2, _yaw: f32) {}
    /// It lifted.
    fn release(&mut self, _field: &mut Field) {}
    /// A finger did this. Asked first of all when one lands:
    /// if the answer is true, the game gets the rest of what it does here too, and otherwise it
    /// goes on to `reach`, and may turn the eye.
    fn finger(&mut self, _tip: Tip, _touch: Touch, _field: &mut Field) -> bool {
        false
    }
    /// A finger that the game did not claim lifted right where it landed.
    fn tap(&mut self, _tip: Tip, _field: &mut Field) {}
    /// Where every finger on the scene is, in points from its top left, before each frame. A
    /// computer has one at most. For controls that take two hands, which must also claim their
    /// places in `finger`, or the first of them turns the eye.
    fn fingers(&mut self, _at: &[Vec2], _area: Vec2) {}
    /// The buttons to show now, in rows from the top.
    fn keys(&self) -> Vec<Vec<Key>> {
        Vec::new()
    }
    /// The button with this id was tapped.
    fn strike(&mut self, _key: usize, _field: &mut Field) {}
    /// Controls to lay over part of the scene, while the player has them open. The buttons make
    /// way for them on a narrow screen.
    fn panel(&self) -> Option<Panel> {
        None
    }
    /// A control of the panel is at `value` now, or the player opened another tab or closed it.
    fn turn(&mut self, _dial: usize, _value: f32, _field: &mut Field) {}
    /// How many times faster than usual the game wants to go. Each step is as long as ever.
    fn haste(&self) -> u32 {
        1
    }
    /// A stick to draw on the scene: where its middle is, and how far it is pushed, up to 1.
    /// The game claims the finger on it itself.
    fn knob(&self) -> Option<(Vec2, Vec2)> {
        None
    }
    /// How fast time goes, as a share of the usual, in a game that slows it down to show more.
    fn slow(&self) -> f32 {
        1.0
    }
    /// What there is to go back to, in a game that keeps it. While that does not show the
    /// present, the engine rests.
    fn reel(&self) -> Option<Reel> {
        None
    }
    fn wind(&mut self, _wind: Wind) {}
    /// Plays the past on by `dt` seconds as watched.
    fn watch(&mut self, _dt: f32) {}
    /// Where a body is drawn, `blend` of the way from the last step but one to the last, in a
    /// game that remembers.
    fn placed(&self, _body: usize, _blend: f32) -> Option<(Vec3, Quat)> {
        None
    }
    /// Whether the stick in the corner drives something of the game's own, through `drives`.
    fn stick(&self) -> bool {
        false
    }
    /// How far an eye behind what the player drives is turned, and how fast that goes, if it is
    /// the game's own.
    fn behind(&self) -> Option<(f32, f32)> {
        None
    }
    /// The cars to show, in the game that wrecks them.
    fn crash(&self) -> Option<&crash::Crash> {
        None
    }
    /// The building to show, in a game that is about one.
    fn tower(&self) -> Option<&elevators::Elevators> {
        None
    }
    /// A scene to lay out afresh, which takes the place of all bodies, joints and trims, while
    /// the game goes on. Asked before every frame. A game in which the player builds gives one
    /// whenever the plan changes, with everything fixed, and one with everything loose to try
    /// it out.
    fn remake(&mut self) -> Option<Recipe> {
        None
    }
    /// What the machine of the scene gets of the stick that the player pushes to `stick`, as
    /// `World::steer` takes it.
    fn drives(&mut self, stick: Vec3) -> Vec3 {
        stick
    }
    /// Which halves of the screen have a finger on them, left and right.
    fn thumbs(&mut self, _down: [bool; 2]) {}
    /// The system took it away, which plays nothing.
    fn cancel(&mut self) {}
    /// Where the eye looks, and how near it stands as a share of the usual.
    fn view(&self) -> (Vec3, f32);
    /// From where the eye looks at first.
    fn orbit(&self) -> Orbit;
    /// Whether the finger works as a stick, wherever it lands.
    fn steers(&self) -> bool {
        false
    }
    /// Half the width and height that the eye sees, if it looks straight at z = 0 and never
    /// moves.
    fn frame(&self) -> Option<Vec2> {
        None
    }
    /// The eye, in a game that moves it itself.
    fn sight(&self) -> Option<Sight> {
        None
    }
    /// Where the light comes from, if not from above a floor.
    fn sun(&self) -> Option<Vec3> {
        None
    }
    /// How a body is drawn that the engine has turned by `turn`.
    fn shown(&self, _body: usize, turn: Quat) -> Quat {
        turn
    }
    /// What the player should find.
    fn signs(&self) -> Vec<Sign> {
        Vec::new()
    }
    /// What shines, in a game that plays before the stars.
    fn shine(&self) -> Option<Shine> {
        None
    }
    /// Where a shot would go, as dots.
    fn trace(&self, _gravity: f32) -> Vec<Vec3> {
        Vec::new()
    }
    /// Models of its own, for show.
    fn models(&self) -> &[Model] {
        &[]
    }
    /// Cables, for show.
    fn ropes(&self) -> Vec<[Vec3; 2]> {
        Vec::new()
    }
    /// What the button is called that starts the level over once it ended.
    fn again(&self) -> &'static str {
        "Play again"
    }
    /// The truck to draw, in the game that has one.
    fn semi(&self) -> Option<semi::Look> {
        None
    }
    /// The controls of a truck to lay over the scene.
    fn cab(&self) -> Option<parking::Cab> {
        None
    }
    /// A key of a keyboard went down or up. Says whether the game wants it.
    fn typed(&mut self, _key: &str, _down: bool) -> bool {
        false
    }
    fn hud(&self) -> Hud;
    fn verdict(&self) -> Option<&Verdict>;
}

/// The scene for a level, and the game that watches over it. `None` for a scene that is no
/// game. `height` is how tall a scene ten meters wide would be on this screen.
pub fn build(scene: Scene, level: usize, height: f32) -> Option<(Recipe, Box<dyn Game>)> {
    match scene {
        Scene::Siege => Some(siege::build(level)),
        Scene::Golf => Some(golf::build(level)),
        Scene::Tower => Some(tower::build()),
        Scene::Space => Some(space::build(height)),
        Scene::Flight => Some(flight::build()),
        Scene::Race => Some(race::build(level)),
        Scene::Span => Some(span::build(level)),
        Scene::Construction => Some(construction::build(level)),
        Scene::Workshop => Some(workshop::build()),
        Scene::Gadgets => Some(gadgets::build(level)),
        Scene::Parking => Some(parking::build(level)),
        Scene::Elevators => Some(elevators::build(level)),
        Scene::Tumbler => Some(side::tumbler::build(level)),
        Scene::Factory => Some(side::factory::build(level)),
        Scene::SkiJump => Some(side::skijump::build(level)),
        Scene::DoomBridge => Some(side::bridge::build(level)),
        Scene::Slingshot => Some(side::slingshot::build(level)),
        Scene::Seesaw => Some(side::seesaw::build(level)),
        Scene::Shaft => Some(side::shaft::build(level)),
        Scene::Plow => Some(side::plow::build(level)),
        _ if scene.wreck() => Some(crash::build(scene, level)),
        Scene::Labyrinth => Some(labyrinth::build(level, height)),
        Scene::Dice => Some(dice::build(height)),
        Scene::Fold => Some(fold::build()),
        Scene::Hourglass => Some(hourglass::build(height)),
        Scene::Pinball => Some(pinball::build(height)),
        _ => None,
    }
}

/// The names of a game's levels. One that goes on until the player fails has none.
pub fn levels(scene: Scene) -> &'static [&'static str] {
    match scene {
        Scene::Siege => &siege::NAMES,
        Scene::Golf => &golf::NAMES,
        Scene::Construction => &construction::NAMES,
        Scene::Span => &span::NAMES,
        Scene::Gadgets => &gadgets::NAMES,
        Scene::Labyrinth => &labyrinth::NAMES,
        Scene::Elevators => &elevators::NAMES,
        Scene::Tumbler => &side::tumbler::NAMES,
        Scene::Factory => &side::factory::NAMES,
        Scene::SkiJump => &side::skijump::NAMES,
        Scene::DoomBridge => &side::bridge::NAMES,
        Scene::Slingshot => &side::slingshot::NAMES,
        Scene::Seesaw => &side::seesaw::NAMES,
        Scene::Shaft => &side::shaft::NAMES,
        Scene::Plow => &side::plow::NAMES,
        Scene::Parking => &parking::NAMES,
        _ if scene.wreck() => crash::names(scene),
        Scene::Race => &race::NAMES,
        _ => &[],
    }
}

/// What a game calls a level.
pub fn unit(scene: Scene) -> &'static str {
    match scene {
        Scene::Golf => "Hole",
        _ => "Level",
    }
}

/// How a record reads.
pub fn figure(scene: Scene, score: u32) -> String {
    match scene {
        Scene::Span => format!("${score}"),
        Scene::Race => race::clock(score as f32 / 100.0),
        Scene::Parking => parking::clock(score),
        Scene::Gadgets => match score {
            1 => "1 part".into(),
            _ => format!("{score} parts"),
        },
        _ => score.to_string(),
    }
}

/// Whether `new` beats `old` as a record.
pub fn beats(scene: Scene, new: u32, old: u32) -> bool {
    match scene {
        Scene::Tower | Scene::Space | Scene::Flight | Scene::Fold | Scene::Pinball => new > old,
        Scene::Elevators
        | Scene::Tumbler
        | Scene::Factory
        | Scene::SkiJump
        | Scene::DoomBridge
        | Scene::Slingshot
        | Scene::Seesaw
        | Scene::Shaft
        | Scene::Plow => new > old,
        _ => new < old,
    }
}

/// Whether the tweaks leave the world as the levels were made for, so that records compare.
pub fn fair(tweaks: &Tweaks) -> bool {
    let usual = Tweaks::default();
    (
        tweaks.gravity,
        tweaks.wind,
        tweaks.bounce,
        tweaks.friction,
        tweaks.speed,
    ) == (
        usual.gravity,
        usual.wind,
        usual.bounce,
        usual.friction,
        usual.speed,
    )
}
