//! Renders named states of the interface to PNG files without a display. The glossary in
//! `glossary/` is photographed from them.
//!
//! Every scene runs on GPUI's simulated clock, so the same frame comes out each time. Figures
//! that depend on the machine are replaced with made-up ones.

mod parking;

use std::{
    cell::{Cell, RefCell},
    time::Duration,
};

use bevy::math::{Quat, Vec2, Vec3};
use gpui::{AppContext as _, PlatformInput, ScrollDelta, ScrollEvent, point, px};
use gpui_android_game_physics_lab::{
    camera::Camera,
    feel::{EARTH, Feel},
    games::{
        Wind,
        elevators::{self, View},
        gadgets, race,
    },
    lab::{Lab, Reach, Tool},
    panel, saves,
    scene::{Scene as Setup, Shape},
    settings::{Engine, Paint, Tweaks},
    sim::Sim,
    stats::{Costs, Pace, Process},
    ui,
    update::Updates,
};
use android_updater_kit::{Notes, Reason, State, Update};
use gpui_screenshots::{Driver, Runner, Scene};
use parking::{Leg, Pilot};

type Shot = Scene<(), Lab>;
type Hand<'a, 'b> = &'a mut Driver<'b, Lab>;

/// The size of a phone's screen in points, which the desktop window opens at as well.
const PHONE: Vec2 = Vec2::new(412.0, 892.0);
/// An unfolded phone.
const OPEN: Vec2 = Vec2::new(850.0, 880.0);
/// Low enough to show a whole flat scene in a landscape picture.
const SHORT: Vec2 = Vec2::new(412.0, 560.0);
/// Lower still, for scenes the camera fits to the window.
const LOW: Vec2 = Vec2::new(412.0, 422.0);
/// What the bars above and below the scene take from the window's height.
const BARS: f32 = 122.0;
/// What the bars above it take.
const TOP: f32 = 61.0;
/// One frame at 60 a second.
const FRAME: Duration = Duration::from_nanos(16_666_667);

fn main() -> anyhow::Result<()> {
    Runner::new("screenshots")
        .about("Render states of the physics lab to PNG files")
        .assets(ely_core::Assets)
        .init(ui::init)
        .scenes(setups())
        .scenes(stats())
        .scenes(tweaks())
        .scenes(marks())
        .scenes(updates())
        .scenes(toys())
        .scenes(lifts())
        .scenes(builds())
        .scenes(bridges())
        .scenes(machines())
        .scenes(clips())
        .scenes(toy_clips())
        .scenes(trucks())
        .scenes(races())
        .scenes(crashes())
        .scenes(sides())
        .exit_after_capture(true)
        .run()
}

fn shot(
    name: &str,
    size: Vec2,
    engine: Engine,
    setup: Setup,
    step: impl Fn(Hand) -> anyhow::Result<()> + 'static,
) -> Shot {
    Scene::new(name)
        .size(size.x, size.y)
        .dark()
        .view(move |(), _, cx| {
            let now = cx.background_executor().now();
            cx.new(|_| Lab::new(engine, setup, Tweaks::default(), now))
        })
        .step(move |driver, ()| step(driver))
}

/// Runs a toy for `seconds` while the phone feels what `feel` says at each moment.
fn felt(driver: Hand, seconds: f32, feel: impl Fn(&Sim, f32) -> Feel) -> anyhow::Result<()> {
    play(driver, 2)?;
    with(driver, |lab| {
        lab.show_stats = false;
        let dt = 1.0 / lab.tweaks.hertz as f32;
        for k in 0..(seconds / dt) as u32 {
            lab.sim.feel = feel(&lab.sim, k as f32 * dt);
            lab.sim.step(dt, &lab.tweaks);
        }
        lab.sim.bangs.clear();
    })?;
    play(driver, 2)?;
    whole(driver)
}

/// A phone held so that `pull` pulls at what is in it.
fn held(pull: Vec3) -> Feel {
    Feel {
        pull: Some(pull),
        ..Feel::default()
    }
}

/// What pulls when it is held in a hand, halfway between upright and flat.
fn hand() -> Vec3 {
    Vec3::new(0.0, -0.7, -0.7) * EARTH
}

/// Toys, played by a phone that is only pretended.
fn toys() -> Vec<Shot> {
    use Engine::{Rapier2d, Rapier3d};
    vec![
        shot("labyrinth", PHONE, Rapier3d, Setup::Labyrinth, |driver| {
            with(driver, |lab| lab.turn_to(2))?;
            felt(driver, 3.0, |_, t| {
                let lean = if t > 1.0 { 1.6 } else { 0.0 };
                held(hand() + Vec3::new(lean, 0.0, 0.0))
            })
        }),
        shot("dice", PHONE, Rapier3d, Setup::Dice, |driver| {
            felt(driver, 6.0, |_, t| {
                let shake = if (1.0..2.0).contains(&t) { 22.0 } else { 0.0 };
                let way = Vec3::new((t * 31.0).sin(), (t * 23.0).cos(), (t * 27.0).sin());
                held(hand() + way * shake)
            })
        }),
        shot("dice-flick", PHONE, Rapier3d, Setup::Dice, |driver| {
            felt(driver, 4.0, |_, _| held(hand()))?;
            with(driver, |lab| {
                flick(lab, Vec2::new(40.0, -260.0));
                coast(lab, 0.7);
            })?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("fold", PHONE, Rapier3d, Setup::Fold, |driver| {
            felt(driver, 4.3, |_, t| Feel {
                fold: Some(match t {
                    t if (3.0..3.2).contains(&t) || t > 4.0 => 135.0,
                    _ => 180.0,
                }),
                ..held(hand())
            })
        }),
        shot("hourglass", PHONE, Rapier2d, Setup::Hourglass, |driver| {
            felt(driver, 7.0, |_, _| held(Vec3::NEG_Y * EARTH))
        }),
        shot("pinball", PHONE, Rapier2d, Setup::Pinball, |driver| {
            play(driver, 2)?;
            with(driver, |lab| lab.show_stats = false)?;
            for frame in 0..470 {
                with(driver, |lab| flip(lab, frame as f32 / 60.0))?;
                play(driver, 1)?;
            }
            Ok(())
        }),
    ]
}

/// The way through the third maze.
const WAY: [(f32, f32); 16] = [
    (-3.1, 6.0),
    (-0.7, 6.0),
    (1.5, 3.9),
    (1.5, 3.1),
    (0.3, 2.1),
    (-3.2, 2.1),
    (-3.4, 1.3),
    (-2.2, -0.2),
    (-2.2, -2.5),
    (-3.4, -4.1),
    (-3.4, -7.0),
    (1.6, -7.0),
    (1.6, -6.2),
    (0.3, -4.9),
    (0.6, -3.8),
    (3.7, -3.8),
];

/// Tilts the phone so that the ball follows `WAY`.
fn roll(lab: &mut Lab, next: &Cell<usize>) {
    let sim = &mut lab.sim;
    let ball = sim.bodies.len() - 1;
    let (at, speed) = (sim.pose(ball).0.truncate(), sim.velocity(ball).truncate());
    let mut to = Vec2::new(3.7, -7.2);
    while let Some(&(x, y)) = WAY.get(next.get()) {
        to = Vec2::new(x, y);
        if at.distance(to) > 0.45 {
            break;
        }
        next.set(next.get() + 1);
        to = Vec2::new(3.7, -7.2);
    }
    let want = (to - at).clamp_length_max(1.0) * 2.4;
    let lean = ((want - speed) * 3.0).clamp_length_max(3.5);
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, hand().normalize());
    let pull = match sim.clock() < 0.6 {
        true => hand(),
        false => turn * lean.extend(-EARTH).normalize() * EARTH,
    };
    sim.feel = held(pull);
}

/// Launches the ball and flips it back up when it comes near a flipper.
fn flip(lab: &mut Lab, t: f32) {
    let ball = lab.sim.bodies.len() - 1;
    let (at, speed) = (lab.sim.pose(ball).0, lab.sim.velocity(ball));
    if t > 0.8 && speed.length() < 0.01 {
        lab.press(Vec2::new(300.0, 500.0));
        lab.release();
    }
    let low = lab.sim.pose(ball - 1).0.y;
    let near = at.y < low + 0.8 && speed.y < 8.0 && at.x.abs() < 1.9;
    let thumb = Vec2::new(206.0 + 100.0 * at.x.signum(), 600.0);
    lab.sim.feel = Feel {
        fingers: Some(if near { vec![thumb] } else { Vec::new() }),
        ..held(hand())
    };
}

/// Lets the building of Elevators go on for `seconds` of the screen, `pace` steps up from real
/// time, and then shows it at twice that.
fn pass(lab: &mut Lab, pace: f32, seconds: f32) {
    lab.sim.turn(elevators::PACE, pace);
    for _ in 0..(seconds * lab.tweaks.hertz as f32) as u32 {
        lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
    }
    lab.sim.turn(elevators::PACE, 1.0);
    lab.sim.bangs.clear();
}

/// The building at some hour, looked at in some way.
fn building(hour: f32, view: View) -> impl Fn(Hand) -> anyhow::Result<()> {
    move |driver| {
        play(driver, 2)?;
        with(driver, |lab| {
            lab.show_stats = false;
            lab.sim.turn(elevators::CLOCK, hour);
        })?;
        play(driver, 2)?;
        with(driver, |lab| {
            pass(lab, 4.0, 2.0);
            lab.sim.turn(elevators::VIEW, view as usize as f32);
        })?;
        play(driver, 90)?;
        whole(driver)
    }
}

/// A shift of Elevators after `minutes`, with these settings.
fn shift(level: isize, set: &[(usize, f32)], minutes: f32) -> impl Fn(Hand) -> anyhow::Result<()> {
    move |driver| {
        with(driver, |lab| {
            lab.show_stats = false;
            lab.turn_to(level);
        })?;
        play(driver, 2)?;
        with(driver, |lab| {
            for &(dial, value) in set {
                lab.sim.turn(dial, value);
            }
        })?;
        play(driver, 2)?;
        with(driver, |lab| {
            lab.sim.strike(elevators::SHIFT);
            pass(lab, 4.0, minutes);
        })?;
        play(driver, 40)
    }
}

/// Settings that win the office morning.
const BETTER: [(usize, f32); 5] = [
    (elevators::RULE, 4.0),
    (elevators::PARKING, 1.0),
    (elevators::DWELL, 1.0),
    (elevators::JERK, 1.2),
    (elevators::PLACES, 18.0),
];

/// Elevators, by the time of day, the view and how a shift goes.
fn lifts() -> Vec<Shot> {
    use Engine::Rapier3d;
    let lift = |name: &str, size: Vec2, step: fn(Hand) -> anyhow::Result<()>| {
        shot(name, size, Rapier3d, Setup::Elevators, step)
    };
    vec![
        lift("lifts-noon", PHONE, |driver| {
            building(12.25, View::Building)(driver)
        }),
        lift("lifts-dusk", PHONE, |driver| {
            building(18.75, View::Building)(driver)
        }),
        lift("lifts-night", PHONE, |driver| {
            building(21.5, View::Building)(driver)
        }),
        lift("lifts-machine", PHONE, |driver| {
            building(9.0, View::Machine)(driver)
        }),
        lift("lifts-brief", PHONE, |driver| {
            with(driver, |lab| lab.turn_to(2))?;
            plain(0)(driver)
        }),
        lift("lifts-rush", PHONE, |driver| {
            shift(2, &[], 22.0)(driver)?;
            with(driver, |lab| {
                lab.sim.turn(elevators::VIEW, View::Lobby as usize as f32);
            })?;
            play(driver, 90)?;
            whole(driver)
        }),
        lift("lifts-inside", PHONE, |driver| {
            shift(2, &[], 18.0)(driver)?;
            // Until a full car is on its way.
            for _ in 0..60 * 60 {
                play(driver, 1)?;
                let full = driver.read_view(|lab, _| {
                    let tower = lab.sim.game.as_ref().and_then(|game| game.tower())?;
                    tower
                        .house
                        .lifts
                        .iter()
                        .position(|car| car.riders.len() > 5 && car.motion.speed > 1.0)
                })?;
                if let Some(car) = full {
                    with(driver, |lab| {
                        lab.sim.turn(elevators::CAR, car as f32);
                        lab.sim.turn(elevators::VIEW, View::Inside as usize as f32);
                    })?;
                    break;
                }
            }
            play(driver, 20)?;
            whole(driver)
        }),
        lift("lifts-panel", PHONE, |driver| {
            building(9.0, View::Building)(driver)?;
            with(driver, |lab| lab.sim.strike(elevators::OPEN))?;
            play(driver, 60)?;
            whole(driver)
        }),
        lift("lifts-report", OPEN, |driver| {
            building(5.0, View::Building)(driver)?;
            with(driver, |lab| {
                pass(lab, 5.0, 170.0);
                lab.sim.strike(elevators::OPEN);
                lab.sim.turn(panel::TAB, 6.0);
            })?;
            play(driver, 60)?;
            whole(driver)
        }),
        lift("lifts-open", OPEN, |driver| {
            building(13.0, View::Building)(driver)?;
            with(driver, |lab| {
                lab.sim.turn(elevators::CAR, 0.0);
                lab.sim.strike(elevators::OPEN);
            })?;
            play(driver, 60)?;
            whole(driver)
        }),
        lift("lifts-won", PHONE, |driver| {
            shift(2, &BETTER, 46.0)(driver)?;
            whole(driver)
        }),
        lift("lifts-lost", PHONE, |driver| {
            shift(2, &[], 46.0)(driver)?;
            whole(driver)
        }),
    ]
}

/// Clips of the toys.
fn toy_clips() -> Vec<Shot> {
    use Engine::{Rapier2d, Rapier3d};
    vec![
        shot("rolling", PHONE, Rapier3d, Setup::Labyrinth, |driver| {
            with(driver, |lab| lab.turn_to(2))?;
            plain(0)(driver)?;
            let next = Cell::new(0);
            film(driver, "rolling", 21.0, |lab, _| roll(lab, &next))
        }),
        shot("shaking", PHONE, Rapier3d, Setup::Dice, |driver| {
            felt(driver, 5.0, |_, _| held(hand()))?;
            film(driver, "shaking", 9.0, |lab, t| {
                let hard = (0.6..1.5).contains(&t);
                let way = Vec3::new((t * 31.0).sin(), (t * 23.0).cos(), (t * 27.0).sin());
                // A shake at first, and later a flick toward the player.
                let shove = match t - 5.0 {
                    _ if hard => way * 24.0,
                    t if (0.0..0.12).contains(&t) => hand().normalize() * 45.0,
                    t if (0.12..0.22).contains(&t) => hand().normalize() * -45.0,
                    _ => Vec3::ZERO,
                };
                lab.sim.feel = held(hand() + shove);
            })
        }),
        shot("folding", PHONE, Rapier3d, Setup::Fold, |driver| {
            plain(0)(driver)?;
            film(driver, "folding", 10.0, |lab, t| {
                let beat = (t - 0.8).max(0.0) % 1.5;
                let up = (beat / 0.2).min((0.45 - beat) / 0.25).max(0.0);
                lab.sim.feel = Feel {
                    fold: Some(180.0 - up * 50.0),
                    ..held(hand())
                };
            })
        }),
        shot("sand", PHONE, Rapier2d, Setup::Hourglass, |driver| {
            plain(0)(driver)?;
            film(driver, "sand", 16.0, |lab, t| {
                // Turned over after half of it, in most of a second.
                let turn = ((t - 9.0) / 0.8).clamp(0.0, 1.0) * std::f32::consts::PI;
                lab.sim.feel = held(Vec3::new(turn.sin(), -turn.cos(), 0.0) * EARTH);
            })
        }),
        shot("flipping", PHONE, Rapier2d, Setup::Pinball, |driver| {
            plain(0)(driver)?;
            film(driver, "flipping", 16.0, flip)
        }),
        shot("lifting", PHONE, Rapier3d, Setup::Elevators, |driver| {
            building(18.25, View::Building)(driver)?;
            let step = Cell::new(0);
            film(driver, "lifting", 20.0, |lab, t| {
                // The sun sets, and then the clip follows a car and rides in it.
                let turn = |lab: &mut Lab, at: u32, dial: usize, value: f32| {
                    if step.get() == at {
                        step.set(at + 1);
                        lab.sim.turn(dial, value);
                    }
                };
                if t >= 9.8 && step.get() == 3 {
                    lab.sim.strike(elevators::SEND + 9);
                }
                match t {
                    t if t < 9.0 => turn(lab, 0, elevators::PACE, 5.0),
                    t if t < 9.4 => turn(lab, 1, elevators::PACE, 1.0),
                    t if t < 9.8 => turn(lab, 2, elevators::CAR, 0.0),
                    t if t < 13.5 => turn(lab, 3, elevators::VIEW, View::Car as usize as f32),
                    _ => turn(lab, 4, elevators::VIEW, View::Inside as usize as f32),
                }
            })
        }),
    ]
}

/// The phone unfolded.
const WIDE: Vec2 = Vec2::new(850.0, 880.0);

/// Drives the truck of a level for `seconds`, or until only `left` of its legs are left.
fn drive(
    driver: Hand,
    window: Vec2,
    level: isize,
    pilot: &mut Pilot,
    (seconds, left): (f32, usize),
) -> anyhow::Result<()> {
    let area = window - Vec2::Y * BARS;
    with(driver, |lab| {
        lab.show_stats = false;
        lab.turn_to(level);
        for _ in 0..(seconds * 60.0) as u32 {
            if pilot.left() <= left {
                break;
            }
            let fingers = pilot.fingers(&lab.sim, area, 1.0 / 60.0);
            if let Some(game) = &mut lab.sim.game {
                game.fingers(&fingers, area);
            }
            lab.sim.step(1.0 / 60.0, &lab.tweaks);
            // Where they stay for the picture.
            let down = fingers.into_iter().map(|at| at + Vec2::Y * TOP);
            lab.sim.feel.fingers = Some(down.collect());
        }
        lab.sim.bangs.clear();
    })?;
    play(driver, 3)?;
    whole(driver)
}

/// Truck parking, driven by script.
fn trucks() -> Vec<Shot> {
    let still = |name: &str, size, level, legs: fn() -> Vec<Leg>, until| {
        shot(
            name,
            size,
            Engine::Rapier3d,
            Setup::Parking,
            move |driver| drive(driver, size, level, &mut Pilot::new(legs()), until),
        )
    };
    let view = |name: &str, times: usize| {
        shot(
            name,
            PHONE,
            Engine::Rapier3d,
            Setup::Parking,
            move |driver| {
                let mut pilot = Pilot::new(parking::docking());
                drive(driver, PHONE, 4, &mut pilot, (28.0, 0))?;
                for _ in 0..times {
                    with(driver, |lab| {
                        let spot = lab.sim.game.as_ref().and_then(|game| game.cab());
                        if let Some(cab) = spot {
                            lab.press(cab.places.view.middle());
                            lab.release();
                        }
                    })?;
                    play(driver, 2)?;
                }
                whole(driver)
            },
        )
    };
    vec![
        still("parking", PHONE, 0, parking::docking, (0.0, 0)),
        still("parking-dock", PHONE, 4, parking::docking, (28.0, 0)),
        still("parking-won", PHONE, 4, parking::docking, (90.0, 0)),
        still("parking-far", PHONE, 8, parking::docking, (0.0, 0)),
        still("parking-lost", PHONE, 0, parking::crash, (60.0, 0)),
        still("parking-wide", WIDE, 4, parking::docking, (28.0, 0)),
        still("parking-night", PHONE, 7, parking::resting, (34.0, 0)),
        still("parking-curb", WIDE, 6, parking::curb, (26.0, 0)),
        view("parking-above", 1),
        view("parking-tail", 2),
        view("parking-side", 3),
        // The eye as low and as far out as it goes, where shadows once were missing.
        shot(
            "parking-low",
            OPEN,
            Engine::Rapier3d,
            Setup::Parking,
            |driver| {
                drive(
                    driver,
                    OPEN,
                    4,
                    &mut Pilot::new(parking::docking()),
                    (28.0, 0),
                )?;
                with(driver, |lab| {
                    lab.press(Vec2::new(200.0, 300.0));
                    lab.drag(Vec2::new(200.0, 220.0));
                    lab.release();
                    lab.tweaks.zoom = 0.6;
                })?;
                play(driver, 60)?;
                whole(driver)
            },
        ),
        shot(
            "docking",
            PHONE,
            Engine::Rapier3d,
            Setup::Parking,
            |driver| {
                let pilot = RefCell::new(Pilot::new(parking::docking()));
                // From where the trailer comes round.
                drive(driver, PHONE, 4, &mut pilot.borrow_mut(), (24.0, 0))?;
                let last = Cell::new(0.0);
                film(driver, "docking", 24.0, move |lab, t| {
                    let area = PHONE - Vec2::Y * BARS;
                    let fingers = pilot
                        .borrow_mut()
                        .fingers(&lab.sim, area, t - last.replace(t));
                    let fingers = fingers.into_iter().map(|at| at + Vec2::Y * TOP).collect();
                    lab.sim.feel.fingers = Some(fingers);
                })
            },
        ),
    ]
}

/// Where a place in a game with an eye of its own is on the screen.
fn pin(lab: &Lab, at: Vec3) -> Vec2 {
    let tall = Vec2::new(PHONE.x, PHONE.y - BARS);
    let sight = lab.sim.game.as_ref().and_then(|game| game.sight());
    let camera = Camera::free(tall, sight.expect("it has one"), 1.0);
    camera.project(at).expect("it is in sight")
}

/// Drags the part in place `slot` of `count` on a machine's shelf to a hole of the board, whose
/// depth is in `to` as well. A part hangs a little above the finger.
fn carry(lab: &mut Lab, slot: usize, count: usize, to: Vec3, share: f32) {
    let wide = (8.7 / count as f32).min(2.2);
    let x = (slot as f32 - (count - 1) as f32 / 2.0) * wide;
    let from = pin(lab, Vec3::new(x, -1.35, 0.0));
    let to = pin(lab, to) + Vec2::new(0.0, 58.0);
    // Away from the shelf first, so that the part is up already.
    hold(lab, from, from - Vec2::Y * 60.0 * share.min(0.5) * 2.0);
    lab.drag(from.lerp(to, share));
}

/// The machine game: level `level` with `parts` of its answer in place.
fn machine(driver: Hand, level: usize, parts: usize) -> anyhow::Result<()> {
    gadgets::plan(level, &gadgets::answer(level)[..parts]);
    with(driver, |lab| lab.turn_to(level as isize))?;
    plain(0)(driver)
}

/// Taps "Run" and lets the machine go for `seconds`.
fn started(driver: Hand, seconds: f32) -> anyhow::Result<()> {
    with(driver, |lab| lab.sim.strike(0))?;
    play(driver, 1)?;
    plain((seconds * 60.0) as u32)(driver)?;
    with(driver, |lab| lab.sim.bangs.clear())
}

/// The machines of "Chain reaction".
fn machines() -> Vec<Shot> {
    let machine_shot = |name: &str, step: fn(Hand) -> anyhow::Result<()>| {
        shot(name, PHONE, Engine::Rapier3d, Setup::Gadgets, step)
    };
    vec![
        machine_shot("chain", |driver| machine(driver, 17, 0)),
        machine_shot("chain-first", |driver| machine(driver, 0, 0)),
        machine_shot("chain-part", |driver| {
            machine(driver, 13, 1)?;
            with(driver, |lab| {
                carry(lab, 1, 4, Vec3::new(1.0, 4.2, 0.0), 1.0);
            })?;
            play(driver, 2)?;
            whole(driver)
        }),
        machine_shot("chain-chosen", |driver| {
            machine(driver, 15, 3)?;
            with(driver, |lab| {
                lab.press(pin(lab, Vec3::new(1.0, 1.9, 1.6)));
                lab.release();
            })?;
            play(driver, 2)?;
            whole(driver)
        }),
        machine_shot("chain-running", |driver| {
            machine(driver, 16, 4)?;
            started(driver, 5.3)
        }),
        machine_shot("chain-stuck", |driver| {
            machine(driver, 11, 1)?;
            started(driver, 8.0)
        }),
        machine_shot("chain-hint", |driver| {
            machine(driver, 11, 1)?;
            for _ in 0..2 {
                started(driver, 1.0)?;
                with(driver, |lab| lab.sim.strike(0))?;
                play(driver, 1)?;
            }
            with(driver, |lab| lab.sim.strike(3))?;
            play(driver, 2)?;
            whole(driver)
        }),
        machine_shot("chain-won", |driver| {
            machine(driver, 13, 2)?;
            with(driver, |lab| {
                carry(lab, 2, 4, Vec3::new(1.5, 0.3, 0.0), 1.0);
                lab.release();
            })?;
            started(driver, 5.5)
        }),
        shot(
            "chain-unfolded",
            Vec2::new(850.0, 880.0),
            Engine::Rapier3d,
            Setup::Gadgets,
            |driver| machine(driver, 17, 3),
        ),
        machine_shot("reaction", |driver| {
            machine(driver, 17, 4)?;
            let taps = Cell::new(0);
            film(driver, "reaction", 11.0, |lab, t| match t {
                t if t < 0.6 => {}
                t if t < 1.9 => {
                    let share = ((t - 0.6) / 0.9).min(1.0);
                    let share = share * share * (3.0 - 2.0 * share);
                    carry(lab, 4, 7, Vec3::new(2.5, 1.0, 0.0), share);
                }
                t if t < 2.6 => lab.release(),
                // The belt has to run the other way, towards the basket.
                _ if taps.get() == 0 => {
                    taps.set(1);
                    lab.sim.strike(4);
                }
                t if t > 3.4 && taps.get() == 1 => {
                    taps.set(2);
                    lab.sim.strike(0);
                }
                _ => {}
            })
        }),
    ]
}

/// Lets the scene run for `frames` frames.
fn play(driver: Hand, frames: u32) -> anyhow::Result<()> {
    for _ in 0..frames {
        driver.advance(FRAME);
        driver.refresh()?;
    }
    Ok(())
}

fn with(driver: Hand, change: impl FnOnce(&mut Lab)) -> anyhow::Result<()> {
    driver.update_view(|lab, _, cx| {
        change(lab);
        cx.notify();
    })
}

/// Hides the stats and moves the scene on by `steps` physics steps. Only the last frames are
/// drawn, because drawing 3D takes far longer than simulating it.
fn plain(steps: u32) -> impl Fn(Hand) -> anyhow::Result<()> {
    move |driver| {
        with(driver, |lab| {
            lab.show_stats = false;
            for _ in 0..steps {
                lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
            }
        })?;
        play(driver, 4)?;
        whole(driver)
    }
}

/// Flicks a finger `by` points across the middle of the scene in a tenth of a second.
fn flick(lab: &mut Lab, by: Vec2) {
    let from = lab.area() / 2.0 - by / 2.0;
    lab.press(from);
    for part in 1..=6 {
        coast(lab, 1.0 / 60.0);
        lab.drag(from + by * part as f32 / 6.0);
    }
    lab.release();
}

/// Lets the scene go on for so many seconds.
fn coast(lab: &mut Lab, seconds: f32) {
    let dt = 1.0 / lab.tweaks.hertz as f32;
    for _ in 0..(seconds / dt).round() as u32 {
        lab.sim.step(dt, &lab.tweaks);
    }
}

/// Pulls back from what a game plays by `by` points, and holds.
fn aim(driver: Hand, by: Vec2) -> anyhow::Result<()> {
    with(driver, |lab| {
        let ball = lab.handle().unwrap_or(Vec2::new(PHONE.x / 2.0, 420.0));
        lab.press(ball);
        lab.drag(ball + by);
    })?;
    play(driver, 2)?;
    whole(driver)
}

/// Flies in space for `seconds`, toward one rock after another, and keeps the finger down.
fn voyage(driver: Hand, seconds: f32) -> anyhow::Result<()> {
    play(driver, 3)?;
    with(driver, |lab| {
        lab.show_stats = false;
        lab.press(lab.stick().0);
        for _ in 0..(seconds * lab.tweaks.hertz as f32) as u32 {
            lab.drag(lab.push(chase(&lab.sim)));
            lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
        }
        lab.sim.bangs.clear();
    })
}

/// Where to push the stick in space: at the nearest rock, or away if that is too near.
fn chase(sim: &Sim) -> Vec2 {
    let ship = sim.bodies.iter().position(|body| body.level);
    let Some(ship) = ship else { return Vec2::ZERO };
    let (at, speed) = (sim.pose(ship).0, sim.velocity(ship));
    let rocks = (0..sim.bodies.len()).filter(|&k| matches!(sim.bodies[k].shape, Shape::Rock(..)));
    let near = rocks
        .map(|k| (sim.pose(k).0, sim.velocity(k)))
        .filter(|(rock, _)| rock.x.abs() < 10.0 && rock.y.abs() < 17.0)
        .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
    let Some((rock, drift)) = near else {
        return Vec2::ZERO;
    };
    let far = rock.distance(at);
    let to = rock + (drift - speed * 0.4) * far / 21.0 - at;
    let push = match far {
        far if far < 3.6 => -0.9,
        far if far < 7.0 => 0.2,
        _ => 0.6,
    };
    Vec2::new(to.x, -to.y).normalize_or_zero() * push
}

/// Flies among rocks until gold is on its way to a planet ahead and there is more to find.
/// Keeps the finger down.
fn flight(driver: Hand) -> anyhow::Result<()> {
    play(driver, 3)?;
    with(driver, |lab| {
        lab.show_stats = false;
        lab.press(lab.stick().0);
        for _ in 0..60 * lab.tweaks.hertz {
            lab.drag(lab.push(hunt(&lab.sim)));
            lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
            let Some(game) = &lab.sim.game else { break };
            let (signs, sight) = (game.signs(), game.sight());
            if let ([.., planet], Some(sight)) = (&signs[..], sight)
                && signs.len() == 4
                && (sight.turn * Vec3::NEG_Z).angle_between(planet.at - sight.at) < 0.25
                && (15.0..32.0).contains(&planet.at.distance(sight.at))
            {
                break;
            }
        }
        lab.sim.bangs.clear();
    })
}

/// Where to push the stick in Flight: at the nearest thing the game points out last, which is
/// the one that pays most, and away from a rock that is too near.
fn hunt(sim: &Sim) -> Vec2 {
    let ship = (0..sim.bodies.len())
        .find(|&k| !sim.bodies[k].fixed && matches!(sim.bodies[k].shape, Shape::Cuboid(_)));
    let (Some(ship), Some(game)) = (ship, &sim.game) else {
        return Vec2::ZERO;
    };
    let (at, turn) = sim.pose(ship);
    // To the right, ahead and up, as the pilot sees it.
    let way = |to: Vec3| turn.inverse() * (to - at);
    let signs = game.signs();
    let close = signs.first().map(|sign| way(sign.at));
    if let Some(rock) = close.filter(|rock| rock.length() < 8.0 && rock.y > 0.0) {
        return Vec2::new(-rock.x, rock.z).normalize_or(Vec2::X);
    }
    let Some(goal) = signs.last().map(|sign| way(sign.at)) else {
        return Vec2::ZERO;
    };
    let side = Vec2::new(goal.x, -goal.z);
    if goal.y < 0.0 {
        Vec2::X * side.x.signum()
    } else {
        (side / goal.y * 2.5).clamp_length_max(1.0)
    }
}

/// Stacks `count` blocks, each let go close to the middle.
fn stack(driver: Hand, count: u32) -> anyhow::Result<()> {
    with(driver, |lab| {
        let mut last = f32::NAN;
        let mut dropped = 0;
        for _ in 0..count * 600 {
            lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
            let Some([hook, _]) = lab.sim.ropes().first().copied() else {
                last = f32::NAN;
                continue;
            };
            let off = hook.x + hook.z - 0.25 * (dropped as f32 * 2.0).sin();
            if off * last < 0.0 && dropped < count {
                dropped += 1;
                if let Some(game) = &mut lab.sim.game {
                    game.press();
                }
            }
            if dropped == count && !off.is_nan() && off > 1.0 {
                break;
            }
            last = off;
        }
    })
}

/// Circle the parked truck to see the front with both bumpers in frame.
fn parked(driver: Hand) -> anyhow::Result<()> {
    plain(100)(driver)?;
    with(driver, |lab| {
        lab.tweaks.zoom = 1.65;
        lab.press(Vec2::new(356.0, 85.0));
        lab.drag(Vec2::new(62.0, 30.0));
        lab.release();
    })?;
    play(driver, 60)?;
    whole(driver)
}

/// Drives a car or a walker for `steps` steps, told `to` as an engine takes it.
fn driven(driver: Hand, steps: u32, to: impl Fn(u32) -> Vec3) -> anyhow::Result<()> {
    with(driver, |lab| {
        for k in 0..steps {
            lab.sim.steer(to(k));
            lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
        }
    })?;
    // Long enough for the eye to catch up.
    play(driver, 60)?;
    plain(0)(driver)
}

/// Draws the same moment again until nothing of a 3D scene is missing.
fn whole(driver: Hand) -> anyhow::Result<()> {
    for _ in 0..1000 {
        if driver.read_view(|lab, _| lab.complete())? {
            driver.refresh()?;
            // An empty 3D frame is black, which the backdrop is not.
            let handle = driver.handle();
            let picture = driver.cx().capture_screenshot(handle)?;
            if picture.get_pixel(8, 240).0 != [0, 0, 0, 255] {
                return Ok(());
            }
        }
        driver.sleep(Duration::from_millis(10));
        driver.refresh()?;
    }
    anyhow::bail!("the 3D scene stayed empty")
}

/// Runs with the uneven frames of a real device, then shows made-up figures.
fn measured(driver: Hand, frames: u32) -> anyhow::Result<()> {
    for k in 0..frames {
        let late = match k {
            k if k % 397 == 211 => 2.4,
            k if k % 131 == 97 => 1.5,
            _ => 1.0,
        };
        driver.advance(FRAME.mul_f32(late));
        driver.refresh()?;
    }
    whole(driver)?;
    with(driver, |lab| {
        lab.stats.pace = Pace {
            fps: 59.5,
            median: 16.7,
            p95: 19.0,
            p99: 24.8,
        };
        lab.stats.costs = Costs {
            physics: 0.42,
            steps: 1.0,
            stage: 4.8,
            copy: 1.9,
            paint: 0.31,
        };
        lab.stats.process = Process {
            memory: 208 << 20,
            threads: 26,
            cpu: 0.09,
            gpu: Some(0.31),
            work: 5.2,
        };
    })
}

/// Turns the wheel over the tweak panel.
fn scroll(driver: Hand, by: f32) -> anyhow::Result<()> {
    let handle = driver.handle();
    driver.cx().update(|cx| {
        handle.update(cx, |_, window, cx| {
            let event = ScrollEvent {
                position: point(px(60.0), px(650.0)),
                delta: ScrollDelta::Pixels(point(px(0.0), px(-by))),
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::Scroll(event), cx);
        })
    })?;
    driver.refresh()
}

/// Each engine's scenes, settled.
fn setups() -> Vec<Shot> {
    use Engine::{Avian3d, Box2d, Box3d, Rapier2d, Rapier3d};
    vec![
        shot("pile", PHONE, Rapier2d, Setup::Pile, plain(420)),
        shot("pyramid", SHORT, Rapier2d, Setup::Pyramid, plain(60)),
        shot("galton", PHONE, Rapier2d, Setup::Galton, plain(560)),
        shot("chains", SHORT, Rapier2d, Setup::Chains, plain(45)),
        shot("ragdolls", SHORT, Rapier2d, Setup::Ragdolls, plain(80)),
        shot("jelly", SHORT, Rapier2d, Setup::Jelly, plain(240)),
        shot("heap", LOW, Rapier3d, Setup::Heap, plain(240)),
        shot("wrecking", LOW, Rapier3d, Setup::Wrecking, plain(100)),
        shot("dominoes", LOW, Rapier3d, Setup::Dominoes, plain(300)),
        shot("bridge", LOW, Rapier3d, Setup::Bridge, plain(400)),
        shot("cloth", LOW, Rapier3d, Setup::Cloth, |driver| {
            with(driver, |lab| {
                lab.tweak(Reach::World, |tweaks| tweaks.wind = 5.0);
            })?;
            plain(50)(driver)
        }),
        shot("tank", SHORT, Box2d, Setup::Tank, plain(500)),
        shot("breeze", SHORT, Box2d, Setup::Breeze, plain(110)),
        shot("truck", PHONE, Rapier3d, Setup::Car, parked),
        shot("car", LOW, Rapier3d, Setup::Car, |driver| {
            driven(driver, 70, |_| Vec3::Z)
        }),
        shot("walker", LOW, Rapier3d, Setup::Walker, |driver| {
            driven(driver, 100, |_| Vec3::NEG_Z)
        }),
        shot("arm", LOW, Rapier3d, Setup::Arm, plain(330)),
        shot("pool", LOW, Box3d, Setup::Pool, plain(600)),
        shot("flags", LOW, Box3d, Setup::Flags, plain(110)),
        shot("pulleys", LOW, Avian3d, Setup::Pulleys, plain(60)),
        shot("siege", PHONE, Rapier3d, Setup::Siege, |driver| {
            plain(60)(driver)?;
            aim(driver, Vec2::new(18.0, 95.0))
        }),
        shot("golf", PHONE, Rapier3d, Setup::Golf, |driver| {
            with(driver, |lab| lab.turn_to(3))?;
            plain(40)(driver)?;
            aim(driver, Vec2::new(-14.0, 120.0))
        }),
        shot("tower", PHONE, Rapier3d, Setup::Tower, |driver| {
            stack(driver, 9)?;
            plain(110)(driver)
        }),
        shot("space", PHONE, Rapier3d, Setup::Space, |driver| {
            voyage(driver, 14.0)?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("flight", PHONE, Rapier3d, Setup::Flight, |driver| {
            flight(driver)?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("space-over", PHONE, Rapier3d, Setup::Space, |driver| {
            // A ship that keeps ramming rocks does not last.
            play(driver, 3)?;
            with(driver, |lab| {
                lab.show_stats = false;
                for _ in 0..60 * 600 {
                    let by = chase(&lab.sim);
                    if let Some(game) = &mut lab.sim.game {
                        if game.verdict().is_some() {
                            break;
                        }
                        game.aim(by.normalize_or_zero(), 0.0);
                    }
                    lab.sim.step(1.0 / lab.tweaks.hertz as f32, &lab.tweaks);
                }
                lab.sim.bangs.clear();
            })?;
            play(driver, 3)?;
            whole(driver)
        }),
        shot("won", PHONE, Rapier3d, Setup::Siege, |driver| {
            plain(60)(driver)?;
            aim(driver, Vec2::new(0.0, 20.0))?;
            with(driver, Lab::release)?;
            plain(300)(driver)
        }),
        shot("stick", PHONE, Box3d, Setup::Car, |driver| {
            // Catch the truck breaking through the wall while the stick is still clear.
            driven(driver, 103, |_| Vec3::Z)?;
            with(driver, |lab| {
                lab.press(lab.stick().0);
                lab.drag(lab.push(Vec2::new(0.4, -0.8)));
            })?;
            play(driver, 2)
        }),
        shot("record", PHONE, Box3d, Setup::Wrecking, plain(60)),
        shot("recording", PHONE, Box3d, Setup::Wrecking, |driver| {
            with(driver, |lab| lab.sim.record())?;
            plain(150)(driver)
        }),
        shot("replay", PHONE, Box3d, Setup::Wrecking, |driver| {
            with(driver, |lab| lab.sim.record())?;
            plain(150)(driver)?;
            with(driver, |lab| {
                lab.sim.rewind(1.0 / lab.tweaks.hertz as f32);
                lab.sim.scrub(0.45);
            })?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("solid", PHONE, Box3d, Setup::Wrecking, plain(80)),
        // The notice lasts for two frames, so this one takes no step.
        Scene::new("starting")
            .size(PHONE.x, PHONE.y)
            .dark()
            .view(|(), _, cx| {
                let now = cx.background_executor().now();
                cx.new(|_| {
                    let mut lab = Lab::new(Rapier3d, Setup::Heap, Tweaks::default(), now);
                    lab.show_stats = false;
                    lab
                })
            }),
        shot("paused", PHONE, Rapier2d, Setup::Pile, |driver| {
            plain(420)(driver)?;
            with(driver, |lab| lab.paused = true)
        }),
        shot("tooltip", PHONE, Rapier2d, Setup::Pile, |driver| {
            plain(420)(driver)?;
            driver.hover(284.0, 862.0)?;
            driver.advance(Duration::from_secs(1));
            driver.settle()?;
            // It fades in by the real clock.
            driver.sleep(Duration::from_millis(600));
            driver.settle()
        }),
    ]
}

/// What stands in a building game, a line for each part: its kind, what it is made of, how it is
/// set down, how it is turned, and its lowest corner in steps of the grid.
const TOWER: &str = "\
Post Stone 0 0 -1 0 -1
Post Stone 0 0 -1 8 -1
";
const TABLE: &str = "\
Post Wood 0 0 -4 0 -4
Post Wood 0 0 2 0 -4
Post Wood 0 0 -4 0 2
Post Wood 0 0 2 0 2
Wall Wood 1 0 -4 8 -4
";

const POSTS: &str = "\
Post Wood 0 0 -4 0 -4
Post Wood 0 0 2 0 -4
Post Wood 0 0 -4 0 2
Post Wood 0 0 2 0 2
";

const ROOF: &str = "\
Figure Wood 0 0 -1 0 -1
Post Wood 0 0 -4 0 -1
Post Wood 0 0 2 0 -1
Wall Wood 1 0 -4 8 -4
";
const SHELTER: &str = "\
Block Stone 0 0 -2 0 -2
Block Stone 0 0 -2 4 -2
Block Stone 0 0 -2 8 -2
Post Wood 0 0 -1 12 -2
Figure Wood 0 0 -1 12 0
";
const SHIELD: &str = "\
Globe Wood 0 0 -1 0 -1
Block Stone 0 0 -4 0 -8
Block Stone 0 0 0 0 -8
Block Stone 0 0 -2 4 -8
";
const SLIM: &str = "\
Post Stone 0 0 -2 0 -2
Post Stone 0 0 -2 8 -2
Post Stone 0 0 -2 16 -2
";
const HALT: &str = "\
Figure Wood 0 0 -1 0 -1
Block Stone 0 0 -4 0 -6
Block Stone 0 0 0 0 -6
Block Stone 0 0 -2 4 -6
";
const DAM: &str = "\
Globe Wood 0 0 -1 0 -1
Block Stone 0 0 -4 0 -6
Block Stone 0 0 0 0 -6
Block Stone 0 0 -2 4 -6
";
const PILLAR: &str = "\
Block Stone 0 0 -2 0 -2
Block Stone 0 0 -2 4 -2
Block Stone 0 0 -2 8 -2
Block Stone 0 0 -2 12 -2
";
const BUNKER: &str = "\
Block Stone 0 0 -2 0 2
Globe Wood 0 0 -1 4 3
Block Stone 0 0 -4 0 -8
Block Stone 0 0 0 0 -8
Block Stone 0 0 -4 4 -8
Block Stone 0 0 0 4 -8
Post Wood 0 0 -4 0 0
Post Wood 0 0 2 0 0
Post Wood 0 0 -4 0 6
Post Wood 0 0 2 0 6
Wall Wood 1 0 -4 8 0
Wall Wood 1 0 -4 9 0
";

/// Taps a button of a game, if it is there and of any use.
fn strike(lab: &mut Lab, label: &str) {
    let keys = lab.sim.game.as_ref().map(|game| game.keys());
    let mut keys = keys.unwrap_or_default().into_iter().flatten();
    if let Some(key) = keys.find(|key| key.label == label && key.live) {
        lab.sim.strike(key.id);
    }
}

/// The scene that holds a build and lets it loose.
fn workshop(name: &str, size: Vec2, step: impl Fn(Hand) -> anyhow::Result<()> + 'static) -> Shot {
    shot(name, size, Engine::Rapier3d, Setup::Workshop, step)
}

/// Starts from one of the builds that come with the app.
fn ready(driver: Hand, label: &'static str) -> anyhow::Result<()> {
    plain(0)(driver)?;
    with(driver, |lab| {
        strike(lab, "Builds");
        strike(lab, label);
    })?;
    play(driver, 40)
}

/// Opens a level of the building game with a plan in place.
fn planned(level: isize, plan: &'static str) -> impl Fn(Hand) -> anyhow::Result<()> {
    move |driver| {
        saves::keep(&format!("construction-{level}"), plan.into());
        plain(0)(driver)?;
        with(driver, |lab| {
            lab.reset();
            lab.turn_to(level);
        })?;
        play(driver, 40)
    }
}

/// Lets the plan loose for `frames`.
fn tested(level: isize, plan: &'static str, frames: u32) -> impl Fn(Hand) -> anyhow::Result<()> {
    move |driver| {
        planned(level, plan)(driver)?;
        with(driver, |lab| strike(lab, "Test"))?;
        play(driver, frames)
    }
}

/// Moves the chosen part to where its middle is at `to`, with the finger a little below it, as a
/// player does. Leaves the finger down.
fn haul(driver: Hand, part: usize, to: Vec3) -> anyhow::Result<()> {
    let [from, to] = driver.read_view(|lab, _| {
        let body = lab.sim.bodies.len() - part;
        [lab.sim.pose(body).0, to].map(|at| lab.shown(at).unwrap_or_default())
    })?;
    let to = to + Vec2::Y * 62.0;
    with(driver, |lab| lab.press(from))?;
    for k in 1..=24 {
        with(driver, |lab| lab.drag(from.lerp(to, k as f32 / 24.0)))?;
        play(driver, 1)?;
    }
    play(driver, 12)
}

/// The games in which the player builds.
fn builds() -> Vec<Shot> {
    let shot = |name, size, step: Box<dyn Fn(Hand) -> anyhow::Result<()>>| {
        shot(name, size, Engine::Rapier3d, Setup::Construction, step)
    };
    let mut all = vec![
        shot("build-start", PHONE, Box::new(planned(0, ""))),
        shot("build-tower", PHONE, Box::new(planned(0, TOWER))),
        shot("build-table", PHONE, Box::new(planned(1, TABLE))),
        shot(
            "build-added",
            PHONE,
            Box::new(|driver| {
                planned(1, POSTS)(driver)?;
                with(driver, |lab| strike(lab, "Wall"))?;
                play(driver, 20)?;
                with(driver, |lab| strike(lab, "Tip"))?;
                play(driver, 30)
            }),
        ),
        shot(
            "build-carry",
            PHONE,
            Box::new(|driver| {
                planned(1, POSTS)(driver)?;
                with(driver, |lab| strike(lab, "Wall"))?;
                play(driver, 20)?;
                with(driver, |lab| strike(lab, "Tip"))?;
                play(driver, 30)?;
                haul(driver, 1, Vec3::new(0.0, 2.1, 0.0))
            }),
        ),
        shot("build-load", PHONE, Box::new(tested(1, TABLE, 200))),
        shot("trial-hail", PHONE, Box::new(tested(2, ROOF, 110))),
        shot("trial-storm", PHONE, Box::new(tested(3, SHELTER, 260))),
        shot("trial-cannon", PHONE, Box::new(tested(4, SHIELD, 95))),
        shot("trial-quake", PHONE, Box::new(tested(5, SLIM, 185))),
        shot("trial-ball", PHONE, Box::new(tested(6, HALT, 80))),
        shot("trial-rocks", PHONE, Box::new(tested(7, DAM, 115))),
        shot("trial-pillar", PHONE, Box::new(tested(8, PILLAR, 330))),
        shot("trial-bunker", PHONE, Box::new(tested(9, BUNKER, 330))),
        shot(
            "trial-edit",
            PHONE,
            Box::new(|driver| {
                tested(5, SLIM, 300)(driver)?;
                with(driver, |lab| strike(lab, "Edit"))?;
                play(driver, 40)
            }),
        ),
        shot("build-won", PHONE, Box::new(tested(1, TABLE, 900))),
        shot("build-wide", WIDE, Box::new(planned(1, TABLE))),
    ];
    for (name, label, seconds, keys) in [
        ("shop-car", "Car", 0, &[][..]),
        ("shop-catapult", "Catapult", 0, &[]),
        ("shop-tower", "Tower", 0, &[]),
        ("shop-windmill", "Windmill", 0, &[]),
        ("run-car", "Car", 90, &["Forward"]),
        ("run-catapult", "Catapult", 60, &[]),
        ("run-catapult-2", "Catapult", 14, &["Push"]),
        ("run-tower", "Tower", 8, &["Bang"]),
        ("run-windmill", "Windmill", 90, &[]),
    ] {
        all.push(workshop(name, PHONE, move |driver| {
            ready(driver, label)?;
            if name.starts_with("run") {
                with(driver, |lab| strike(lab, "Run"))?;
                play(driver, 60)?;
                for key in keys {
                    with(driver, |lab| strike(lab, key))?;
                }
                play(driver, seconds)?;
            }
            Ok(())
        }));
    }
    for (name, tab, part) in [
        ("shop-shapes", "Shapes", ""),
        ("shop-moving", "Moving", ""),
        ("shop-chosen", "Moving", "Motor"),
        ("shop-piston", "Moving", "Piston"),
    ] {
        all.push(workshop(name, PHONE, move |driver| {
            ready(driver, if part == "Piston" { "Tower" } else { "Car" })?;
            with(driver, |lab| {
                strike(lab, tab);
                strike(lab, part);
            })?;
            play(driver, 40)
        }));
    }
    all.push(workshop("shop-wide", WIDE, |driver| {
        ready(driver, "Catapult")
    }));
    all.push(workshop("run-wide", WIDE, |driver| {
        ready(driver, "Car")?;
        with(driver, |lab| strike(lab, "Run"))?;
        play(driver, 60)?;
        with(driver, |lab| {
            strike(lab, "Forward");
            strike(lab, "Right");
        })?;
        play(driver, 70)
    }));
    all.push(workshop("run-pulled", PHONE, |driver| {
        ready(driver, "Tower")?;
        with(driver, |lab| strike(lab, "Run"))?;
        play(driver, 60)?;
        let at = driver.read_view(|lab, _| {
            let top = lab.sim.pose(lab.sim.bodies.len() - 3).0;
            lab.shown(top).unwrap_or_default()
        })?;
        with(driver, |lab| lab.press(at))?;
        for k in 1..=20 {
            with(driver, |lab| lab.drag(at + Vec2::new(k as f32 * 6.0, 0.0)))?;
            play(driver, 1)?;
        }
        play(driver, 20)
    }));
    all.push(shot("build-lost", PHONE, Box::new(tested(4, "", 200))));
    for level in 0..10 {
        let name: &'static str = format!("level-{level}").leak();
        all.push(shot(name, PHONE, Box::new(planned(level, ""))));
    }
    all
}

fn stats() -> Vec<Shot> {
    vec![
        shot("stats", PHONE, Engine::Rapier2d, Setup::Pile, |driver| {
            measured(driver, 1900)
        }),
        shot(
            "stats-solid",
            PHONE,
            Engine::Rapier3d,
            Setup::Heap,
            |driver| measured(driver, 130),
        ),
        shot(
            "stats-short",
            PHONE,
            Engine::Rapier2d,
            Setup::Pile,
            |driver| {
                measured(driver, 1900)?;
                with(driver, |lab| lab.show_tweaks = true)
            },
        ),
    ]
}

/// The tweak panel at several places down its length.
fn tweaks() -> Vec<Shot> {
    let open = |name, engine, setup, down| {
        shot(name, PHONE, engine, setup, move |driver| {
            plain(240)(driver)?;
            with(driver, |lab| lab.show_tweaks = true)?;
            driver.settle()?;
            scroll(driver, down)
        })
    };
    vec![
        open("tweaks", Engine::Rapier2d, Setup::Pile, 0.0),
        open("tweaks-solver", Engine::Rapier2d, Setup::Pile, 330.0),
        open("tweaks-end", Engine::Rapier2d, Setup::Pile, 5000.0),
        open("tweaks-solid", Engine::Rapier3d, Setup::Heap, 5000.0),
    ]
}

/// What the scene shows on top of itself.
fn marks() -> Vec<Shot> {
    let drawn = |name, setup, frames, change: fn(&mut Tweaks)| {
        shot(name, SHORT, Engine::Rapier2d, setup, move |driver| {
            with(driver, |lab| change(&mut lab.tweaks))?;
            plain(frames)(driver)
        })
    };
    vec![
        drawn("speed", Setup::Pile, 86, |tweaks| {
            tweaks.paint = Paint::Speed;
        }),
        shot("sleep", SHORT, Engine::Rapier2d, Setup::Pile, |driver| {
            with(driver, |lab| lab.tweaks.paint = Paint::Sleep)?;
            plain(1200)(driver)?;
            // New bodies are awake until they come to rest.
            with(driver, |lab| {
                lab.tool = Tool::Spawn;
                for k in 0..7 {
                    lab.press(Vec2::new(
                        60.0 + 48.0 * k as f32,
                        60.0 + 30.0 * (k % 3) as f32,
                    ));
                }
                lab.release();
            })?;
            play(driver, 4)
        }),
        drawn("contacts", Setup::Pile, 420, |tweaks| {
            tweaks.contacts = true;
        }),
        drawn("velocities", Setup::Pile, 86, |tweaks| {
            tweaks.velocities = true;
        }),
        drawn("bounds", Setup::Pile, 420, |tweaks| tweaks.bounds = true),
        shot("pull", SHORT, Engine::Rapier2d, Setup::Pile, |driver| {
            plain(420)(driver)?;
            let at = topmost(driver, SHORT)?;
            with(driver, |lab| {
                lab.press(at);
                lab.drag(at - Vec2::new(-60.0, 110.0));
            })?;
            play(driver, 6)
        }),
        shot("ring", SHORT, Engine::Rapier2d, Setup::Pile, |driver| {
            plain(420)(driver)?;
            with(driver, |lab| {
                lab.tool = Tool::Blast;
                lab.press(Vec2::new(206.0, 270.0));
            })?;
            play(driver, 14)
        }),
        shot("flash", SHORT, Engine::Rapier2d, Setup::Pile, |driver| {
            plain(420)(driver)?;
            with(driver, |lab| {
                lab.tool = Tool::Blast;
                lab.press(Vec2::new(206.0, 270.0));
            })?;
            play(driver, 14)?;
            with(driver, Lab::release)?;
            play(driver, 7)
        }),
    ]
}

fn updates() -> Vec<Shot> {
    let state = |name, state: State, open: bool| {
        shot(name, PHONE, Engine::Rapier2d, Setup::Pile, move |driver| {
            plain(420)(driver)?;
            with(driver, |lab| {
                lab.show_tweaks = open;
                lab.updates = Updates::default();
                // Offers the check as the Android app does, and does nothing when asked.
                lab.updates.drive = Some(Box::new(|_| {}));
                lab.updates.report(state.clone());
            })?;
            driver.settle()?;
            scroll(driver, if open { 5000.0 } else { 0.0 })
        })
    };
    let update = || Update {
        version: "0.9.0".into(),
        notes: Notes::parse(
            "• Blasts grow while you hold.\n\
             • Jelly can be grabbed and thrown.\n\
             • Buttons and switches are as tall as a fingertip, so they are easier to hit.",
        ),
        size: 48_200_000,
    };
    vec![
        state("update", State::Available(update()), false),
        state("permission", State::Permission(update()), false),
        state(
            "downloading",
            State::Downloading {
                update: update(),
                done: 29_700_000,
            },
            false,
        ),
        state("installing", State::Installing(update()), false),
        state("confirming", State::Confirming(update()), false),
        state("failed", State::Failed(update(), Reason::Network), false),
        state("current", State::Current, true),
    ]
}

/// A bridge that holds for each level of Bridge builder, with how many cells the level is wide.
/// A stroke is the first letter of a material and the two joints it runs between.
const BRIDGES: [(i8, &str); 9] = [
    (5, "R0,0 5,0; W0,-1 1,0; W0,-1 2,0; W5,-1 4,0; W5,-1 3,0"),
    (
        7,
        "R0,0 7,0; W0,-1 1,0; W0,-1 2,0; W0,-2 2,-1; W2,-1 3,0; W2,-1 2,0; W0,-1 2,-1; \
         W7,-1 6,0; W7,-1 5,0; W7,-2 5,-1; W5,-1 4,0; W5,-1 5,0; W7,-1 5,-1",
    ),
    (
        7,
        "R0,0 7,0; S0,0 1,1; S1,1 3,1; S3,1 4,1; S4,1 6,1; S7,0 6,1; W1,0 1,1; \
         W3,0 3,1; W4,0 4,1; W6,0 6,1; W1,1 2,0; W3,1 2,0; W3,1 4,0; W4,1 5,0; \
         W6,1 5,0",
    ),
    (
        10,
        "R0,0 10,0; W0,-1 1,0; W0,-1 2,0; W5,-1 3,0; W5,-1 4,0; W5,-1 5,0; W5,-1 6,0; \
         W5,-1 7,0; W10,-1 9,0; W10,-1 8,0",
    ),
    (
        9,
        "R0,0 9,0; W0,-1 1,0; W0,-1 2,0; S0,-1 3,0; W9,-1 8,0; W9,-1 7,0; S9,-1 6,0; \
         W3,0 4,1; W4,1 5,1; W6,0 5,1; W4,0 4,1; W5,0 5,1; W4,1 5,0",
    ),
    (
        10,
        "R0,0 2,0; R2,0 4,1; R4,1 10,1; W0,-1 1,0; S0,-1 2,0; S5,-2 4,1; S5,-2 5,1; \
         S5,-2 6,1; W10,0 9,1; S10,0 8,1; S10,0 7,1",
    ),
    (
        10,
        "R0,0 10,0; C0,3 1,0; C0,3 2,0; C0,3 3,0; C0,3 4,0; C0,3 5,0; C10,3 5,0; \
         C10,3 6,0; C10,3 7,0; C10,3 8,0; C10,3 9,0",
    ),
    (
        7,
        "R0,0 7,0; S0,-1 1,0; S0,-2 2,0; S0,-1 3,0; S7,-1 6,0; S7,-2 5,0; S7,-1 4,0; \
         W3,0 4,1; W4,1 5,0; W4,1 4,0",
    ),
    (
        12,
        "R0,0 12,0; S0,-1 1,0; S12,-1 11,0; C0,3 2,0; C0,3 3,0; C0,3 4,0; C0,3 5,0; \
         C0,3 6,0; C12,3 6,0; C12,3 7,0; C12,3 8,0; C12,3 9,0; C12,3 10,0",
    ),
];
/// It stands by itself, and a truck is too much for it.
const FLIMSY: &str = "R0,0 9,0; W0,-1 1,0; W0,-1 2,0; W9,-1 8,0; W9,-1 7,0";

/// A stroke across a bridge: the button of its material, and where it begins and ends.
fn strokes(plan: &str) -> Vec<(usize, [Vec2; 2])> {
    let spot = |text: &str| {
        let (x, y) = text.split_once(',').expect("a joint has two numbers");
        Vec2::new(x.parse().expect("a number"), y.parse().expect("a number"))
    };
    let stroke = |text: &str| {
        let kind = "RWSC".find(&text[..1]).expect("a known material");
        let (from, to) = text[1..].split_once(' ').expect("two joints");
        (kind, [from, to].map(spot))
    };
    plan.split("; ").map(stroke).collect()
}

/// Where a joint of the grid is on the screen, in a window of this size.
fn joint(lab: &Lab, window: Vec2, wide: i8, at: Vec2) -> Vec2 {
    let area = window - Vec2::Y * BARS;
    let sight = lab.sim.game.as_ref().and_then(|game| game.sight());
    let camera = Camera::free(area, sight.expect("seen from the side"), 1.0);
    let at = (at - Vec2::X * f32::from(wide) / 2.0) * 3.0;
    camera.project(at.extend(1.75)).unwrap_or_default()
}

/// Draws a plan with a finger, `share` of the way.
fn draw(lab: &mut Lab, window: Vec2, wide: i8, plan: &str, share: f32) {
    let all = strokes(plan);
    let done = all.len() as f32 * share;
    for (k, (kind, ends)) in all.into_iter().enumerate() {
        let far = (done - k as f32).clamp(0.0, 1.0);
        if far == 0.0 {
            break;
        }
        lab.sim.strike(kind);
        let [from, to] = ends.map(|at| joint(lab, window, wide, at));
        lab.press(from);
        for k in 1..=30 {
            lab.drag(from.lerp(to, far * k as f32 / 30.0));
        }
        if far == 1.0 {
            lab.release();
        }
    }
}

/// Opens a level of Bridge builder with an empty plan.
fn canyon(driver: Hand, level: usize) -> anyhow::Result<()> {
    with(driver, |lab| {
        lab.show_stats = false;
        lab.turn_to(level as isize);
        lab.sim.strike(6);
    })?;
    // The buttons say how much of the scene is left.
    play(driver, 3)
}

/// Draws a plan, lets the truck go and stops `seconds` later.
fn cross(driver: Hand, window: Vec2, wide: i8, plan: &str, seconds: f32) -> anyhow::Result<()> {
    with(driver, |lab| {
        draw(lab, window, wide, plan, 1.0);
        lab.sim.strike(8);
    })?;
    play(driver, 1)?;
    with(driver, |lab| {
        for _ in 0..(seconds * 60.0) as u32 {
            lab.sim.step(1.0 / 60.0, &lab.tweaks);
        }
        // No time passed for them to fade.
        lab.sim.bangs.clear();
    })?;
    play(driver, 2)?;
    whole(driver)
}

/// Bridge builder: drawing, watching, winning and losing.
fn bridges() -> Vec<Shot> {
    let crossed = |name: &str, level: usize, size: Vec2, seconds: f32| {
        shot(name, size, Engine::Rapier3d, Setup::Span, move |driver| {
            canyon(driver, level)?;
            let (wide, plan) = BRIDGES[level];
            cross(driver, size, wide, plan, seconds)
        })
    };
    let drawn = |name: &str, level: usize, share: f32, look: bool| {
        shot(name, PHONE, Engine::Rapier3d, Setup::Span, move |driver| {
            canyon(driver, level)?;
            let (wide, plan) = BRIDGES[level];
            with(driver, |lab| {
                draw(lab, PHONE, wide, plan, share);
                if look {
                    lab.sim.strike(7);
                }
            })?;
            play(driver, 3)?;
            whole(driver)
        })
    };
    let failed = |name: &str, edit: bool| {
        shot(name, PHONE, Engine::Rapier3d, Setup::Span, move |driver| {
            canyon(driver, 4)?;
            cross(driver, PHONE, BRIDGES[4].0, FLIMSY, 5.6)?;
            if edit {
                with(driver, |lab| lab.sim.strike(9))?;
                play(driver, 3)?;
            }
            whole(driver)
        })
    };
    vec![
        drawn("span", 0, 0.0, false),
        drawn("span-props", 0, 0.9, false),
        drawn("span-plan", 4, 0.72, false),
        drawn("span-wide", 8, 0.6, false),
        drawn("span-look", 4, 1.0, true),
        crossed("span-test", 4, PHONE, 3.6),
        crossed("span-won", 4, PHONE, 9.0),
        failed("span-lost", false),
        failed("span-edit", true),
        crossed("span-unfolded", 8, OPEN, 5.0),
    ]
}

/// Draws the last strokes of a bridge and sends the truck over it.
fn built(driver: Hand) -> anyhow::Result<()> {
    const EACH: f32 = 0.8;
    let (wide, plan) = BRIDGES[4];
    canyon(driver, 4)?;
    let mut all = strokes(plan);
    let last = all.split_off(all.len() - 6);
    let first = plan.split("; ").count() - last.len();
    let first = plan.split("; ").take(first).collect::<Vec<_>>().join("; ");
    with(driver, |lab| draw(lab, PHONE, wide, &first, 1.0))?;
    play(driver, 2)?;
    whole(driver)?;
    let end = 0.6 + EACH * last.len() as f32;
    let (begun, tested) = (Cell::new(usize::MAX), Cell::new(false));
    film(driver, "crossing", 15.0, move |lab, t| {
        if t > end + 0.5 {
            if !tested.replace(true) {
                lab.sim.strike(8);
            }
            return;
        }
        let along = ((t - 0.6) / EACH).max(0.0);
        let next = along as usize;
        let Some((kind, ends)) = last.get(next).filter(|_| t > 0.6) else {
            return lab.release();
        };
        if begun.replace(next) != next {
            lab.release();
            lab.sim.strike(*kind);
        }
        let [from, to] = ends.map(|at| joint(lab, PHONE, wide, at));
        hold(lab, from, from.lerp(to, (along.fract() / 0.75).min(1.0)));
    })
}

/// Scenes in motion. They save their own frames when `GLOSSARY_FRAMES` names a directory.
/// Scenes in motion. They save their own frames when `GLOSSARY_FRAMES` names a directory.
fn clips() -> Vec<Shot> {
    vec![
        shot("grab", LOW, Engine::Rapier2d, Setup::Pile, |driver| {
            few(driver)?;
            let at = topmost(driver, LOW)?;
            film(driver, "grab", 3.0, |lab, t| {
                let up = Vec2::new(-(t - 0.4) * 60.0, -(t - 0.4) * 110.0);
                match t {
                    t if t < 0.4 => {}
                    t if t < 1.4 => hold(lab, at, at + up),
                    _ => lab.release(),
                }
            })
        }),
        shot("pour", LOW, Engine::Rapier2d, Setup::Pile, |driver| {
            few(driver)?;
            with(driver, |lab| lab.tool = Tool::Spawn)?;
            film(driver, "pour", 3.0, |lab, t| {
                let from = Vec2::new(70.0, 30.0);
                match t {
                    t if t < 0.4 => {}
                    t if t < 1.7 => hold(lab, from, from + Vec2::new((t - 0.4) * 210.0, 0.0)),
                    _ => lab.release(),
                }
            })
        }),
        shot("blast", LOW, Engine::Rapier2d, Setup::Pile, |driver| {
            few(driver)?;
            with(driver, |lab| lab.tool = Tool::Blast)?;
            film(driver, "blast", 4.0, |lab, t| {
                let at = Vec2::new(206.0, 200.0);
                match t {
                    t if t < 0.4 => {}
                    t if t < 1.2 => hold(lab, at, at),
                    _ => lab.release(),
                }
            })
        }),
        shot("orbit", LOW, Engine::Rapier3d, Setup::Bridge, |driver| {
            plain(500)(driver)?;
            film(driver, "orbit", 4.0, |lab, t| {
                // Out and back, so the clip loops.
                let from = Vec2::new(8.0, 8.0);
                let turn = 1.0 - (t / 4.0 * std::f32::consts::TAU).cos();
                hold(lab, from, from + Vec2::new(turn * 70.0, turn * 15.0));
            })
        }),
        shot("rip", LOW, Engine::Rapier3d, Setup::Cloth, |driver| {
            plain(120)(driver)?;
            film(driver, "rip", 4.0, |lab, t| {
                let from = Vec2::new(200.0, 120.0);
                match t {
                    t if t < 0.4 => {}
                    t if t < 2.6 => hold(lab, from, from + Vec2::new(90.0, 70.0) * (t - 0.4)),
                    _ => lab.release(),
                }
            })
        }),
        shot("snap", LOW, Engine::Rapier2d, Setup::Chains, |driver| {
            plain(500)(driver)?;
            // The weight of a chain near the middle.
            let from = driver.read_view(|lab, _| {
                let weights = (0..lab.sim.bodies.len()).filter(|&k| {
                    let body = &lab.sim.bodies[k];
                    !body.fixed && matches!(body.shape, Shape::Ball(_))
                });
                let at = weights.map(|k| lab.sim.pose(k).0);
                screen(lab, LOW, at.min_by(|a, b| a.x.abs().total_cmp(&b.x.abs())))
            })?;
            film(driver, "snap", 4.0, move |lab, t| match t {
                t if t < 0.4 => {}
                t if t < 1.8 => hold(lab, from, from + Vec2::new(70.0, 75.0) * (t - 0.4)),
                _ => lab.release(),
            })
        }),
        shot("swing", LOW, Engine::Rapier3d, Setup::Wrecking, |driver| {
            plain(30)(driver)?;
            with(driver, Lab::reset)?;
            film(driver, "swing", 4.0, |_, _| {})
        }),
        // Long enough for the bulb to light.
        shot(
            "machine",
            PHONE,
            Engine::Rapier2d,
            Setup::Machine,
            |driver| {
                with(driver, Lab::reset)?;
                film(driver, "machine", 37.0, |_, _| {})
            },
        ),
        shot(
            "contraption",
            PHONE,
            Engine::Rapier3d,
            Setup::Contraption,
            |driver| {
                with(driver, Lab::reset)?;
                film(driver, "contraption", 21.0, |_, _| {})
            },
        ),
        shot("powder", PHONE, Engine::Rapier3d, Setup::Siege, |driver| {
            with(driver, |lab| lab.turn_to(4))?;
            plain(60)(driver)?;
            film(driver, "powder", 7.0, |lab, t| {
                let from = Vec2::new(206.0, 400.0);
                match t {
                    t if t < 0.5 => {}
                    t if t < 1.8 => hold(lab, from, from + Vec2::Y * 15.0 * (t - 0.5).min(1.0)),
                    _ => lab.release(),
                }
            })
        }),
        shot("putt", PHONE, Engine::Rapier3d, Setup::Golf, |driver| {
            with(driver, |lab| lab.turn_to(2))?;
            plain(60)(driver)?;
            let ball = driver.read_view(|lab, _| lab.handle())?.unwrap_or_default();
            film(driver, "putt", 8.0, move |lab, t| match t {
                t if t < 0.5 => {}
                t if t < 1.9 => hold(lab, ball, ball + Vec2::Y * 112.0 * (t - 0.5).min(1.0)),
                _ => lab.release(),
            })
        }),
        shot("crossing", PHONE, Engine::Rapier3d, Setup::Span, built),
        shot("voyage", PHONE, Engine::Rapier3d, Setup::Space, |driver| {
            plain(0)(driver)?;
            with(driver, Lab::reset)?;
            film(driver, "voyage", 18.0, |lab, t| {
                if t > 2.2 {
                    push(lab, chase(&lab.sim));
                }
            })
        }),
        shot("sortie", PHONE, Engine::Rapier3d, Setup::Flight, |driver| {
            plain(0)(driver)?;
            with(driver, Lab::reset)?;
            film(driver, "sortie", 20.0, |lab, t| {
                if t > 0.8 {
                    push(lab, hunt(&lab.sim));
                }
            })
        }),
        shot(
            "building",
            PHONE,
            Engine::Rapier3d,
            Setup::Construction,
            |driver| {
                planned(1, POSTS)(driver)?;
                let path: Cell<Option<[Vec2; 2]>> = Cell::new(None);
                film(driver, "building", 17.0, |lab, t| {
                    let frame = (t * 30.0).round() as u32;
                    match frame {
                        24 => strike(lab, "Wall"),
                        48 => strike(lab, "Tip"),
                        72 => {
                            let from = lab.sim.pose(lab.sim.bodies.len() - 1).0;
                            let ends = [from, Vec3::new(0.0, 2.1, 0.0)];
                            let [from, to] = ends.map(|at| lab.shown(at).unwrap_or_default());
                            path.set(Some([from, to + Vec2::Y * 62.0]));
                            lab.press(from);
                        }
                        73..=140 => {
                            if let Some([from, to]) = path.get() {
                                // Off to the side first, and back onto the posts.
                                let aside = from + Vec2::new(-110.0, 90.0);
                                let share = (frame - 72) as f32 / 34.0;
                                lab.drag(if share < 1.0 {
                                    from.lerp(aside, share)
                                } else {
                                    aside.lerp(to, share - 1.0)
                                });
                            }
                        }
                        150 => lab.release(),
                        175 => strike(lab, "Test"),
                        _ => {}
                    }
                })
            },
        ),
        shot(
            "tinkering",
            PHONE,
            Engine::Rapier3d,
            Setup::Workshop,
            |driver| {
                ready(driver, "Car")?;
                film(driver, "tinkering", 15.0, |lab, t| {
                    match (t * 30.0).round() as u32 {
                        24 => strike(lab, "Run"),
                        54 => strike(lab, "Forward"),
                        165 => strike(lab, "Stop"),
                        190 => strike(lab, "Catapult"),
                        225 => strike(lab, "Run"),
                        265 => strike(lab, "Push"),
                        _ => {}
                    }
                })
            },
        ),
        shot(
            "stacking",
            PHONE,
            Engine::Rapier3d,
            Setup::Tower,
            |driver| {
                plain(10)(driver)?;
                let last = Cell::new(f32::NAN);
                film(driver, "stacking", 16.0, |lab, _| {
                    let hook = lab.sim.ropes().first().map(|[hook, _]| hook.x + hook.z);
                    let off = hook.unwrap_or(f32::NAN);
                    if off * last.get() < 0.0 {
                        let at = Vec2::new(206.0, 400.0);
                        lab.press(at);
                        lab.release();
                    }
                    last.set(off);
                })
            },
        ),
    ]
}

/// A settled pile that leaves room above it in a low window.
fn few(driver: Hand) -> anyhow::Result<()> {
    with(driver, |lab| {
        lab.tweak(Reach::Scene, |tweaks| tweaks.bodies = 70);
    })?;
    plain(420)(driver)
}

/// Touches the scene at `from` unless a finger is down already, and moves it to `at`.
fn hold(lab: &mut Lab, from: Vec2, at: Vec2) {
    if !lab.holding() {
        lab.press(from);
    }
    lab.drag(at);
}

/// Holds the stick and leans it by `lean`.
fn push(lab: &mut Lab, lean: Vec2) {
    hold(lab, lab.stick().0, lab.push(lean));
}

/// Where the highest body near the middle of a flat scene is on the screen.
fn topmost(driver: Hand, window: Vec2) -> anyhow::Result<Vec2> {
    driver.read_view(|lab, _| {
        let highest = (0..lab.sim.bodies.len())
            .filter(|&k| !lab.sim.bodies[k].fixed)
            .map(|k| lab.sim.pose(k).0)
            .filter(|at| at.x.abs() < 2.0)
            .max_by(|a, b| a.y.total_cmp(&b.y));
        screen(lab, window, highest)
    })
}

/// Where a place in a flat scene is in the area between the bars.
fn screen(lab: &Lab, window: Vec2, at: Option<Vec3>) -> Vec2 {
    let scale = (window.y - BARS) / lab.sim.height();
    let at = at.unwrap_or_default();
    Vec2::new(
        window.x / 2.0 + at.x * scale,
        window.y - BARS - at.y * scale,
    )
}

/// Calls `act` before each frame with the seconds since the start, and saves the frames.
fn film(driver: Hand, name: &str, seconds: f32, act: impl Fn(&mut Lab, f32)) -> anyhow::Result<()> {
    let Ok(directory) = std::env::var("GLOSSARY_FRAMES") else {
        return Ok(());
    };
    let fps: u32 = std::env::var("GLOSSARY_FPS")?.parse()?;
    let directory = std::path::Path::new(&directory).join(name);
    std::fs::create_dir_all(&directory)?;
    for frame in 0..(seconds * fps as f32) as u32 {
        with(driver, |lab| act(lab, frame as f32 / fps as f32))?;
        driver.advance(Duration::from_secs(1) / fps);
        driver.refresh()?;
        let handle = driver.handle();
        let picture = driver.cx().capture_screenshot(handle)?;
        picture.save(directory.join(format!("{frame:04}.png")))?;
    }
    Ok(())
}

/// Holds the stick the way a good driver does, at `pace` as a share of the best.
fn race_on(lab: &mut Lab, pace: f32) {
    // Undoes what the stick does to a finger's push on its way to the car.
    let lean = race::lean(&lab.sim, pace);
    let side = lean.x.abs().powf(1.0 / 1.4).copysign(lean.x);
    push(lab, Vec2::new(side, lean.y * 0.7).clamp_length_max(1.0));
}

/// Races on a track until `seconds` after the lamps begin, or until just after the finish.
/// Only the end of it is drawn.
fn raced(driver: Hand, level: isize, pace: f32, seconds: f32) -> anyhow::Result<()> {
    const DRAWN: u32 = 90;
    with(driver, |lab| {
        lab.turn_to(level);
        lab.show_stats = false;
    })?;
    play(driver, 3)?;
    with(driver, |lab| {
        let dt = 1.0 / lab.tweaks.hertz as f32;
        for _ in 0..(seconds / dt) as u32 - DRAWN {
            if lab
                .sim
                .game
                .as_ref()
                .is_some_and(|game| game.verdict().is_some())
            {
                break;
            }
            let lean = race::lean(&lab.sim, pace);
            lab.sim.lean(lean, 0.0);
            lab.sim.step(dt, &lab.tweaks);
        }
        lab.sim.bangs.clear();
    })?;
    for _ in 0..DRAWN {
        with(driver, |lab| race_on(lab, pace))?;
        play(driver, 1)?;
    }
    whole(driver)
}

/// The RC race: its states, and a clip.
fn races() -> Vec<Shot> {
    use Engine::{Box3d, Rapier3d};
    vec![
        shot("race-grid", PHONE, Rapier3d, Setup::Race, |driver| {
            raced(driver, 0, 0.9, 2.4)
        }),
        shot("race", PHONE, Rapier3d, Setup::Race, |driver| {
            raced(driver, 2, 0.95, 14.0)
        }),
        shot("race-won", PHONE, Box3d, Setup::Race, |driver| {
            raced(driver, 0, 1.0, 200.0)
        }),
        shot("race-lost", PHONE, Rapier3d, Setup::Race, |driver| {
            raced(driver, 0, 0.5, 200.0)
        }),
        shot("race-open", OPEN, Rapier3d, Setup::Race, |driver| {
            raced(driver, 3, 0.95, 20.0)
        }),
        shot("race-far", OPEN, Rapier3d, Setup::Race, |driver| {
            with(driver, |lab| lab.tweaks.zoom = 0.4)?;
            raced(driver, 3, 0.95, 20.0)
        }),
        shot("racing", PHONE, Rapier3d, Setup::Race, |driver| {
            plain(0)(driver)?;
            with(driver, Lab::reset)?;
            film(driver, "racing", 24.0, |lab, _| race_on(lab, 1.0))
        }),
    ]
}

/// The buttons of the wrecking games, by what `Game::strike` takes.
const ACT: usize = 1;
const XRAY: usize = 3;
const STRAIN: usize = 4;
const TILT: usize = 6;
const REPORT: usize = 7;
const WEIGH: usize = 8;
const POWER: usize = 10;
/// These choose another vehicle than the SUV in the panel.
const MOVE: usize = 9;
const FILM: usize = 14;
/// On the ring around the car, ahead of it.
const RING: Vec3 = Vec3::new(0.0, 0.03, 2.69);
const SEDAN: usize = 101;
const VAN: usize = 102;

/// Holds the throttle until the car hit something.
fn floor_it(lab: &mut Lab) {
    let game = lab.sim.game.as_ref();
    let done = game
        .and_then(|game| game.crash())
        .is_none_or(|crash| crash.hit());
    if done {
        lab.release();
    } else {
        push(lab, Vec2::NEG_Y);
    }
}

/// Lets the scene go on for `seconds` of the screen at most, or until time slows down.
fn onward(lab: &mut Lab, seconds: f32, gas: bool, halts: bool) {
    let dt = 1.0 / lab.tweaks.hertz as f32;
    let mut gone = 0.0;
    while gone < seconds {
        let slow = lab.sim.game.as_ref().map_or(1.0, |game| game.slow());
        if halts && slow < 0.5 {
            break;
        }
        if gas {
            lab.sim.lean(Vec2::NEG_Y, 0.0);
        }
        // As the app takes them: shorter in slow motion.
        let step = if slow < 0.5 { dt / 4.0 } else { dt };
        lab.sim.step(step, &lab.tweaks);
        gone += step / slow;
    }
    lab.sim.lean(Vec2::ZERO, 0.0);
    lab.sim.bangs.clear();
}

/// The stick of a driver who keeps two wheels on the sidewalk.
fn sideways(lab: &Lab) -> Vec2 {
    let crash = lab.sim.game.as_ref().and_then(|game| game.crash());
    let car = &crash.expect("cars crash here").cars[0];
    let ahead = car.turn * Vec3::Z;
    let want = ((-4.9 - car.at.x) / 9.0).atan();
    let off = ahead.x.atan2(ahead.z) - want;
    let gas = if car.speed() < 13.0 { -1.0 } else { -0.1 };
    Vec2::new((off * 2.5).clamp(-1.0, 1.0), gas)
}

/// Drives along the street with two wheels on the sidewalk for `seconds` of the scene.
fn curbed(lab: &mut Lab, seconds: f32) {
    let dt = 1.0 / lab.tweaks.hertz as f32;
    let mut gone = 0.0;
    while gone < seconds {
        let slow = lab.sim.game.as_ref().map_or(1.0, |game| game.slow());
        lab.sim.lean(sideways(lab), 0.0);
        let step = if slow < 0.5 { dt / 4.0 } else { dt };
        lab.sim.step(step, &lab.tweaks);
        gone += step;
    }
    lab.sim.bangs.clear();
}

/// Opens a level of a wrecking game and taps some of its buttons.
fn wreck(driver: Hand, level: isize, keys: &[usize]) -> anyhow::Result<()> {
    with(driver, |lab| {
        if level != 0 {
            lab.turn_to(level);
        }
        lab.show_stats = false;
    })?;
    play(driver, 3)?;
    if let Some(&key) = keys.iter().find(|&&key| key >= SEDAN) {
        with(driver, |lab| lab.sim.turn(1, (key - SEDAN + 1) as f32))?;
        play(driver, 3)?;
    }
    with(driver, |lab| {
        for &key in keys.iter().filter(|&&key| key < SEDAN) {
            lab.sim.strike(key);
        }
    })
}

/// Goes close to the nose of a wrecked car, from the front.
fn nose(driver: Hand, level: isize) -> anyhow::Result<()> {
    wrecked(driver, level, &[], true, 8.0)?;
    with(driver, |lab| lab.sim.wind(Wind::To(1000.0)))?;
    front(driver)
}

fn front(driver: Hand) -> anyhow::Result<()> {
    with(driver, |lab| {
        // Around to the front.
        lab.press(Vec2::new(380.0, 300.0));
        for k in 0..20 {
            lab.drag(Vec2::new(380.0 - k as f32 * 9.0, 300.0));
        }
        lab.release();
    })?;
    play(driver, 60)?;
    with(driver, |lab| {
        let spot = lab.sim.view(1.0).0 + Vec3::new(0.0, 0.1, 1.2);
        if let Some(at) = lab.shown(spot) {
            lab.press(at);
            lab.release();
        }
    })?;
    play(driver, 90)?;
    whole(driver)
}

/// Goes on until something hits hard, and then for `after` seconds of the screen.
fn wrecked(
    driver: Hand,
    level: isize,
    keys: &[usize],
    gas: bool,
    after: f32,
) -> anyhow::Result<()> {
    wreck(driver, level, keys)?;
    with(driver, |lab| {
        onward(lab, 15.0, gas, true);
        onward(lab, after, false, false);
    })?;
    // The eye comes along.
    play(driver, 60)?;
    whole(driver)
}

/// Taps what is at `spot` in the scene.
fn tapped(driver: Hand, spot: Vec3) -> anyhow::Result<()> {
    play(driver, 40)?;
    with(driver, |lab| {
        if let Some(at) = lab.shown(spot) {
            lab.press(at);
            lab.release();
        }
    })
}

/// Drags what is at one place of the scene to another.
fn dragged(driver: Hand, from: Vec3, to: Vec3) -> anyhow::Result<()> {
    let mut ends = (Vec2::ZERO, Vec2::ZERO);
    with(driver, |lab| {
        let shown = |at| lab.shown(at).unwrap_or_default();
        ends = (shown(from), shown(to));
    })?;
    let (from, to) = ends;
    with(driver, |lab| lab.press(from))?;
    for k in 1..=30 {
        with(driver, |lab| lab.drag(from.lerp(to, k as f32 / 30.0)))?;
        play(driver, 1)?;
    }
    with(driver, Lab::release)?;
    play(driver, 60)
}

/// Puts all cars of the stack on it.
fn piled(driver: Hand) -> anyhow::Result<()> {
    wreck(driver, 0, &[])?;
    with(driver, |lab| {
        for _ in 0..4 {
            lab.sim.strike(ACT);
            onward(lab, 4.4, false, false);
        }
    })
}

/// Cars that crumple: every machine that wrecks one, the road, and the tests.
fn crashes() -> Vec<Shot> {
    use Engine::Rapier3d;
    let toy = |name, setup, level, keys: &'static [usize], after| {
        shot(name, PHONE, Rapier3d, setup, move |driver| {
            wrecked(driver, level, keys, false, after)
        })
    };
    let drive = |name, window: Vec2, setup, level, after| {
        shot(name, window, Rapier3d, setup, move |driver| {
            wrecked(driver, level, &[], true, after)
        })
    };
    // Without a pause when something hits.
    let long = |name, setup, keys: &'static [usize], after| {
        shot(name, PHONE, Rapier3d, setup, move |driver| {
            wreck(driver, 0, keys)?;
            with(driver, |lab| onward(lab, after, false, false))?;
            play(driver, 40)?;
            whole(driver)
        })
    };
    let start = |name, setup, level| {
        shot(name, PHONE, Rapier3d, setup, move |driver| {
            wreck(driver, level, &[])?;
            play(driver, 40)?;
            whole(driver)
        })
    };
    // Pulls the pin, and goes on for `after` seconds of the screen once the grenade goes off.
    let boom = |name, keys: &'static [usize], after| {
        shot(name, PHONE, Rapier3d, Setup::Grenade, move |driver| {
            wreck(driver, 0, keys)?;
            play(driver, 40)?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 5.0, false, true);
                onward(lab, after, false, false);
            })?;
            // The eye catches up with a car that flew.
            play(driver, if after > 12.0 { 90 } else { 1 })?;
            whole(driver)
        })
    };
    let on = |name, spot: Vec2| {
        shot(name, PHONE, Rapier3d, Setup::Grenade, move |driver| {
            wreck(driver, 0, &[])?;
            play(driver, 40)?;
            with(driver, |lab| {
                lab.press(spot);
                lab.release();
            })?;
            play(driver, 40)?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 9.0, false, true);
                onward(lab, 7.0, false, false);
                lab.tweaks.zoom = 1.8;
            })?;
            play(driver, 40)?;
            whole(driver)
        })
    };
    let near = |name, keys: &'static [usize], drag: f32| {
        shot(name, PHONE, Rapier3d, Setup::Grenade, move |driver| {
            wreck(driver, 0, keys)?;
            play(driver, 40)?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 9.0, false, true);
                onward(lab, 7.0, false, false);
                lab.tweaks.zoom = 2.6;
                lab.press(Vec2::new(200.0, 200.0));
                lab.drag(Vec2::new(200.0 + drag, 200.0));
                lab.release();
            })?;
            play(driver, 40)?;
            whole(driver)
        })
    };
    let ready = |name, setup, keys: &'static [usize]| {
        shot(name, PHONE, Rapier3d, setup, move |driver| {
            wreck(driver, 0, keys)?;
            play(driver, 40)?;
            whole(driver)
        })
    };
    let driven = |name, level, keys: &'static [usize]| {
        shot(name, PHONE, Rapier3d, Setup::Crash, move |driver| {
            wrecked(driver, level, keys, true, 8.0)
        })
    };
    let clip = |name, setup, level, keys: &'static [usize]| {
        shot(name, PHONE, Rapier3d, setup, move |driver| {
            wreck(driver, level, keys)?;
            play(driver, 40)?;
            film(driver, name, 9.0, |lab, t| {
                if t == 0.0 {
                    lab.sim.strike(ACT);
                }
            })
        })
    };
    vec![
        start("punch", Setup::Punch, 0),
        toy(
            "sedan-punch",
            Setup::Punch,
            0,
            &[SEDAN, POWER + 2, ACT],
            5.0,
        ),
        toy("van-punch", Setup::Punch, 0, &[VAN, POWER + 2, ACT], 5.0),
        ready("sedan", Setup::Punch, &[SEDAN]),
        ready("van", Setup::Punch, &[VAN]),
        ready("sedan-xray", Setup::Punch, &[SEDAN, XRAY]),
        ready("van-xray", Setup::Punch, &[VAN, XRAY]),
        shot("van-winch", PHONE, Rapier3d, Setup::Winch, |driver| {
            wreck(driver, 0, &[VAN, POWER + 1])?;
            tapped(driver, Vec3::new(1.0, 1.0, 0.7))?;
            with(driver, |lab| lab.sim.strike(ACT))?;
            with(driver, |lab| onward(lab, 5.0, false, false))?;
            play(driver, 40)?;
            whole(driver)
        }),
        toy("van-hammer", Setup::Hammer, 0, &[VAN, POWER + 2, ACT], 5.0),
        toy(
            "van-drop",
            Setup::Drop,
            0,
            &[VAN, POWER + 1, TILT, ACT],
            5.0,
        ),
        toy(
            "sedan-swing",
            Setup::Swing,
            0,
            &[SEDAN, POWER + 2, ACT],
            6.0,
        ),
        shot("van-crusher", PHONE, Rapier3d, Setup::Crusher, |driver| {
            wreck(driver, 0, &[VAN, ACT])?;
            with(driver, |lab| onward(lab, 3.6, false, false))?;
            play(driver, 2)?;
            whole(driver)
        }),
        ready("van-crush", Setup::Crusher, &[VAN]),
        ready("van-stack", Setup::Stack, &[VAN]),
        ready("van-road", Setup::Street, &[VAN]),
        driven("sedan-wall", 0, &[SEDAN]),
        driven("van-wall", 0, &[VAN]),
        driven("van-pole", 1, &[VAN]),
        driven("sedan-side", 3, &[SEDAN]),
        toy("punch-hit", Setup::Punch, 0, &[POWER + 2, ACT], 0.9),
        toy("punch-after", Setup::Punch, 0, &[POWER + 2, ACT], 5.0),
        toy("hammer-hit", Setup::Hammer, 0, &[POWER + 2, ACT], 1.0),
        toy("swing-hit", Setup::Swing, 0, &[POWER + 2, ACT], 1.0),
        toy("swing-after", Setup::Swing, 0, &[POWER + 2, ACT], 6.0),
        toy("cannon-hit", Setup::Cannon, 0, &[POWER + 2, ACT], 0.8),
        start("drop", Setup::Drop, 0),
        toy("drop-nose", Setup::Drop, 0, &[POWER + 1, TILT, ACT], 1.4),
        toy("drop-car", Setup::Drop, 1, &[POWER + 1, ACT], 3.0),
        toy("drop-posts", Setup::Drop, 2, &[POWER + 1, ACT], 3.0),
        shot("crusher", PHONE, Rapier3d, Setup::Crusher, |driver| {
            wreck(driver, 0, &[ACT])?;
            with(driver, |lab| onward(lab, 3.6, false, false))?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("punch-roof", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[VAN])?;
            tapped(driver, Vec3::new(1.0, 1.9, 0.0))?;
            play(driver, 40)?;
            whole(driver)
        }),
        start("ball", Setup::Swing, 0),
        start("hammer", Setup::Hammer, 0),
        start("cannon", Setup::Cannon, 0),
        start("grenade", Setup::Grenade, 0),
        ready("grenade-under", Setup::Grenade, &[POWER + 1, FILM]),
        boom("grenade-flash", &[], 0.12),
        boom("grenade-shock", &[], 0.45),
        boom("grenade-dust", &[], 1.6),
        boom("grenade-after", &[], 9.0),
        boom("grenade-inside", &[POWER + 2], 9.0),
        on("grenade-hood", Vec2::new(95.0, 355.0)),
        near("grenade-under-near", &[POWER + 1], 0.0),
        near("grenade-near", &[], 0.0),
        near("grenade-side", &[], -90.0),
        near("grenade-inside-near", &[POWER + 2], -60.0),
        boom("grenade-sedan", &[SEDAN, POWER + 2], 9.0),
        boom("movie-xray", &[FILM, XRAY], 15.0),
        boom("movie-van", &[VAN, FILM], 3.6),
        boom("movie-flash", &[FILM], 0.3),
        boom("movie-ball", &[FILM], 1.2),
        boom("movie-fly", &[FILM], 3.6),
        boom("movie-burn", &[FILM], 9.0),
        boom("movie-wreck", &[FILM], 16.0),
        ready("van-ball", Setup::Swing, &[VAN]),
        ready("moving", Setup::Punch, &[MOVE]),
        ready("moving-press", Setup::Crusher, &[MOVE]),
        ready("moving-drop", Setup::Drop, &[MOVE]),
        ready("moving-winch", Setup::Winch, &[MOVE]),
        shot("moved", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[MOVE])?;
            play(driver, 40)?;
            dragged(driver, RING, Vec3::new(2.6, 0.03, 0.6))?;
            whole(driver)
        }),
        shot("moved-side", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[MOVE])?;
            play(driver, 40)?;
            dragged(
                driver,
                Vec3::new(0.93, 0.75, 0.6),
                Vec3::new(0.93, 0.75, -0.9),
            )?;
            whole(driver)
        }),
        shot("moved-drop", PHONE, Rapier3d, Setup::Drop, |driver| {
            wreck(driver, 1, &[MOVE])?;
            play(driver, 40)?;
            dragged(driver, Vec3::new(1.2, 5.95, 1.8), Vec3::new(2.6, 5.95, 0.4))?;
            dragged(driver, Vec3::new(0.5, 6.9, 0.2), Vec3::new(1.5, 6.9, 0.2))?;
            whole(driver)
        }),
        shot("moved-winch", PHONE, Rapier3d, Setup::Winch, |driver| {
            wreck(driver, 0, &[MOVE, POWER + 2])?;
            play(driver, 40)?;
            dragged(driver, RING, Vec3::new(2.6, 0.03, 0.6))?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 5.0, false, false);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("moved-press", PHONE, Rapier3d, Setup::Crusher, |driver| {
            wreck(driver, 0, &[MOVE])?;
            play(driver, 40)?;
            dragged(driver, Vec3::new(0.5, 0.03, 2.4), Vec3::new(2.5, 0.03, 0.4))?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 3.6, false, false);
            })?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("van-flip", PHONE, Rapier3d, Setup::Swing, |driver| {
            wreck(driver, 0, &[VAN, POWER + 2])?;
            tapped(driver, Vec3::new(1.0, 2.0, -0.3))?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 5.0, false, false);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("ball-again", PHONE, Rapier3d, Setup::Swing, |driver| {
            wreck(driver, 0, &[VAN, POWER + 2, ACT])?;
            with(driver, |lab| onward(lab, 20.0, false, false))?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("moved-punch", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[MOVE, POWER + 2])?;
            play(driver, 40)?;
            dragged(driver, RING, Vec3::new(2.6, 0.03, 0.6))?;
            with(driver, |lab| {
                lab.sim.strike(MOVE);
                lab.sim.strike(ACT);
                onward(lab, 5.0, false, false);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("moved-repair", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[MOVE, POWER + 2])?;
            play(driver, 40)?;
            dragged(driver, RING, Vec3::new(2.6, 0.03, 0.6))?;
            with(driver, |lab| {
                lab.sim.strike(ACT);
                onward(lab, 5.0, false, false);
                lab.sim.strike(0);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        start("winch", Setup::Winch, 0),
        long("winch-pull", Setup::Winch, &[POWER + 2, ACT], 3.4),
        long("winch-off", Setup::Winch, &[POWER + 2, ACT], 9.0),
        start("stack", Setup::Stack, 0),
        shot("stack-high", PHONE, Rapier3d, Setup::Stack, |driver| {
            piled(driver)?;
            play(driver, 90)?;
            whole(driver)
        }),
        shot("stack-flat", PHONE, Rapier3d, Setup::Stack, |driver| {
            piled(driver)?;
            with(driver, |lab| {
                lab.sim.strike(WEIGH);
                onward(lab, 6.0, false, false);
            })?;
            play(driver, 90)?;
            whole(driver)
        }),
        start("pileup", Setup::Pileup, 0),
        long("pileup-first", Setup::Pileup, &[POWER + 2, ACT], 3.0),
        long("pileup-after", Setup::Pileup, &[POWER + 2, ACT], 12.0),
        long("pileup-xray", Setup::Pileup, &[POWER + 1, ACT, XRAY], 6.0),
        shot("winch-roof", PHONE, Rapier3d, Setup::Winch, |driver| {
            wreck(driver, 0, &[POWER + 2])?;
            tapped(driver, Vec3::new(0.62, 1.45, -0.3))?;
            with(driver, |lab| lab.sim.strike(ACT))?;
            with(driver, |lab| onward(lab, 5.0, false, false))?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("winch-wheel", PHONE, Rapier3d, Setup::Winch, |driver| {
            wreck(driver, 0, &[POWER + 1])?;
            tapped(driver, Vec3::new(0.8, 0.85, 1.3))?;
            with(driver, |lab| lab.sim.strike(ACT))?;
            with(driver, |lab| onward(lab, 5.0, false, false))?;
            play(driver, 40)?;
            whole(driver)
        }),
        start("road", Setup::Street, 0),
        shot("road-drive", PHONE, Rapier3d, Setup::Street, |driver| {
            wreck(driver, 0, &[])?;
            with(driver, |lab| onward(lab, 4.4, true, false))?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("road-hit", PHONE, Rapier3d, Setup::Street, |driver| {
            wreck(driver, 0, &[])?;
            with(driver, |lab| curbed(lab, 3.2))?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("road-far", PHONE, Rapier3d, Setup::Street, |driver| {
            wreck(driver, 0, &[])?;
            with(driver, |lab| curbed(lab, 5.3))?;
            play(driver, 2)?;
            whole(driver)
        }),
        shot("crash-report", PHONE, Rapier3d, Setup::Crash, |driver| {
            wrecked(driver, 0, &[], true, 8.0)?;
            with(driver, |lab| lab.sim.strike(REPORT))?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("crash-body", PHONE, Rapier3d, Setup::Crash, |driver| {
            wrecked(driver, 0, &[], true, 8.0)?;
            with(driver, |lab| {
                lab.sim.strike(REPORT);
                lab.sim.turn(panel::TAB, 1.0);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot(
            "crash-report-open",
            OPEN,
            Rapier3d,
            Setup::Crash,
            |driver| {
                wrecked(driver, 0, &[], true, 8.0)?;
                with(driver, |lab| lab.sim.strike(REPORT))?;
                play(driver, 40)?;
                whole(driver)
            },
        ),
        shot("pileup-open", OPEN, Rapier3d, Setup::Pileup, |driver| {
            wreck(driver, 0, &[POWER + 1, ACT])?;
            with(driver, |lab| onward(lab, 9.0, false, false))?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("crash-vehicle", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[VAN, REPORT])?;
            with(driver, |lab| lab.sim.turn(panel::TAB, 2.0))?;
            play(driver, 40)?;
            whole(driver)
        }),
        // The next scene keeps the vehicle.
        shot("crash-kept", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[VAN])?;
            with(driver, |lab| lab.open(Setup::Pileup))?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("crash-model", PHONE, Rapier3d, Setup::Crash, |driver| {
            wreck(driver, 0, &[REPORT])?;
            with(driver, |lab| {
                lab.sim.turn(panel::TAB, 2.0);
                lab.sim.turn(0, 1.0);
            })?;
            play(driver, 40)?;
            whole(driver)
        }),
        shot("crash-light", PHONE, Rapier3d, Setup::Crash, |driver| {
            wreck(driver, 0, &[])?;
            with(driver, |lab| lab.sim.turn(0, 1.0))?;
            play(driver, 5)?;
            with(driver, |lab| {
                onward(lab, 15.0, true, true);
                onward(lab, 8.0, false, false);
            })?;
            play(driver, 60)?;
            whole(driver)
        }),
        start("crash", Setup::Crash, 0),
        drive("crash-wall", PHONE, Setup::Crash, 0, 1.6),
        drive("crash-after", PHONE, Setup::Crash, 0, 8.0),
        drive("crash-pole", PHONE, Setup::Crash, 1, 3.0),
        drive("crash-head", OPEN, Setup::Crash, 2, 2.6),
        drive("crash-side", PHONE, Setup::Crash, 3, 2.6),
        drive("crash-jump", OPEN, Setup::Stunts, 0, 2.6),
        drive("crash-deck", OPEN, Setup::Stunts, 1, 2.6),
        drive("crash-yard", OPEN, Setup::Stunts, 2, 2.0),
        toy("crash-xray", Setup::Punch, 0, &[POWER + 2, ACT, XRAY], 3.0),
        toy(
            "crash-strain",
            Setup::Punch,
            0,
            &[POWER + 2, ACT, STRAIN],
            3.0,
        ),
        shot("crash-reel", PHONE, Rapier3d, Setup::Punch, |driver| {
            wrecked(driver, 0, &[POWER + 2, ACT], false, 5.0)?;
            with(driver, |lab| {
                let marks = lab.sim.reel().map(|reel| reel.marks).unwrap_or_default();
                let at = marks.first().copied().unwrap_or(1.0);
                lab.sim.wind(Wind::To(at + 0.35));
            })?;
            play(driver, 60)?;
            whole(driver)
        }),
        shot("crash-close", PHONE, Rapier3d, Setup::Swing, |driver| {
            wrecked(driver, 0, &[POWER + 2, ACT], false, 7.0)?;
            with(driver, |lab| {
                lab.sim.wind(Wind::To(1000.0));
                let spot = lab.sim.view(1.0).0 - Vec3::Y * 0.8;
                if let Some(at) = lab.shown(spot) {
                    lab.press(at);
                    lab.release();
                }
            })?;
            play(driver, 90)?;
            whole(driver)
        }),
        shot("crash-nose", PHONE, Rapier3d, Setup::Crash, |driver| {
            nose(driver, 0)
        }),
        shot("crash-nose-pole", PHONE, Rapier3d, Setup::Crash, |driver| {
            nose(driver, 1)
        }),
        shot("crash-nose-head", PHONE, Rapier3d, Setup::Crash, |driver| {
            nose(driver, 2)
        }),
        // From behind the wall.
        shot("crash-front", PHONE, Rapier3d, Setup::Crash, |driver| {
            wrecked(driver, 0, &[], true, 8.0)?;
            with(driver, |lab| {
                lab.press(Vec2::new(380.0, 300.0));
                for k in 0..20 {
                    lab.drag(Vec2::new(380.0 - k as f32 * 9.0, 300.0));
                }
                lab.release();
            })?;
            play(driver, 60)?;
            whole(driver)
        }),
        clip("punching", Setup::Punch, 0, &[POWER + 2]),
        clip("swinging", Setup::Swing, 0, &[POWER + 2]),
        shot("shifting", PHONE, Rapier3d, Setup::Punch, |driver| {
            wreck(driver, 0, &[MOVE])?;
            play(driver, 40)?;
            // The ring first, then the car by its roof.
            let turn = (0.5, RING, Vec3::new(2.6, 0.03, 0.6));
            let slide = (3.0, Vec3::new(0.0, 1.6, 0.0), Vec3::new(1.2, 1.6, -0.6));
            let ends = std::cell::Cell::new((Vec2::ZERO, Vec2::ZERO));
            film(driver, "shifting", 6.0, |lab, t| {
                for (begin, from, to) in [turn, slide] {
                    let (last, now) = (t - begin - 1.0 / 30.0, t - begin);
                    if last < 0.0 && now >= 0.0 {
                        let shown = |at| lab.shown(at).unwrap_or_default();
                        ends.set((shown(from), shown(to)));
                        lab.press(ends.get().0);
                    } else if (0.0..1.4).contains(&now) {
                        let (from, to) = ends.get();
                        lab.drag(from.lerp(to, (now / 1.2).min(1.0)));
                    } else if last < 1.4 && now >= 1.4 {
                        lab.release();
                    }
                }
            })
        }),
        clip("hammering", Setup::Hammer, 0, &[POWER + 2]),
        clip("firing", Setup::Cannon, 0, &[POWER + 2]),
        clip("exploding", Setup::Grenade, 0, &[]),
        clip("exploding-film", Setup::Grenade, 0, &[FILM]),
        // First as in a field, and then as in a movie.
        shot(
            "exploding-both",
            PHONE,
            Rapier3d,
            Setup::Grenade,
            |driver| {
                wreck(driver, 0, &[])?;
                play(driver, 40)?;
                let last = Cell::new(-1.0);
                film(driver, "exploding-both", 13.0, |lab, t| {
                    let due = |at: f32| last.get() < at && t >= at;
                    if due(0.0) || due(6.4) {
                        lab.sim.strike(ACT);
                    }
                    if due(5.0) {
                        lab.sim.strike(0);
                    }
                    if due(5.6) {
                        lab.sim.strike(FILM);
                    }
                    last.set(t);
                })
            },
        ),
        clip("dropping", Setup::Drop, 0, &[POWER + 1, TILT]),
        clip("crushing", Setup::Crusher, 0, &[]),
        shot("winching", PHONE, Rapier3d, Setup::Winch, |driver| {
            wreck(driver, 0, &[POWER + 2])?;
            play(driver, 40)?;
            film(driver, "winching", 13.0, |lab, t| {
                if t == 0.0 {
                    lab.sim.strike(ACT);
                } else if (7.0..7.02).contains(&t)
                    && let Some(at) = lab.shown(Vec3::new(0.62, 1.45, -0.3))
                {
                    lab.press(at);
                    lab.release();
                    lab.sim.strike(ACT);
                }
            })
        }),
        shot("crushing-stack", PHONE, Rapier3d, Setup::Stack, |driver| {
            wreck(driver, 0, &[])?;
            play(driver, 40)?;
            film(driver, "crushing-stack", 17.0, |lab, t| {
                if t < 11.0 {
                    // Nothing happens while the crane is at work.
                    lab.sim.strike(ACT);
                } else if (11.6..11.62).contains(&t) {
                    lab.sim.strike(WEIGH);
                }
            })
        }),
        clip("piling", Setup::Pileup, 0, &[POWER + 1]),
        shot("leaping", PHONE, Rapier3d, Setup::Stunts, |driver| {
            wreck(driver, 0, &[])?;
            film(driver, "leaping", 11.0, |lab, _| floor_it(lab))
        }),
        shot("strolling", PHONE, Rapier3d, Setup::Street, |driver| {
            wreck(driver, 0, &[])?;
            film(driver, "strolling", 13.0, |lab, _| {
                let lean = sideways(lab);
                push(lab, lean);
            })
        }),
        shot("rewinding", PHONE, Rapier3d, Setup::Punch, |driver| {
            wrecked(driver, 0, &[POWER + 2, ACT], false, 5.0)?;
            with(driver, |lab| lab.sim.wind(Wind::To(3.0)))?;
            play(driver, 60)?;
            film(driver, "rewinding", 8.0, |lab, t| {
                // Back past the hit and slowly over it, again and again.
                let marks = lab.sim.reel().map(|reel| reel.marks);
                let hit = marks.and_then(|marks| marks.first().copied());
                let hit = hit.unwrap_or(1.0);
                let swing = 0.5 + 0.5 * (t * std::f32::consts::TAU / 4.0).cos();
                lab.sim.wind(Wind::To(hit - 0.2 + 1.8 * swing));
            })
        }),
        shot("crashing", PHONE, Rapier3d, Setup::Crash, |driver| {
            plain(0)(driver)?;
            with(driver, Lab::reset)?;
            film(driver, "crashing", 11.0, |lab, _| floor_it(lab))
        }),
    ]
}

/// Side-scroller 2.5D car mayhem games.
fn sides() -> Vec<Shot> {
    use Engine::{Avian3d, Box3d, Rapier3d};
    let still = |name: &str,
                 engine: Engine,
                 setup: Setup,
                 level: isize,
                 keys: &'static [usize],
                 secs: f32| {
        shot(name, PHONE, engine, setup, move |driver| {
            with(driver, |lab| {
                lab.show_stats = false;
                if level != 0 {
                    lab.turn_to(level);
                }
            })?;
            play(driver, 2)?;
            for &key in keys {
                with(driver, |lab| lab.sim.strike(key))?;
                play(driver, 2)?;
            }
            if secs > 0.0 {
                with(driver, |lab| {
                    coast(lab, secs);
                    lab.sim.bangs.clear();
                })?;
                play(driver, 4)?;
            }
            whole(driver)
        })
    };
    vec![
        still("tumbler", Rapier3d, Setup::Tumbler, 0, &[], 0.0),
        still("tumbler-mid", Rapier3d, Setup::Tumbler, 0, &[12, 2], 3.0),
        still("tumbler-wreck", Rapier3d, Setup::Tumbler, 0, &[12, 2], 12.0),
        still("tumbler-quarry", Rapier3d, Setup::Tumbler, 1, &[12, 2], 3.5),
        still("tumbler-ramp", Rapier3d, Setup::Tumbler, 2, &[12, 2], 3.5),
        still("tumbler-box3d", Box3d, Setup::Tumbler, 0, &[12, 2], 3.0),
        still("tumbler-avian", Avian3d, Setup::Tumbler, 0, &[12, 2], 3.0),
        shot("tumbling", PHONE, Rapier3d, Setup::Tumbler, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let pushed = Cell::new(false);
            film(driver, "tumbling", 9.0, |lab, t| {
                if !pushed.get() && t >= 0.4 {
                    pushed.set(true);
                    lab.sim.strike(12); // Launch
                    lab.sim.strike(2); // Push!
                }
            })
        }),
        still("factory", Rapier3d, Setup::Factory, 0, &[], 0.0),
        still("factory-mid", Rapier3d, Setup::Factory, 0, &[1, 2], 4.2),
        still("factory-done", Rapier3d, Setup::Factory, 0, &[2], 12.0),
        still("factory-pendulum", Rapier3d, Setup::Factory, 1, &[2], 3.5),
        still(
            "factory-shredder",
            Rapier3d,
            Setup::Factory,
            2,
            &[1, 2],
            5.0,
        ),
        still("factory-box3d", Box3d, Setup::Factory, 0, &[2], 4.0),
        still("factory-avian", Avian3d, Setup::Factory, 0, &[2], 4.0),
        shot("shredding", PHONE, Rapier3d, Setup::Factory, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let started = Cell::new(false);
            film(driver, "shredding", 10.0, |lab, t| {
                if !started.get() && t >= 0.4 {
                    started.set(true);
                    lab.sim.strike(1); // 5-Car Wave
                    lab.sim.strike(2); // Start line!
                }
            })
        }),
        still("skijump", Rapier3d, Setup::SkiJump, 0, &[], 0.0),
        still("skijump-air", Rapier3d, Setup::SkiJump, 0, &[2], 2.6),
        still("skijump-hit", Rapier3d, Setup::SkiJump, 0, &[2], 4.2),
        still("skijump-done", Rapier3d, Setup::SkiJump, 0, &[2], 12.0),
        still("skijump-barn", Rapier3d, Setup::SkiJump, 1, &[2], 3.8),
        still("skijump-box3d", Box3d, Setup::SkiJump, 0, &[2], 3.8),
        still("skijump-avian", Avian3d, Setup::SkiJump, 0, &[2], 3.8),
        shot("jumping", PHONE, Rapier3d, Setup::SkiJump, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let started = Cell::new(false);
            film(driver, "jumping", 9.0, |lab, t| {
                if !started.get() && t >= 0.4 {
                    started.set(true);
                    lab.sim.strike(2); // Drop in!
                }
            })
        }),
        still("doombridge", Rapier3d, Setup::DoomBridge, 0, &[], 0.0),
        still("doombridge-blow", Rapier3d, Setup::DoomBridge, 0, &[2], 3.4),
        still(
            "doombridge-done",
            Rapier3d,
            Setup::DoomBridge,
            0,
            &[2],
            12.6,
        ),
        still("doombridge-twin", Rapier3d, Setup::DoomBridge, 1, &[2], 3.8),
        still("doombridge-box3d", Box3d, Setup::DoomBridge, 0, &[2], 3.8),
        still("doombridge-avian", Avian3d, Setup::DoomBridge, 0, &[2], 3.8),
        shot("collapsing", PHONE, Rapier3d, Setup::DoomBridge, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let started = Cell::new(false);
            film(driver, "collapsing", 9.0, |lab, t| {
                if !started.get() && t >= 0.4 {
                    started.set(true);
                    lab.sim.strike(2); // Send convoy!
                }
            })
        }),
        still("slingshot", Rapier3d, Setup::Slingshot, 0, &[], 0.0),
        still("slingshot-hit", Rapier3d, Setup::Slingshot, 0, &[0], 2.2),
        still("slingshot-twin", Rapier3d, Setup::Slingshot, 1, &[0], 2.3),
        still("slingshot-box3d", Box3d, Setup::Slingshot, 0, &[0], 2.2),
        still("slingshot-avian", Avian3d, Setup::Slingshot, 0, &[0], 2.2),
        shot(
            "slingshot-done",
            PHONE,
            Rapier3d,
            Setup::Slingshot,
            |driver| {
                with(driver, |lab| lab.show_stats = false)?;
                play(driver, 2)?;
                for _ in 0..3 {
                    with(driver, |lab| {
                        lab.sim.strike(0); // Launch!
                        coast(lab, 3.0);
                        lab.sim.strike(1); // Next car
                    })?;
                }
                with(driver, |lab| {
                    coast(lab, 4.0);
                    lab.sim.bangs.clear();
                })?;
                play(driver, 4)?;
                whole(driver)
            },
        ),
        shot("flinging", PHONE, Rapier3d, Setup::Slingshot, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let step = Cell::new(0);
            film(driver, "flinging", 9.5, |lab, t| {
                if step.get() == 0 && t >= 0.6 {
                    step.set(1);
                    lab.sim.strike(0); // Launch Van
                } else if step.get() == 1 && t >= 3.6 {
                    step.set(2);
                    lab.sim.strike(1); // Next car
                    lab.sim.strike(0); // Launch Sedan
                } else if step.get() == 2 && t >= 6.4 {
                    step.set(3);
                    lab.sim.strike(1); // Next car
                    lab.sim.strike(0); // Launch Bomb Car
                }
            })
        }),
        still("seesaw", Rapier3d, Setup::Seesaw, 0, &[], 0.0),
        still("seesaw-mid", Rapier3d, Setup::Seesaw, 0, &[2], 2.5),
        still("seesaw-done", Rapier3d, Setup::Seesaw, 0, &[2], 12.2),
        still("seesaw-domino", Rapier3d, Setup::Seesaw, 1, &[2], 2.4),
        still("seesaw-box3d", Box3d, Setup::Seesaw, 0, &[2], 2.5),
        still("seesaw-avian", Avian3d, Setup::Seesaw, 0, &[2], 2.5),
        shot("catapulting", PHONE, Rapier3d, Setup::Seesaw, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let dropped = Cell::new(false);
            film(driver, "catapulting", 9.0, |lab, t| {
                if !dropped.get() && t >= 0.4 {
                    dropped.set(true);
                    lab.sim.strike(2); // Drop weight!
                }
            })
        }),
        still("shaft", Rapier3d, Setup::Shaft, 0, &[], 0.0),
        still("shaft-rain", Rapier3d, Setup::Shaft, 0, &[1], 3.0),
        still("shaft-done", Rapier3d, Setup::Shaft, 0, &[1], 12.6),
        still("shaft-zigzag", Rapier3d, Setup::Shaft, 1, &[1], 3.2),
        still("shaft-box3d", Box3d, Setup::Shaft, 0, &[1], 3.0),
        still("shaft-avian", Avian3d, Setup::Shaft, 0, &[1], 3.0),
        shot("compacting", PHONE, Rapier3d, Setup::Shaft, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let step = Cell::new(0);
            film(driver, "compacting", 9.0, |lab, t| {
                if step.get() == 0 && t >= 0.4 {
                    step.set(1);
                    lab.sim.strike(1); // Drop cars!
                } else if step.get() == 1 && t >= 4.2 {
                    step.set(2);
                    lab.sim.strike(3); // Floor blast!
                }
            })
        }),
        still("plow", Rapier3d, Setup::Plow, 0, &[], 0.0),
        still("plow-hit", Rapier3d, Setup::Plow, 0, &[5, 6], 1.6),
        still("plow-done", Rapier3d, Setup::Plow, 0, &[5, 6], 12.6),
        still("plow-shack", Rapier3d, Setup::Plow, 1, &[2, 3, 5], 2.2),
        still("plow-box3d", Box3d, Setup::Plow, 0, &[5, 6], 1.6),
        still("plow-avian", Avian3d, Setup::Plow, 0, &[5, 6], 1.6),
        shot("plowing", PHONE, Rapier3d, Setup::Plow, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 2)?;
            let step = Cell::new(0);
            film(driver, "plowing", 9.0, |lab, t| {
                if step.get() == 0 && t >= 0.4 {
                    step.set(1);
                    lab.sim.strike(5); // Full send!
                } else if step.get() == 1 && t >= 1.6 {
                    step.set(2);
                    lab.sim.strike(6); // Boost!
                }
            })
        }),
        still("cliff", Rapier3d, Setup::Cliff, 0, &[], 0.0),
        still("cliff-mid", Rapier3d, Setup::Cliff, 0, &[11, 1], 2.6),
        still("cliff-done", Rapier3d, Setup::Cliff, 0, &[11, 1], 6.4),
        still("cliff-chute", Rapier3d, Setup::Cliff, 1, &[12, 1], 2.6),
        still("cliff-box3d", Box3d, Setup::Cliff, 0, &[11, 1], 2.6),
        still("cliff-avian", Avian3d, Setup::Cliff, 0, &[11, 1], 2.6),
        shot("menu", PHONE, Rapier3d, Setup::Cliff, |driver| {
            with(driver, |lab| {
                lab.show_stats = false;
                lab.toggle_scenes();
            })?;
            play(driver, 3)?;
            whole(driver)
        }),
        shot("menu-games", PHONE, Rapier3d, Setup::Plow, |driver| {
            with(driver, |lab| {
                lab.show_stats = false;
                lab.toggle_scenes();
            })?;
            play(driver, 3)?;
            whole(driver)
        }),
        shot("menu-dimmed", PHONE, Avian3d, Setup::Heap, |driver| {
            with(driver, |lab| {
                lab.show_stats = false;
                lab.toggle_scenes();
            })?;
            play(driver, 3)?;
            whole(driver)
        }),
        shot("cliffing", PHONE, Rapier3d, Setup::Cliff, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let launched = Cell::new(false);
            film(driver, "cliffing", 9.0, |lab, t| {
                if !launched.get() && t >= 0.4 {
                    launched.set(true);
                    lab.sim.strike(11); // Fast
                    lab.sim.strike(1); // Launch
                }
            })
        }),
        still("shredder", Rapier3d, Setup::Shredder, 0, &[], 0.0),
        still("shredder-mid", Rapier3d, Setup::Shredder, 0, &[11, 1], 3.0),
        still("shredder-done", Rapier3d, Setup::Shredder, 0, &[11, 1], 6.5),
        still(
            "shredder-pendulum",
            Rapier3d,
            Setup::Shredder,
            1,
            &[11, 1],
            3.2,
        ),
        still("shredder-two", Rapier3d, Setup::Shredder, 2, &[11, 1], 4.2),
        still("shredder-box3d", Box3d, Setup::Shredder, 0, &[11, 1], 3.0),
        still("shredder-avian", Avian3d, Setup::Shredder, 0, &[11, 1], 3.0),
        shot(
            "shredder-clip",
            PHONE,
            Rapier3d,
            Setup::Shredder,
            |driver| {
                with(driver, |lab| lab.show_stats = false)?;
                play(driver, 4)?;
                let launched = Cell::new(false);
                film(driver, "shredder-clip", 9.0, |lab, t| {
                    if !launched.get() && t >= 0.4 {
                        launched.set(true);
                        lab.sim.strike(11); // Fast
                        lab.sim.strike(1); // Run line
                    }
                })
            },
        ),
        still("alpine", Rapier3d, Setup::Alpine, 0, &[], 0.0),
        still("alpine-air", Rapier3d, Setup::Alpine, 0, &[11, 1], 2.4),
        still("alpine-land", Rapier3d, Setup::Alpine, 0, &[11, 1], 5.6),
        still("alpine-leap", Rapier3d, Setup::Alpine, 1, &[12, 1], 2.8),
        still("alpine-mega", Rapier3d, Setup::Alpine, 2, &[11, 1], 3.2),
        shot("alpine-clip", PHONE, Rapier3d, Setup::Alpine, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let step = Cell::new(0u8);
            film(driver, "alpine-clip", 9.0, |lab, t| {
                if step.get() == 0 && t >= 0.35 {
                    step.set(1);
                    lab.sim.strike(11); // Mid lip
                    lab.sim.strike(1); // Drop in
                } else if step.get() == 1 && t >= 2.2 {
                    step.set(2);
                    lab.sim.strike(15); // Mid-air Boost!
                }
            })
        }),
        still("viaduct", Rapier3d, Setup::Viaduct, 0, &[], 0.0),
        still("viaduct-mid", Rapier3d, Setup::Viaduct, 0, &[10, 1], 2.4),
        still("viaduct-done", Rapier3d, Setup::Viaduct, 0, &[10, 1], 5.4),
        still("viaduct-twin", Rapier3d, Setup::Viaduct, 1, &[10, 1], 3.0),
        shot("viaduct-clip", PHONE, Rapier3d, Setup::Viaduct, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let launched = Cell::new(false);
            film(driver, "viaduct-clip", 9.0, |lab, t| {
                if !launched.get() && t >= 0.35 {
                    launched.set(true);
                    lab.sim.strike(10); // Auto timing
                    lab.sim.strike(1); // Send convoy
                }
            })
        }),
        still("catapult", Rapier3d, Setup::Catapult, 0, &[], 0.0),
        still("catapult-hit", Rapier3d, Setup::Catapult, 0, &[11, 1], 2.2),
        still("catapult-done", Rapier3d, Setup::Catapult, 0, &[11, 1], 4.8),
        still("catapult-fort", Rapier3d, Setup::Catapult, 2, &[11, 1], 2.5),
        shot(
            "catapult-clip",
            PHONE,
            Rapier3d,
            Setup::Catapult,
            |driver| {
                with(driver, |lab| lab.show_stats = false)?;
                play(driver, 4)?;
                let launched = Cell::new(false);
                film(driver, "catapult-clip", 9.0, |lab, t| {
                    if !launched.get() && t >= 0.35 {
                        launched.set(true);
                        lab.sim.strike(11); // Mid angle
                        lab.sim.strike(1); // Fire!
                    }
                })
            },
        ),
        still("lever", Rapier3d, Setup::Lever, 0, &[], 0.0),
        still("lever-snap", Rapier3d, Setup::Lever, 0, &[11, 1], 2.0),
        still("lever-done", Rapier3d, Setup::Lever, 0, &[11, 1], 4.8),
        still("lever-domino", Rapier3d, Setup::Lever, 1, &[11, 1], 3.4),
        shot("lever-clip", PHONE, Rapier3d, Setup::Lever, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let dropped = Cell::new(false);
            film(driver, "lever-clip", 9.0, |lab, t| {
                if !dropped.get() && t >= 0.35 {
                    dropped.set(true);
                    lab.sim.strike(11); // 10 t anvil
                    lab.sim.strike(1); // Drop!
                }
            })
        }),
        still("chute", Rapier3d, Setup::Chute, 0, &[], 0.0),
        still("chute-mid", Rapier3d, Setup::Chute, 0, &[1], 2.8),
        still("chute-jaws", Rapier3d, Setup::Chute, 2, &[1], 3.0),
        shot("chute-clip", PHONE, Rapier3d, Setup::Chute, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let step = Cell::new(0u8);
            film(driver, "chute-clip", 9.0, |lab, t| {
                if step.get() == 0 && t >= 0.35 {
                    step.set(1);
                    lab.sim.strike(1); // Drop cars
                } else if step.get() == 1 && t >= 4.2 {
                    step.set(2);
                    lab.sim.strike(8); // Drop 20 t
                } else if step.get() == 2 && t >= 6.4 {
                    step.set(3);
                    lab.sim.strike(15); // Floor Blast!
                }
            })
        }),
        still("ram", Rapier3d, Setup::Ram, 0, &[], 0.0),
        still("ram-mid", Rapier3d, Setup::Ram, 0, &[12, 1], 2.8),
        still("ram-shack", Rapier3d, Setup::Ram, 1, &[12, 1], 3.2),
        shot("ram-clip", PHONE, Rapier3d, Setup::Ram, |driver| {
            with(driver, |lab| lab.show_stats = false)?;
            play(driver, 4)?;
            let step = Cell::new(0u8);
            film(driver, "ram-clip", 9.0, |lab, t| {
                if step.get() == 0 && t >= 0.35 {
                    step.set(1);
                    lab.sim.strike(12); // Max power
                    lab.sim.strike(1); // Go
                } else if step.get() == 1 && t >= 2.2 {
                    step.set(2);
                    lab.sim.strike(15); // Boost!
                } else if step.get() == 2 && t >= 3.6 {
                    step.set(3);
                    lab.sim.strike(1); // Boom!
                }
            })
        }),
    ]
}
