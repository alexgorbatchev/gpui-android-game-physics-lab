//! What the damage to a car costs to put right.

use crate::crumple::{
    car::Car,
    lattice::{Class, lattice},
    shell::Owner,
};

/// What the car is worth, in dollars. Nobody mends one for more.
pub const WORTH: u32 = 64_000;

/// Parts by name, the most each costs, and what is on it.
pub fn bill(car: &Car) -> Vec<(&'static str, u32)> {
    let lattice = lattice();
    /// The share of a part that is bent when all of it must be replaced.
    const RUINED: f32 = 0.42;
    let bent = |part: &dyn Fn(usize) -> bool| {
        let (mut sum, mut count) = (0.0, 0.0_f32);
        for k in (0..lattice.nodes.len()).filter(|&k| part(k)) {
            // Paint alone costs something.
            sum += (car.worn[k] - 0.02).max(0.0) + 0.03 * car.scratched[k];
            count += 1.0;
        }
        (sum / count.max(1.0) / RUINED).min(1.0)
    };
    let of = |owner: Owner| {
        move |k: usize| {
            let node = &lattice.nodes[k];
            node.owner == owner && node.class != Class::Glass
        }
    };
    let class = |all: &'static [Class]| {
        move |k: usize| {
            let node = &lattice.nodes[k];
            node.owner == Owner::Frame && all.contains(&node.class)
        }
    };
    let glass = |front: bool| {
        let panes = (0..lattice.nodes.len()).filter(|&k| {
            let node = &lattice.nodes[k];
            let ahead = node.owner == Owner::Frame && node.at.z > 0.2;
            node.class == Class::Glass && ahead == front
        });
        let (mut broken, mut count) = (0.0, 0.0_f32);
        for k in panes {
            broken += f32::from(car.cracked[k] > 0.0);
            count += 1.0;
        }
        (broken * 2.5 / count.max(1.0)).min(1.0)
    };
    let hung = car.wheels.iter().map(|wheel| {
        if wheel.lost {
            1.0
        } else {
            (wheel.toe.abs() / 0.16).min(1.0)
        }
    });
    // It sags a little in its mounts.
    let shoved = (car.shoved() - 0.045).max(0.0) / 0.2;
    let all = [
        ("front end", 9_800.0, bent(&of(Owner::Nose))),
        ("rear end", 8_600.0, bent(&of(Owner::Tail))),
        (
            "doors",
            7_400.0,
            (bent(&of(Owner::DoorLeft)) + bent(&of(Owner::DoorRight))) / 2.0,
        ),
        (
            "frame",
            21_000.0,
            bent(&class(&[Class::Floor, Class::Rail, Class::Wall])),
        ),
        ("roof and pillars", 6_200.0, bent(&class(&[Class::Sheet]))),
        (
            "motor",
            12_500.0,
            if car.runs { shoved.min(0.6) } else { 1.0 },
        ),
        ("windshield", 1_300.0, glass(true)),
        ("windows", 1_700.0, glass(false)),
        ("wheels", 7_600.0, hung.sum::<f32>() / 4.0),
        ("airbags", 4_100.0, f32::from(car.jolt > 20.0)),
    ];
    all.into_iter()
        .map(|(name, most, share)| (name, (most * share / 10.0).round() as u32 * 10))
        .filter(|&(_, cost)| cost > 0)
        .collect()
}

pub fn sum(bill: &[(&'static str, u32)]) -> u32 {
    bill.iter().map(|(_, cost)| cost).sum::<u32>().min(WORTH)
}

/// An amount as people write it.
pub fn dollars(amount: u32) -> String {
    match amount / 1000 {
        0 => format!("${amount}"),
        thousands => format!("${thousands},{:03}", amount % 1000),
    }
}
