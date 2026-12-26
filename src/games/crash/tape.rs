//! Everything that happened of late, moment by moment, to go back to and look at.

use std::{collections::VecDeque, sync::Arc};

use bevy::math::{Quat, Vec3};

use crate::crumple::car::Shot;

/// How much of it there is at most, in seconds as watched.
const LONG: f32 = 45.0;

#[derive(Clone)]
pub struct Moment {
    /// By the clock of the scene, and in seconds as watched, which slow motion stretches.
    pub clock: f32,
    pub seen: f32,
    pub cars: Vec<Shot>,
    /// Where every body was. Shared across moments while rigid bodies do not move.
    pub bodies: Arc<Vec<(Vec3, Quat)>>,
    /// Where the hook of a winch was.
    pub hook: Vec3,
    /// How many tire marks there were.
    pub laid: usize,
    /// How fast the player's car went, in m/s, and what its gauges showed.
    pub speed: f32,
    pub gear: i8,
    pub rpm: f32,
}

/// Where in the past one looks.
#[derive(Clone, Copy, Debug)]
pub struct Past {
    /// In seconds as watched, now and before the last step.
    pub at: f32,
    from: f32,
    pub plays: bool,
}

#[derive(Default)]
pub struct Tape {
    moments: VecDeque<Moment>,
    pub past: Option<Past>,
    /// When something hit hard, in seconds as watched.
    pub knocks: Vec<f32>,
    /// Nothing moved in the last step.
    still: bool,
}

/// Two moments, and how far the picture is from the one to the other.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub from: &'a Moment,
    pub to: &'a Moment,
    pub part: f32,
}

impl View<'_> {
    pub fn clock(&self) -> f32 {
        self.from.clock + (self.to.clock - self.from.clock) * self.part
    }

    pub fn hook(&self) -> Vec3 {
        self.from.hook.lerp(self.to.hook, self.part)
    }

    /// Where a body was, or far below if it was not there yet.
    pub fn body(&self, k: usize) -> (Vec3, Quat) {
        let gone = (Vec3::NEG_Y * 500.0, Quat::IDENTITY);
        let Some(&to) = self.to.bodies.get(k) else {
            return gone;
        };
        let Some(&from) = self.from.bodies.get(k) else {
            return if self.part >= 1.0 { to } else { gone };
        };
        // What was put somewhere else did not travel there.
        if from.0.distance(to.0) > 4.0 {
            return if self.part < 0.5 { from } else { to };
        }
        (
            from.0.lerp(to.0, self.part),
            from.1.slerp(to.1, self.part).normalize(),
        )
    }
}

impl Tape {
    /// Adds a moment, unless nothing moved since the last one.
    pub fn add(&mut self, moment: Moment, moved: bool) {
        self.still = !moved && self.moments.len() > 1;
        if self.still {
            return;
        }
        self.moments.push_back(moment);
        while self.length() > LONG {
            self.moments.pop_front();
        }
        let start = self.start();
        self.knocks.retain(|&at| at > start);
    }

    pub fn last(&self) -> Option<&Moment> {
        self.moments.back()
    }

    pub fn first(&self) -> Option<&Moment> {
        self.moments.front()
    }

    fn start(&self) -> f32 {
        self.moments.front().map_or(0.0, |moment| moment.seen)
    }

    pub fn end(&self) -> f32 {
        self.moments.back().map_or(0.0, |moment| moment.seen)
    }

    pub fn length(&self) -> f32 {
        self.end() - self.start()
    }

    /// Where one looks, in seconds from its start.
    pub fn at(&self) -> f32 {
        self.past
            .map_or(self.length(), |past| past.at - self.start())
    }

    pub fn marks(&self) -> impl Iterator<Item = f32> {
        let start = self.start();
        self.knocks.iter().map(move |at| at - start)
    }

    /// Goes to `at` seconds from the start.
    pub fn wind(&mut self, at: f32, plays: bool) {
        let at = self.start() + at.clamp(0.0, self.length());
        self.past = Some(Past {
            at,
            from: at,
            plays,
        });
    }

    /// Goes to a little before the last hard knock and plays from there.
    pub fn replay(&mut self) {
        let last = self.knocks.last().map(|at| at - self.start() - 1.2);
        self.wind(last.unwrap_or(0.0), true);
    }

    /// Goes one moment on.
    pub fn next(&mut self) {
        if let Some(past) = self.past {
            let k = self
                .moments
                .partition_point(|moment| moment.seen <= past.at + 1e-4);
            if let Some(moment) = self.moments.get(k) {
                let at = moment.seen - self.start();
                self.wind(at, false);
            }
        }
    }

    /// Plays on for `dt` seconds as watched. At the end it is the present again.
    pub fn play(&mut self, dt: f32) {
        let end = self.end();
        if let Some(past) = &mut self.past {
            past.from = past.at;
            if past.plays {
                past.at += dt;
                if past.at >= end {
                    self.past = None;
                }
            }
        }
    }

    /// What to show. `blend` is how far the picture is from the last step but one to the last.
    pub fn view(&self, blend: f32) -> Option<View<'_>> {
        let count = self.moments.len();
        let Some(past) = self.past else {
            let to = self.moments.back()?;
            let from = match self.moments.get(count.saturating_sub(2)) {
                Some(from) if !self.still => from,
                _ => to,
            };
            return Some(View {
                from,
                to,
                part: blend.clamp(0.0, 1.0),
            });
        };
        let at = past.from + (past.at - past.from) * blend.clamp(0.0, 1.0);
        let k = self.moments.partition_point(|moment| moment.seen <= at);
        let (from, to) = (
            self.moments.get(k.saturating_sub(1))?,
            self.moments.get(k.min(count - 1))?,
        );
        let long = to.seen - from.seen;
        Some(View {
            from,
            to,
            part: if long > 1e-6 {
                ((at - from.seen) / long).clamp(0.0, 1.0)
            } else {
                1.0
            },
        })
    }
}
