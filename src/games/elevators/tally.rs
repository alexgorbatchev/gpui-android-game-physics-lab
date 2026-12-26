//! What the lifts achieve, in figures.

/// How much of a day one bar of the charts covers, in seconds, and how many there are.
pub const BIN: f64 = 900.0;
pub const BINS: usize = 96;

#[derive(Clone, Copy, Debug, Default)]
pub struct Bin {
    /// People who got into a lift, and the seconds they had waited, added up.
    pub boarded: u32,
    pub waited: f32,
}

#[derive(Clone, Debug)]
pub struct Tally {
    pub bins: Vec<Bin>,
    /// Those who got into a lift: how many, and what they waited, in seconds.
    pub boarded: u32,
    pub waited: f64,
    pub longest: f32,
    /// How many waited more than half a minute, and more than a minute.
    pub half: u32,
    pub whole: u32,
    /// Those who got out where they wanted to, and how long that took from the call.
    pub served: u32,
    pub took: f64,
    /// Those who gave up and walked, and those who took the stairs by choice.
    pub fled: u32,
    pub walked: u32,
    /// When people got into lifts of late, for how many the lifts carry in five minutes.
    recent: std::collections::VecDeque<f64>,
    /// The most in any five minutes.
    pub peak: u32,
    /// When a lift last left the lobby with people in it, and the time between two that did.
    left: Option<f64>,
    pub departures: u32,
    pub between: f64,
    /// In kilowatt hours: what the motors took, and what they gave back.
    pub used: f64,
    pub regained: f64,
    pub starts: u32,
    pub reopened: u32,
    /// How far all cars went, in meters.
    pub travelled: f64,
    /// Seconds that it all covers.
    pub time: f64,
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            bins: vec![Bin::default(); BINS],
            boarded: 0,
            waited: 0.0,
            longest: 0.0,
            half: 0,
            whole: 0,
            served: 0,
            took: 0.0,
            fled: 0,
            walked: 0,
            recent: Default::default(),
            peak: 0,
            left: None,
            departures: 0,
            between: 0.0,
            used: 0.0,
            regained: 0.0,
            starts: 0,
            reopened: 0,
            travelled: 0.0,
            time: 0.0,
        }
    }
}

impl Tally {
    /// Somebody got into a lift at `now`, after so many seconds.
    pub fn board(&mut self, now: f64, wait: f32) {
        self.boarded += 1;
        self.waited += f64::from(wait);
        self.longest = self.longest.max(wait);
        self.half += u32::from(wait > 30.0);
        self.whole += u32::from(wait > 60.0);
        let bin = &mut self.bins[(now / BIN) as usize % BINS];
        bin.boarded += 1;
        bin.waited += wait;
        self.recent.push_back(now);
        while self.recent.front().is_some_and(|&at| at < now - 300.0) {
            self.recent.pop_front();
        }
        self.peak = self.peak.max(self.recent.len() as u32);
    }

    pub fn arrive(&mut self, took: f64) {
        self.served += 1;
        self.took += took;
    }

    /// A lift left the lobby with people in it.
    pub fn depart(&mut self, now: f64) {
        // After a quiet spell, a new count begins.
        if let Some(gap) = self.left.map(|left| now - left).filter(|gap| *gap < 600.0) {
            self.departures += 1;
            self.between += gap;
        }
        self.left = Some(now);
    }

    /// `work` is in joules, below 0 when the load drives the motor. `regain` says whether the
    /// drive can use that.
    pub fn spend(&mut self, work: f64, regain: bool) {
        const HOUR: f64 = 3.6e6;
        if work > 0.0 {
            self.used += work / 0.82 / HOUR;
        } else if regain {
            self.regained -= work * 0.72 / HOUR;
        }
    }

    pub fn wait(&self) -> f32 {
        (self.waited / f64::from(self.boarded.max(1))) as f32
    }

    pub fn whole_trip(&self) -> f32 {
        (self.took / f64::from(self.served.max(1))) as f32
    }

    /// Seconds between two lifts that leave the lobby.
    pub fn interval(&self) -> f32 {
        (self.between / f64::from(self.departures.max(1))) as f32
    }

    /// How good the service was, up to 100. Lift makers call an average wait under 20 seconds
    /// excellent and one over 40 poor.
    pub fn points(&self) -> u32 {
        let all = (self.boarded + self.fled).max(1) as f32;
        let wait = (self.wait() - 10.0).max(0.0) * 1.3;
        let long = self.whole as f32 / all * 60.0;
        let fled = self.fled as f32 / all * 120.0;
        (100.0 - wait - long - fled).clamp(0.0, 100.0).round() as u32
    }

    pub fn grade(&self) -> &'static str {
        if self.boarded < 10 {
            return "–";
        }
        match self.points() {
            90.. => "A",
            78.. => "B",
            64.. => "C",
            45.. => "D",
            _ => "F",
        }
    }
}
