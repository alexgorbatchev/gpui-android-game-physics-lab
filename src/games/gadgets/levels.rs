//! The machines to finish, from the first ball to the longest chain. Each part gets a level
//! that needs little else before others count on it.

use super::{
    parts::{
        Kind::{self, *},
        Spot,
    },
    run::Goal,
};

pub struct Level {
    pub goal: Goal,
    /// What to do.
    pub ask: &'static str,
    /// What is new here, until the player has placed something.
    pub lesson: &'static str,
    /// Whether there is a front plane as well.
    pub deep: bool,
    pub fixed: &'static [Spot],
    /// What the player gets. Some of it may be of no use.
    pub tray: &'static [Kind],
    /// One way to win, with as few parts as it takes.
    pub answer: &'static [Spot],
}

const fn at(kind: Kind, x: i8, y: i8, turn: u8) -> Spot {
    Spot::new(kind, x, y, turn)
}

pub const NAMES: [&str; 18] = [
    "Roll on",
    "There and back",
    "Over the wall",
    "Fall in line",
    "High striker",
    "Up and away",
    "Moving on",
    "Slide",
    "Give and take",
    "Jump start",
    "Next door",
    "Slow burn",
    "Attraction",
    "Countdown",
    "Second wind",
    "Both sides",
    "Rude awakening",
    "The whole works",
];

pub const LEVELS: [Level; NAMES.len()] = [
    Level {
        goal: Goal::Land(Bowling),
        ask: "Get the bowling ball into the basket.",
        lesson: "Drag the ramp under the ball, then tap Run.",
        deep: false,
        fixed: &[at(Bowling, -4, 14, 0), at(Basket, 2, 0, 0)],
        tray: &[Ramp],
        answer: &[at(Ramp, -4, 8, 0)],
    },
    Level {
        goal: Goal::Land(Bowling),
        ask: "Get the bowling ball into the basket.",
        lesson: "Tap a part to choose it, and again to turn it.",
        deep: false,
        fixed: &[at(Bowling, 6, 16, 0), at(Basket, -5, 0, 0)],
        tray: &[Ramp, Ramp],
        answer: &[at(Ramp, 6, 12, 1), at(Ramp, 1, 6, 1)],
    },
    Level {
        goal: Goal::Land(Tennis),
        ask: "Get the tennis ball over the wall.",
        lesson: "A trampoline can lean. Drag beside the board to look around.",
        deep: false,
        fixed: &[
            at(Tennis, -5, 16, 0),
            at(Wall(5), 1, 0, 0),
            at(Basket, 5, 0, 0),
        ],
        tray: &[Trampoline, Ramp],
        answer: &[at(Trampoline, -5, 3, 1)],
    },
    Level {
        goal: Goal::Light,
        ask: "Light the lamp.",
        lesson: "The red button gives it power, and dominoes pass a push along.",
        deep: false,
        fixed: &[
            at(Bowling, -5, 14, 0),
            at(Ramp, -4, 9, 2),
            at(Button, 7, 8, 2),
            at(Lamp, 4, 0, 0),
        ],
        tray: &[Dominoes, Dominoes],
        answer: &[at(Dominoes, 0, 8, 0), at(Dominoes, 4, 8, 0)],
    },
    Level {
        goal: Goal::Ring,
        ask: "Ring the bell.",
        lesson: "What falls on one end of a seesaw throws up what lies on the other.",
        deep: false,
        fixed: &[
            at(Bowling, 3, 16, 0),
            at(Iron, -1, 3, 0),
            at(Bell, -1, 9, 0),
            at(Wall(6), -3, 4, 0),
            at(Wall(6), 1, 4, 0),
        ],
        tray: &[Seesaw, Trampoline],
        answer: &[at(Seesaw, 1, 2, 0)],
    },
    Level {
        goal: Goal::Pop,
        ask: "Pop the balloon on the pins.",
        lesson: "The fan has power from the start.",
        deep: false,
        fixed: &[at(Balloon, -5, 1, 0), at(Pins, 5, 14, 2)],
        tray: &[Fan],
        answer: &[at(Fan, -7, 8, 0)],
    },
    Level {
        goal: Goal::Land(Bowling),
        ask: "Get the bowling ball into the basket.",
        lesson: "The arrows show which way a conveyor runs.",
        deep: false,
        fixed: &[at(Bowling, -7, 13, 0), at(Basket, 7, 0, 0)],
        tray: &[Belt, Belt, Ramp],
        answer: &[at(Belt, -5, 6, 0), at(Belt, 1, 6, 0)],
    },
    Level {
        goal: Goal::Wake,
        ask: "Wake the cat.",
        lesson: "A chute turns a fall into speed.",
        deep: false,
        fixed: &[
            at(Bowling, -7, 16, 0),
            at(Wall(3), -1, 0, 0),
            at(Cat, 3, 0, 0),
        ],
        tray: &[Chute, Ramp],
        answer: &[at(Chute, -6, 8, 0)],
    },
    Level {
        goal: Goal::Light,
        ask: "Light the lamp.",
        lesson: "A ball in one bucket pulls the other one up.",
        deep: false,
        fixed: &[
            at(Bowling, -5, 16, 0),
            at(Button, 1, 3, 0),
            at(Lamp, 5, 0, 0),
        ],
        tray: &[Ramp, Buckets],
        answer: &[at(Ramp, -4, 12, 2), at(Buckets, 3, 6, 0)],
    },
    Level {
        goal: Goal::Wake,
        ask: "Wake the cat.",
        lesson: "The spring goes off when something lands on its red plate.",
        deep: false,
        fixed: &[
            at(Bowling, -5, 16, 0),
            at(Ledge(3), 6, 9, 0),
            at(Cat, 6, 9, 0),
        ],
        tray: &[Spring, Trampoline],
        answer: &[at(Spring, -5, 3, 0)],
    },
    Level {
        goal: Goal::Land(Bowling),
        ask: "Get the ball from the back into the basket at the front.",
        lesson: "A passage leads there.",
        deep: true,
        fixed: &[at(Bowling, -4, 15, 0), at(Basket, 0, 0, 0).front()],
        tray: &[Ramp, Passage],
        answer: &[at(Ramp, -4, 11, 0), at(Passage, 0, 7, 0)],
    },
    Level {
        goal: Goal::Land(Iron),
        ask: "Get the iron ball into the basket.",
        lesson: "The button powers the burner, which burns rope.",
        deep: false,
        fixed: &[
            at(Bowling, 0, 15, 0),
            at(Button, 7, 0, 0),
            at(Hang(4), -4, 15, 0),
            at(Basket, -4, 0, 0),
        ],
        tray: &[Ramp, Burner, Trampoline],
        answer: &[at(Ramp, 1, 10, 0), at(Burner, -5, 12, 0)],
    },
    Level {
        goal: Goal::Land(Iron),
        ask: "Get the iron ball over the wall.",
        lesson: "A magnet bends its way.",
        deep: false,
        fixed: &[
            at(Iron, -5, 16, 0),
            at(Ramp, -5, 12, 0),
            at(Wall(3), 1, 0, 0),
            at(Basket, 4, 0, 0),
        ],
        tray: &[Magnet, Fan],
        answer: &[at(Magnet, 3, 7, 2)],
    },
    Level {
        goal: Goal::Launch,
        ask: "Launch the rocket.",
        lesson: "Its fuse needs a flame.",
        deep: false,
        fixed: &[
            at(Bowling, -5, 14, 0),
            at(Button, 3, 8, 2),
            at(Rocket, 5, 0, 0),
        ],
        tray: &[Ramp, Dominoes, Burner, Fan],
        answer: &[
            at(Ramp, -4, 9, 2),
            at(Dominoes, 0, 8, 0),
            at(Burner, 3, 0, 0),
        ],
    },
    Level {
        goal: Goal::Pop,
        ask: "Pop the balloon. It is stuck under the shelf.",
        lesson: "",
        deep: false,
        fixed: &[
            at(Bowling, -5, 16, 0),
            at(Button, 3, 11, 2),
            at(Balloon, -4, 1, 0),
            at(Ledge(4), -4, 4, 0),
            at(Pins, 4, 8, 0),
        ],
        tray: &[Ramp, Ramp, Dominoes, Fan, Magnet],
        answer: &[
            at(Ramp, -4, 12, 2),
            at(Dominoes, 0, 11, 0),
            at(Fan, -7, 2, 0),
        ],
    },
    Level {
        goal: Goal::Ring,
        ask: "Ring the bell at the back. The button is at the front.",
        lesson: "",
        deep: true,
        fixed: &[
            at(Bowling, -7, 16, 0),
            at(Ramp, -2, 4, 2).front(),
            at(Button, 5, 3, 2).front(),
            at(Hang(3), 5, 16, 0),
            at(Bell, 5, 6, 0),
        ],
        tray: &[Ramp, Passage, Dominoes, Burner, Trampoline],
        answer: &[
            at(Ramp, -6, 13, 2),
            at(Passage, -1, 8, 0),
            at(Dominoes, 2, 3, 0).front(),
            at(Burner, 4, 14, 0),
        ],
    },
    Level {
        goal: Goal::Wake,
        ask: "Wake the cat with the iron ball.",
        lesson: "",
        deep: false,
        fixed: &[
            at(Bowling, -7, 17, 0),
            at(Button, 0, 3, 0),
            at(Iron, 3, 15, 0),
            at(Ledge(2), 7, 7, 0),
            at(Cat, 7, 7, 0),
        ],
        tray: &[Ramp, Buckets, Belt, Spring, Chute],
        answer: &[
            at(Ramp, -6, 14, 2),
            at(Buckets, 2, 6, 0),
            at(Belt, 3, 15, 1),
            at(Spring, -5, 4, 0),
        ],
    },
    Level {
        goal: Goal::Land(Iron),
        ask: "Get the iron ball into the basket.",
        lesson: "",
        deep: true,
        fixed: &[
            at(Bowling, -7, 17, 0).front(),
            at(Ramp, -2, 6, 2),
            at(Button, 5, 5, 2),
            at(Hang(3), 7, 18, 0),
            at(Basket, 0, 0, 0),
        ],
        tray: &[Ramp, Passage, Dominoes, Burner, Belt, Fan, Trampoline],
        answer: &[
            at(Ramp, -6, 14, 2).front(),
            at(Passage, -1, 9, 1),
            at(Dominoes, 2, 5, 0),
            at(Burner, 6, 16, 0),
            at(Belt, 5, 2, 1),
        ],
    },
];
