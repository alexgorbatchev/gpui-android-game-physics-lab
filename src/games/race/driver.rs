//! What every driver knows: how to hold the stick to get around a track, past others and out
//! of trouble. A rival has the same stick, truck and engine as the player.

use bevy::math::{Quat, Vec2, Vec3};

use super::track::{HALF, ROOM, Track};
use crate::{
    scene::{Dice, truck::HALF_BASE},
    worlds::rig::{self, RACE, WHEELBASE},
};

/// How far a truck must stay from the side of another to pass it, in meters.
const ABREAST: f32 = 3.2;
/// From how far behind a driver starts to go around another truck.
const EYE: f32 = 20.0;
/// How far ahead a driver looks for a place to pass, and how fast the lane must be there.
const AHEAD: f32 = 9.0;
const BRISK: f32 = 8.0;
/// How fast a driver changes to another line, in m/s.
const WEAVE: f32 = 5.0;
/// How long a truck must stand before its driver backs up, and for how long that goes on.
const PATIENCE: f32 = 1.1;
const BACK: f32 = 0.9;

/// Where a truck is and what it does.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    /// The station it is at.
    pub station: usize,
    /// How far it is to the left of the middle there.
    pub side: f32,
    /// How far it drove since the start, along the lane.
    pub gone: f32,
}

impl Place {
    /// How fast it goes the way it faces.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.turn * Vec3::Z)
    }
}

/// How to hold the stick to go for a place `shift` meters to the left of the quickest line, at
/// `pace` as a share of the best speed there.
pub fn follow(track: &Track, truck: &Place, shift: f32, pace: f32) -> Vec3 {
    let speed = truck.speed();
    let reach = 3.4 + 0.4 * speed.max(0.0);
    let ahead = track.on(truck.station, (reach / track.step) as isize);
    let station = track.stations[ahead];
    // Across the lane at a shallow angle, or it swings past the line.
    let most = 0.3 * reach;
    let side = (station.line + shift).clamp(truck.side - most, truck.side + most);
    let side = side.clamp(-ROOM, ROOM);
    let to = station.at + station.left() * side;
    let nose = truck.turn * Vec3::Z;
    let nose = Vec2::new(nose.x, nose.z).normalize_or(station.along);
    let axle = Vec2::new(truck.at.x, truck.at.z) - nose * HALF_BASE;
    let way = to - axle;
    let left = Vec2::new(nose.y, -nose.x);
    // The circle through the rear axle that leads there.
    let bend = 2.0 * way.dot(left) / way.length_squared().max(1.0);
    let behind = way.dot(nose) < 0.0;
    let angle = if behind {
        way.dot(left).signum()
    } else {
        (WHEELBASE * bend).atan()
    };
    // It answers a little late.
    let soon = track.on(truck.station, (speed.max(0.0) * 0.12 / track.step) as isize);
    let best = track.stations[soon].speed * pace;
    let goal = if behind { 3.0 } else { best };
    rig::hold(&RACE, speed, angle, goal)
}

/// Where to go to get past the nearest truck that is in the way or beside, in meters to the left
/// of the middle, and at which share of the best speed at most.
pub fn pass(track: &Track, own: &Place, others: &[Place]) -> Option<(f32, f32)> {
    let station = track.stations[own.station];
    let (gap, other) = others
        .iter()
        .map(|other| (other.gone - own.gone, other))
        .filter(|(gap, _)| (-3.8..EYE).contains(gap))
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))?;
    let closing = own.speed() - other.speed();
    let lean = own.side - other.side;
    // Behind one that is as quick there is nothing to gain, and in a sharp turn the way around
    // is too long.
    let after = track.stations[track.on(own.station, (AHEAD / track.step) as isize)];
    let slow = station.speed.min(after.speed) < BRISK;
    if gap > 4.6 && (closing < 0.3 && lean.abs() < 1.4 || slow) {
        return (gap < 6.4 && closing > 0.0)
            .then(|| (station.line, (other.speed() + 0.4) / station.speed));
    }
    // On the side with more room, unless this one is on a side already.
    let left = if lean.abs() > 0.9 {
        lean > 0.0
    } else {
        other.side < station.line
    };
    let beside = |left: bool| other.side + if left { ABREAST } else { -ABREAST };
    // There is no changing sides once they are abreast.
    let left = left ^ (beside(left).abs() > ROOM + 0.5 && gap.abs() > 4.4);
    // No further out than it takes, and on the quickest line if that is clear.
    let side = match left {
        true => beside(left).max(station.line),
        false => beside(left).min(station.line),
    };
    // Not into its tail.
    let blocked = lean.abs() < 1.9 && (0.0..5.6).contains(&gap) && closing > 0.0;
    let most = match blocked {
        true => (other.speed() + 0.4).max(2.5) / station.speed,
        false => f32::MAX,
    };
    Some((side.clamp(-ROOM, ROOM), most))
}

/// A rival's driver.
pub struct Driver {
    /// How good it is, as a share of the best.
    pace: f32,
    /// How far from the quickest line it drives now.
    shift: f32,
    /// How far from it it likes to be.
    habit: f32,
    /// Until its next mistake, and until that is over.
    calm: f32,
    slip: f32,
    /// How it errs: how much too fast or slow, and how far off the line.
    fault: (f32, f32),
    still: f32,
    back: f32,
    dice: Dice,
}

impl Driver {
    pub fn new(order: usize, pace: f32) -> Self {
        let mut dice = Dice(0xBA_1A + order as u32 * 7919);
        Self {
            pace,
            shift: 0.0,
            habit: dice.spread(0.5),
            calm: 6.0 + dice.unit() * 6.0,
            slip: 0.0,
            fault: (0.0, 0.0),
            still: 0.0,
            back: 0.0,
            dice,
        }
    }

    /// How it holds the stick now.
    pub fn drive(&mut self, track: &Track, own: &Place, others: &[Place], dt: f32) -> Vec3 {
        self.err(dt);
        let speed = own.speed();
        if self.back > 0.0 {
            self.back -= dt;
            let to = follow(track, own, self.shift, 1.0);
            return Vec3::new(-to.x, 0.0, -1.0).clamp_length_max(1.0);
        }
        self.still = if speed.abs() < 0.6 {
            self.still + dt
        } else {
            0.0
        };
        if self.still > PATIENCE {
            self.still = 0.0;
            self.back = BACK;
        }

        let line = track.stations[own.station].line;
        let (mut want, mut pace) = (self.habit, self.pace);
        if self.slip > 0.0 {
            pace *= 1.0 + self.fault.0;
            want += self.fault.1;
        }
        if let Some((side, most)) = pass(track, own, others) {
            want = side - line;
            pace = pace.min(most);
        }
        let most = WEAVE * dt;
        self.shift += (want - self.shift).clamp(-most, most);
        follow(track, own, self.shift, pace)
    }

    /// Nobody drives without a slip. The best make fewer.
    fn err(&mut self, dt: f32) {
        if self.slip > 0.0 {
            self.slip -= dt;
            return;
        }
        self.calm -= dt;
        if self.calm < 0.0 {
            self.calm = 5.0 + self.dice.unit() * 9.0 * (0.5 + self.pace);
            self.slip = 0.7 + self.dice.unit() * 0.9;
            // Too fast into it at times, but more often a moment of doubt.
            let rash = self.dice.unit() < 0.3;
            let off = 0.2 + self.dice.unit() * 0.25;
            self.fault = (if rash { off } else { -off }, self.dice.spread(HALF * 0.45));
        }
    }
}
