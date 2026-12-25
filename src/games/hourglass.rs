//! Hourglass: sand that falls the way the phone is really held. Turn the phone over to run it
//! again.

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Reach, Verdict, tray::Hold};
use crate::{
    camera::Orbit,
    feel::EARTH,
    scene::{BRASS, Body, Dice, KEG, PALE, Recipe, SAND, STEEL, Shape},
};

const GRAINS: usize = 460;
/// How much of one bulb the sand fills.
const FULL: f32 = 0.6;
/// Half how wide the neck is, in grains.
const NECK: f32 = 3.2;
/// Half how thick the glass is.
const THIN: f32 = 0.08;
/// Grains wedge themselves in the neck now and then. Those near it are knocked loose, this hard
/// in m/s, once none got through for so long, in seconds.
const WEDGED: f32 = 0.3;
const LOOSE: f32 = 1.6;
/// Below this pull along the screen, the phone lies too flat for sand to run, in m/s².
const FLAT: f32 = 1.5;
/// How long the glass takes to turn over where the phone cannot tell, in seconds.
const FLIP: f32 = 0.8;

struct Hourglass {
    middle: Vec2,
    /// Half its height and its width.
    half: Vec2,
    neck: f32,
    grains: Vec<usize>,
    /// Which end each grain was in, the upper one above 0.
    ends: Vec<f32>,
    hold: Hold,
    tilts: bool,
    /// How far the glass is turned over, in half turns, and how far it should be.
    turned: f32,
    turns: f32,
    /// Which end is down, 1 for the one at the top of the screen.
    down: f32,
    /// How long the sand has been running, and how long it took the last time.
    run: Option<f32>,
    last: Option<f32>,
    share: f32,
    flat: bool,
    /// How long no grain got through.
    still: f32,
    luck: Dice,
}

/// How far to the side the glass is at `y` from the neck, both as shares of half its size.
const OUTLINE: [(f32, f32); 5] = [
    (0.0, 0.05),
    (0.32, 0.2),
    (1.0, 0.62),
    (1.0, 0.9),
    (0.86, 1.0),
];

pub fn build(height: f32) -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    let tall = ((height - 1.9) / 2.0).min(7.6);
    let wide = (tall * 0.68).min(4.4);
    let middle = Vec2::new(0.0, 0.45 + tall);
    let half = Vec2::new(wide, tall);
    // One bulb, as slices of the outline, holds this much.
    let room: f32 = OUTLINE
        .windows(2)
        .map(|pair| (pair[0].0 + pair[1].0) * (pair[1].1 - pair[0].1))
        .sum::<f32>()
        * wide
        * tall;
    // Round grains leave gaps.
    let grain = (room * FULL * 0.82 / (GRAINS as f32 * std::f32::consts::PI)).sqrt();
    let neck = grain * NECK;
    let outline = OUTLINE.map(|(x, y)| Vec2::new(neck + x * (wide - neck), y * tall));

    let mut wall = |from: Vec2, to: Vec2, thick: f32, color: u8| {
        let along = to - from;
        // Round ends, so that what is joined at an angle has no gap or spur there.
        let shape = Shape::Capsule(along.length() / 2.0, thick);
        let mut wall = Body::wall(shape, ((from + to) / 2.0).extend(0.0))
            .angle(along.y.atan2(along.x) - std::f32::consts::FRAC_PI_2);
        wall.color = color;
        wall.grip = 0.3;
        wall.bounce = Some(0.0);
        recipe.bodies.push(wall);
    };
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        // The glass lies outside of the outline.
        let spot = |at: Vec2| middle + Vec2::new(at.x + THIN, at.y) * Vec2::new(x, y);
        for pair in outline.windows(2) {
            wall(spot(pair[0]), spot(pair[1]), THIN, STEEL);
        }
    }
    for x in [-1.0, 1.0] {
        let side = middle + Vec2::X * x * (neck + THIN);
        let reach = Vec2::Y * outline[0].y;
        wall(side - reach, side + reach, THIN, STEEL);
    }
    for y in [-1.0, 1.0] {
        let at = middle + Vec2::Y * y * (tall + 0.13);
        let reach = Vec2::X * wide;
        wall(at - reach, at + reach, 0.14, BRASS);
    }

    let mut luck = Dice(0x5A_4D);
    let first = recipe.bodies.len();
    let step = grain * 2.02;
    // The sand starts at the top and runs at once.
    let mut y = outline[1].y;
    'rows: loop {
        let pair = outline.windows(2).find(|pair| y < pair[1].y);
        let Some([a, b]) = pair.and_then(|pair| <[Vec2; 2]>::try_from(pair).ok()) else {
            break;
        };
        let reach = a.lerp(b, ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0)).x - grain * 1.6;
        let count = (reach * 2.0 / step) as usize;
        for k in 0..=count {
            if recipe.bodies.len() - first == GRAINS {
                break 'rows;
            }
            let x = (k as f32 - count as f32 / 2.0) * step + luck.spread(grain * 0.01);
            let mut one = Body::new(Shape::Ball(grain), (middle + Vec2::new(x, y)).extend(0.0));
            one.color = [SAND, SAND, SAND, KEG, PALE][(luck.unit() * 5.0) as usize % 5];
            one.grip = 0.15;
            one.bounce = Some(0.0);
            recipe.bodies.push(one);
        }
        y += step;
    }
    let grains: Vec<usize> = (first..recipe.bodies.len()).collect();
    let game = Hourglass {
        middle,
        half,
        neck,
        ends: vec![1.0; grains.len()],
        grains,
        hold: Hold::default(),
        tilts: false,
        turned: 0.0,
        turns: 0.0,
        down: -1.0,
        run: Some(0.0),
        last: None,
        share: 0.0,
        flat: false,
        still: 0.0,
        luck,
    };
    (recipe, Box::new(game))
}

impl Game for Hourglass {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.tilts = field.feel.pull.is_some();
        self.turned += (self.turns - self.turned).clamp(-dt / FLIP, dt / FLIP);
        let pull = field.feel.pull.unwrap_or_else(|| {
            let (x, y) = (self.turned * std::f32::consts::PI).sin_cos();
            Vec3::new(x, -y, 0.0) * EARTH
        });
        let pull = pull.with_z(0.0) * gravity / EARTH;
        self.flat = pull.length() < FLAT;
        self.hold.tilt(field, pull);
        if !self.flat && pull.y.abs() > pull.x.abs() && pull.y.signum() != self.down {
            self.down = pull.y.signum();
            self.run = None;
        }
        let mut crossed = 0;
        for (&k, end) in self.grains.iter().zip(&mut self.ends) {
            let at = field.at(k).truncate() - self.middle;
            if at.x.abs() > self.half.x + 0.3 || at.y.abs() > self.half.y + 0.3 {
                // It was squeezed out through the glass.
                let to = self.middle + Vec2::X * self.neck * 0.4 * end.signum();
                field.world.place(k, to.extend(0.0), Quat::IDENTITY);
            } else if at.y * *end < -self.neck * 0.3 {
                *end = -*end;
                crossed += 1;
            }
        }
        if crossed > 0 {
            self.still = 0.0;
            field.thump(0.06 + 0.05 * crossed as f32);
        } else if !self.flat && self.share < 1.0 {
            self.still += dt;
        }
        if self.still > WEDGED {
            self.still = 0.0;
            for &k in &self.grains {
                if field.at(k).truncate().distance(self.middle) < self.neck * 2.6 {
                    let to = Vec2::from_angle(self.luck.spread(std::f32::consts::PI)) * LOOSE;
                    field.world.push(k, to.extend(0.0));
                }
            }
            field.world.rouse();
        }
        let through = self.ends.iter().filter(|&&end| end == self.down).count();
        self.share = through as f32 / self.grains.len().max(1) as f32;
        match &mut self.run {
            // It starts over once most of the sand is up again.
            None if self.share < 0.3 => self.run = Some(0.0),
            Some(seconds) if self.share < 0.985 => {
                if !self.flat {
                    *seconds += dt;
                }
            }
            Some(seconds) if self.last != Some(*seconds) => {
                self.last = Some(*seconds);
                field.thump(1.0);
            }
            _ => {}
        }
    }

    fn reach(&self) -> Reach {
        if self.tilts {
            Reach::Nowhere
        } else {
            Reach::Anywhere
        }
    }

    fn press(&mut self) {
        self.turns += 1.0;
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn hud(&self) -> Hud {
        let done = self.share >= 0.985;
        let hint = match (done, self.tilts) {
            _ if self.flat => Some("Stand the phone up, so that the sand can run.".into()),
            (true, true) => Some("All of it is through. Turn the phone over.".into()),
            (true, false) => Some("All of it is through. Tap to turn it over.".into()),
            _ => None,
        };
        Hud {
            facts: vec![
                (
                    "Time",
                    match self.run {
                        Some(seconds) => format!("{seconds:.0}"),
                        None => "–".into(),
                    },
                ),
                ("Through", format!("{:.0}%", self.share * 100.0)),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        None
    }
}
