//! The rooms, each furnished around the seats that people take. x goes away from the hall and
//! z to the viewer, and the front is open.

use bevy::math::{Vec3, vec3};

use super::kit::Skin;
use crate::games::elevators::{AISLE, BACK, FIRST, FRONT, GATE, Pose, Room, SLAB, STOREY, WING};

const WHITE: u32 = 0xf2f0ea;
const OAK: u32 = 0xb88a5a;
const WALNUT: u32 = 0x6e4a32;
const DARK: u32 = 0x2a2d33;
const STEEL: u32 = 0x9aa2aa;
const LEAF: u32 = 0x4f8a4a;
const DEEP: u32 = 0x356b3d;
const POT: u32 = 0xc97b4e;
const LAMP: u32 = 0xfff2d8;
const PANE: u32 = 0x9fc4dc;
const SCREEN: u32 = 0x9cd4ff;

/// Colors of the walls, the floor and what stands out in a room.
struct Tone {
    wall: u32,
    accent: u32,
    floor: u32,
}

fn tone(room: Room) -> Tone {
    let (wall, accent, floor) = match room {
        Room::Lobby => (0xe8e2d6, 0x8a5f3f, 0xd9d2c6),
        Room::Cafe => (0x3f5a52, 0xd9a45a, 0x9c6f48),
        Room::Office => (0xe6eaec, 0x3f7fa8, 0x7f8c96),
        Room::Flat => (0xefe2cf, 0xc86b4a, 0xb08558),
        Room::Hotel => (0xd8cbbe, 0x7a3b4b, 0x6a4d55),
        Room::Restaurant => (0x4a2f33, 0xe0b062, 0x5e4030),
        Room::Conference => (0xd8dde2, 0x2f4f7f, 0x4a5a70),
        Room::Gym => (0xdfe6e2, 0xe88a2e, 0x3c4046),
        Room::Terrace => (0xcfc8ba, 0x4f8a4a, 0xb99468),
    };
    Tone {
        wall,
        accent,
        floor,
    }
}

pub fn furnish(skin: &mut Skin, room: Room) {
    let Tone {
        wall,
        accent,
        floor,
    } = tone(room);
    let open = room == Room::Terrace;
    let ground = matches!(room, Room::Lobby | Room::Cafe);
    let high = if ground { FIRST } else { STOREY } - SLAB;
    let deep = (FRONT - BACK) / 2.0;
    let middle = (FRONT + BACK) / 2.0;
    // Where lamps hang: a row over the back half and one over the front.
    if open {
        for u in [1.4, 3.6, 5.8] {
            skin.lamps.push((vec3(u, 2.2, -1.4), 0.55));
            skin.lamps.push((vec3(u, 0.8, 3.9), 0.4));
        }
    } else {
        for u in [1.3, 3.6, 5.9] {
            for z in [-1.4, 2.2] {
                skin.lamps.push((vec3(u, high - 0.35, z), 0.62));
            }
        }
        skin.glow = 0.12;
    }
    // Floor, ceiling and back wall.
    let half = vec3(WING / 2.0, 0.0, deep);
    let at = vec3(WING / 2.0, 0.0, middle);
    skin.sheet(
        at + Vec3::Y * 0.012,
        Vec3::Z * half.z,
        Vec3::X * half.x,
        [6, 6],
        floor,
    );
    if !open {
        skin.sheet(
            at + Vec3::Y * (high - 0.01),
            Vec3::X * half.x,
            Vec3::Z * half.z,
            [6, 6],
            WHITE,
        );
        back(skin, room, high, wall, accent);
        side(skin, ground, high, wall);
        // Beside the door to the hall.
        let to = AISLE - GATE;
        let long = (to - BACK) / 2.0;
        let place = vec3(0.06, high / 2.0, BACK + long);
        skin.sheet(place, Vec3::Y * (high / 2.0), Vec3::Z * long, [4, 4], wall);
        skin.block(
            vec3(0.03, high / 2.0, BACK + long),
            vec3(0.03, high / 2.0, long),
            wall,
        );
        skin.block(vec3(0.03, high - 0.45, AISLE), vec3(0.03, 0.45, GATE), wall);
        let post = AISLE + GATE + 0.05;
        skin.block(
            vec3(0.03, high / 2.0, post),
            vec3(0.05, high / 2.0, 0.05),
            STEEL,
        );
    }
    match room {
        Room::Lobby => lobby(skin, high, accent),
        Room::Cafe => cafe(skin, high, accent),
        Room::Office => office(skin, high, accent),
        Room::Flat => flat(skin, high, accent),
        Room::Hotel => hotel(skin, high, accent),
        Room::Restaurant => restaurant(skin, high, accent),
        Room::Conference => conference(skin, high, accent),
        Room::Gym => gym(skin, high, accent),
        Room::Terrace => terrace(skin),
    }
}

/// The wall at the back, with a band of windows.
fn back(skin: &mut Skin, room: Room, high: f32, wall: u32, accent: u32) {
    let z = BACK + 0.05;
    let wide = WING / 2.0;
    skin.sheet(
        vec3(wide, high / 2.0, z),
        Vec3::X * wide,
        Vec3::Y * (high / 2.0),
        [7, 4],
        wall,
    );
    if matches!(room, Room::Lobby | Room::Cafe | Room::Restaurant) {
        // Wood, up to the height of a door.
        for k in 0..12 {
            let u = 0.4 + k as f32 * 0.58;
            skin.block(vec3(u, 1.25, z + 0.03), vec3(0.26, 1.22, 0.03), WALNUT);
        }
        return;
    }
    let bands: &[(f32, f32)] = match room {
        Room::Office => &[(3.6, 3.2)],
        Room::Hotel => &[(3.35, 0.5), (6.6, 0.45)],
        Room::Flat => &[(3.5, 0.8), (5.65, 0.75)],
        Room::Conference => &[],
        _ => &[(1.9, 1.3), (5.2, 1.3)],
    };
    for &(u, half) in bands {
        skin.block(
            vec3(u, 1.72, z + 0.02),
            vec3(half + 0.05, 0.78, 0.02),
            STEEL,
        );
        let panes = (half / 0.55).ceil() as usize;
        for k in 0..panes {
            let one = half / panes as f32;
            let at = vec3(u - half + one * (2 * k + 1) as f32, 1.72, z + 0.05);
            skin.lit(
                [
                    at + vec3(0.04 - one, -0.72, 0.0),
                    at + vec3(one - 0.04, -0.72, 0.0),
                    at + vec3(one - 0.04, 0.72, 0.0),
                    at + vec3(0.04 - one, 0.72, 0.0),
                ],
                Vec3::Z,
                PANE,
                Some(0.1),
            );
        }
    }
    skin.block(vec3(wide, 0.06, z + 0.02), vec3(wide, 0.06, 0.02), accent);
}

/// The outer wall, which is mostly glass, and glass is drawn apart.
fn side(skin: &mut Skin, ground: bool, high: f32, wall: u32) {
    let u = WING - 0.08;
    let (from, to) = (BACK, FRONT);
    let long = (to - from) / 2.0;
    let middle = (to + from) / 2.0;
    if ground {
        // With a way out to the street.
        let end = AISLE - GATE - 0.15;
        let long = (end - from) / 2.0;
        skin.block(vec3(u, 0.4, from + long), vec3(0.08, 0.4, long), wall);
        skin.block(vec3(u, 1.15, end), vec3(0.09, 1.15, 0.07), STEEL);
        skin.block(
            vec3(u, 1.15, AISLE + GATE + 0.15),
            vec3(0.09, 1.15, 0.07),
            STEEL,
        );
        skin.block(vec3(u, 2.36, AISLE), vec3(0.09, 0.07, GATE + 0.2), STEEL);
    } else {
        skin.block(vec3(u, 0.4, middle), vec3(0.08, 0.4, long), wall);
    }
    skin.block(vec3(u, high - 0.12, middle), vec3(0.08, 0.12, long), wall);
    for k in 0..5 {
        let z = from + 0.06 + k as f32 / 4.0 * (to - from - 0.12);
        if ground && (z - AISLE).abs() < GATE {
            continue;
        }
        skin.block(vec3(u, high / 2.0, z), vec3(0.05, high / 2.0, 0.05), STEEL);
    }
}

/// A strip of light under the ceiling.
fn strip(skin: &mut Skin, at: Vec3, half: Vec3) {
    skin.block(at + Vec3::Y * 0.04, half + vec3(0.03, 0.02, 0.03), STEEL);
    skin.lamp(at, vec3(half.x, 0.015, half.z), LAMP);
}

/// A lamp on a wire.
fn pendant(skin: &mut Skin, at: Vec3, high: f32, color: u32) {
    skin.rod(at, vec3(at.x, high, at.z), 0.01, 4, DARK);
    skin.taper(
        at + Vec3::Y * 0.12,
        at - Vec3::Y * 0.08,
        [0.06, 0.2],
        8,
        color,
    );
    skin.lamp(at - Vec3::Y * 0.1, vec3(0.11, 0.02, 0.11), LAMP);
}

/// A lamp that stands on the floor.
fn standard(skin: &mut Skin, at: Vec3) {
    skin.taper(at, at + Vec3::Y * 0.03, [0.16, 0.16], 8, DARK);
    skin.rod(at, at + Vec3::Y * 1.45, 0.015, 4, DARK);
    let shade = [
        (at + Vec3::Y * 1.4, Vec3::X * 0.2, Vec3::Z * -0.2),
        (at + Vec3::Y * 1.7, Vec3::X * 0.13, Vec3::Z * -0.13),
    ];
    skin.loft(&shade, 8, LAMP, 1.0);
}

fn plant(skin: &mut Skin, at: Vec3, high: f32) {
    let pot = high * 0.28;
    skin.taper(at, at + Vec3::Y * pot, [pot * 0.42, pot * 0.58], 8, POT);
    for (k, way) in [(0.0, 0.1), (2.1, 0.35), (4.2, 0.55)]
        .into_iter()
        .enumerate()
    {
        let (turn, up) = way;
        let out = Vec3::new(f32::cos(turn), 0.0, f32::sin(turn)) * high * 0.1;
        let size = high * (0.24 - 0.03 * k as f32);
        let place = at + out + Vec3::Y * (pot + size * 0.8 + high * up * 0.6);
        let color = if k % 2 == 0 { LEAF } else { DEEP };
        skin.blob(place, vec3(size, size * 1.25, size), 5, 7, color, 0.25);
    }
}

/// A chair at a table, which faces the way of the seat.
fn chair(skin: &mut Skin, at: Vec3, face: f32, color: u32) {
    let ahead = Vec3::new(face.sin(), 0.0, face.cos());
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let seat = at + Vec3::Y * 0.43;
    skin.brick(
        seat,
        [side * 0.21, Vec3::Y * 0.03, ahead * 0.21],
        color,
        None,
    );
    skin.brick(
        seat - ahead * 0.21 + Vec3::Y * 0.26,
        [side * 0.2, Vec3::Y * 0.2, ahead * 0.02],
        color,
        None,
    );
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let foot = at + side * 0.18 * a + ahead * 0.18 * b;
        skin.rod(foot, foot + Vec3::Y * 0.42, 0.013, 4, DARK);
    }
}

/// One on wheels.
fn swivel(skin: &mut Skin, at: Vec3, face: f32, color: u32) {
    let ahead = Vec3::new(face.sin(), 0.0, face.cos());
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    for k in 0..5 {
        let way = k as f32 * std::f32::consts::TAU / 5.0;
        let foot = Vec3::new(way.cos(), 0.0, way.sin()) * 0.24;
        skin.rod(
            at + Vec3::Y * 0.08,
            at + foot + Vec3::Y * 0.04,
            0.018,
            4,
            DARK,
        );
    }
    skin.rod(at, at + Vec3::Y * 0.42, 0.025, 5, STEEL);
    let seat = at + Vec3::Y * 0.44;
    skin.brick(
        seat,
        [side * 0.23, Vec3::Y * 0.035, ahead * 0.22],
        color,
        None,
    );
    skin.brick(
        seat - ahead * 0.24 + Vec3::Y * 0.34,
        [side * 0.2, Vec3::Y * 0.26, ahead * 0.025],
        color,
        None,
    );
}

fn table(skin: &mut Skin, at: Vec3, half: f32, color: u32) {
    skin.taper(at, at + Vec3::Y * 0.03, [half * 0.5; 2], 8, DARK);
    skin.rod(at, at + Vec3::Y * 0.7, 0.03, 5, DARK);
    let top = [
        (at + Vec3::Y * 0.7, Vec3::X * half, Vec3::Z * -half),
        (at + Vec3::Y * 0.74, Vec3::X * half, Vec3::Z * -half),
    ];
    skin.loft(&top, 12, color, 0.45);
    skin.block(at + vec3(0.1, 0.76, 0.05), vec3(0.09, 0.012, 0.09), WHITE);
    skin.rod(
        at + vec3(-0.12, 0.74, -0.06),
        at + vec3(-0.12, 0.87, -0.06),
        0.03,
        6,
        PANE,
    );
}

fn shelf(skin: &mut Skin, at: Vec3, wide: f32, high: f32, color: u32) {
    let middle = at + Vec3::Y * high / 2.0;
    skin.block(
        middle - Vec3::Z * 0.13,
        vec3(wide / 2.0, high / 2.0, 0.015),
        color,
    );
    for end in [-1.0, 1.0] {
        let at = middle + Vec3::X * end * wide / 2.0;
        skin.block(at, vec3(0.02, high / 2.0, 0.15), color);
    }
    let rows = (high / 0.38) as usize;
    let books = [0xc04f3a, 0x3f7fa8, 0xe0c070, 0x4f8a4a, 0xe8e2d6, 0x7a3b4b];
    for row in 0..=rows {
        let y = row as f32 / rows as f32 * high;
        skin.block(at + Vec3::Y * y, vec3(wide / 2.0, 0.015, 0.15), color);
        if row == rows {
            break;
        }
        let mut u = -wide / 2.0 + 0.06;
        let mut k = row * 5;
        while u < wide / 2.0 - 0.1 {
            k += 1;
            let thick = 0.025 + (k * 7 % 5) as f32 * 0.008;
            let tall = 0.1 + (k * 11 % 6) as f32 * 0.012;
            if k % 7 != 0 {
                let place = at + vec3(u + thick, y + tall + 0.015, -0.01);
                skin.block(place, vec3(thick, tall, 0.09), books[k % books.len()]);
            }
            u += thick * 2.0 + 0.008;
        }
    }
}

fn picture(skin: &mut Skin, at: Vec3, half: Vec3, colors: [u32; 3]) {
    skin.block(at, half + vec3(0.03, 0.03, 0.0), DARK);
    skin.block(at + Vec3::Z * 0.01, half, colors[0]);
    let low = at + vec3(-half.x * 0.3, -half.y * 0.35, 0.02);
    skin.block(low, vec3(half.x * 0.7, half.y * 0.4, half.z), colors[1]);
    let sun = at + vec3(half.x * 0.4, half.y * 0.35, 0.025);
    skin.block(sun, vec3(half.x * 0.22, half.y * 0.25, half.z), colors[2]);
}

fn rug(skin: &mut Skin, at: Vec3, half: [f32; 2], color: u32, edge: u32) {
    skin.block(at + Vec3::Y * 0.02, vec3(half[0], 0.012, half[1]), edge);
    skin.block(
        at + Vec3::Y * 0.026,
        vec3(half[0] - 0.12, 0.012, half[1] - 0.12),
        color,
    );
}

fn bed(skin: &mut Skin, at: Vec3, half: f32, cover: u32, head: u32) {
    let far = BACK + 0.12;
    let near = -0.8;
    let (long, middle) = ((near - far) / 2.0, (near + far) / 2.0);
    skin.block(vec3(at.x, 0.17, middle), vec3(half, 0.12, long), head);
    skin.block(
        vec3(at.x, 0.38, middle),
        vec3(half - 0.03, 0.1, long - 0.03),
        WHITE,
    );
    skin.block(
        vec3(at.x, 0.44, middle + long * 0.3),
        vec3(half, 0.07, long * 0.7),
        cover,
    );
    skin.block(
        vec3(at.x, 0.62, far + 0.02),
        vec3(half + 0.05, 0.5, 0.04),
        head,
    );
}

fn sofa(skin: &mut Skin, at: Vec3, wide: f32, face: f32, color: u32) {
    let ahead = Vec3::new(face.sin(), 0.0, face.cos());
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let brick = |skin: &mut Skin, at: Vec3, x: f32, y: f32, z: f32| {
        skin.brick(at, [side * x, Vec3::Y * y, ahead * z], color, None);
    };
    brick(skin, at + Vec3::Y * 0.22, wide / 2.0, 0.18, 0.38);
    brick(
        skin,
        at + Vec3::Y * 0.55 - ahead * 0.32,
        wide / 2.0,
        0.28,
        0.1,
    );
    for end in [-1.0, 1.0] {
        let arm = at + side * (wide / 2.0 + 0.06) * end + Vec3::Y * 0.3;
        brick(skin, arm, 0.09, 0.28, 0.4);
    }
}

fn office(skin: &mut Skin, high: f32, accent: u32) {
    for z in [-1.4, 2.4] {
        for u in [1.9, 5.3] {
            strip(skin, vec3(u, high - 0.08, z), vec3(1.2, 0.0, 0.09));
        }
    }
    let seats = Room::Office.seats();
    // Two rows of desks, back to back, with screens between them.
    for seat in seats.iter().take(4) {
        let u = seat.at.x;
        let z = -1.32;
        skin.block(vec3(u, 0.73, z), vec3(0.72, 0.02, 0.36), OAK);
        for end in [-0.66, 0.66] {
            skin.block(vec3(u + end, 0.36, z), vec3(0.02, 0.36, 0.32), WHITE);
        }
        skin.block(vec3(u, 0.98, z), vec3(0.72, 0.17, 0.012), accent);
        for way in [-1.0, 1.0] {
            let at = vec3(u + 0.05 * way, 1.0, z + 0.14 * way);
            skin.block(at, vec3(0.27, 0.16, 0.012), DARK);
            skin.lit(
                [
                    at + vec3(-0.25, -0.14, 0.014 * way),
                    at + vec3(0.25, -0.14, 0.014 * way),
                    at + vec3(0.25, 0.14, 0.014 * way),
                    at + vec3(-0.25, 0.14, 0.014 * way),
                ],
                Vec3::Z * way,
                SCREEN,
                Some(0.85),
            );
            skin.block(
                vec3(u, 0.755, z + 0.27 * way),
                vec3(0.2, 0.008, 0.06),
                WHITE,
            );
        }
    }
    let colors = [accent, 0x3a404a, 0xd06a3a];
    for (k, seat) in seats.iter().enumerate().take(8) {
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        swivel(skin, at, seat.face, colors[k % 2]);
    }
    // A place to meet at the front.
    rug(skin, vec3(2.3, 0.0, 3.4), [1.7, 0.6], 0xb7c4cc, accent);
    table(skin, vec3(2.3, 0.0, 3.4), 0.42, WHITE);
    chair(skin, vec3(1.4, 0.0, 3.4), seats[8].face, colors[2]);
    chair(skin, vec3(3.2, 0.0, 3.4), seats[9].face, colors[2]);
    sofa(skin, vec3(5.6, 0.0, 3.72), 1.5, seats[10].face, accent);
    plant(skin, vec3(4.35, 0.0, 3.75), 1.25);
    plant(skin, vec3(0.4, 0.0, -2.5), 1.5);
    shelf(skin, vec3(6.75, 0.0, BACK + 0.25), 0.7, 1.9, WHITE);
}

fn flat(skin: &mut Skin, high: f32, accent: u32) {
    let seats = Room::Flat.seats();
    pendant(skin, vec3(1.85, high - 1.25, 3.4), high, accent);
    strip(skin, vec3(3.6, high - 0.06, -0.3), vec3(0.3, 0.0, 0.3));
    // Living room, bedroom behind a wall, and a kitchen.
    sofa(skin, vec3(1.75, 0.0, -2.35), 1.9, 0.0, accent);
    rug(skin, vec3(1.75, 0.0, -1.3), [1.2, 0.75], 0xe6d3b0, 0x9c5a40);
    skin.block(vec3(1.75, 0.32, -1.3), vec3(0.5, 0.025, 0.28), OAK);
    for end in [-0.42, 0.42] {
        skin.block(vec3(1.75 + end, 0.15, -1.3), vec3(0.02, 0.15, 0.22), DARK);
    }
    standard(skin, vec3(0.45, 0.0, -2.4));
    picture(
        skin,
        vec3(1.75, 1.75, BACK + 0.07),
        vec3(0.5, 0.32, 0.01),
        [0xe8d9b8, 0x4a788a, 0xe08a3e],
    );
    // The wall of the bedroom.
    skin.sheet(
        vec3(4.42, high / 2.0, -1.75),
        Vec3::Y * high / 2.0,
        Vec3::Z * 1.12,
        [3, 3],
        0xd9c3a4,
    );
    skin.block(
        vec3(4.36, high / 2.0, -1.75),
        vec3(0.05, high / 2.0, 1.12),
        0xefe2cf,
    );
    bed(skin, vec3(5.65, 0.0, -1.75), 0.85, 0x5a7f9a, WALNUT);
    for u in [5.25, 6.05] {
        skin.block(vec3(u, 0.52, BACK + 0.42), vec3(0.3, 0.06, 0.16), WHITE);
    }
    skin.block(vec3(4.68, 0.25, BACK + 0.35), vec3(0.18, 0.25, 0.2), OAK);
    skin.lamp(vec3(4.68, 0.66, BACK + 0.35), vec3(0.08, 0.1, 0.08), LAMP);
    skin.lamps.push((vec3(4.8, 0.9, -2.2), 0.3));
    // Where they eat, and the kitchen.
    table(skin, vec3(1.85, 0.0, 3.4), 0.5, OAK);
    chair(skin, vec3(1.0, 0.0, 3.4), seats[4].face, WHITE);
    chair(skin, vec3(2.7, 0.0, 3.4), seats[5].face, WHITE);
    let z = 3.78;
    skin.block(vec3(5.1, 0.42, z), vec3(1.5, 0.42, 0.28), 0xdce4e0);
    skin.block(vec3(5.1, 0.87, z), vec3(1.53, 0.025, 0.31), WALNUT);
    skin.block(vec3(4.6, 0.9, z), vec3(0.3, 0.012, 0.2), DARK);
    skin.block(vec3(5.6, 0.9, z), vec3(0.26, 0.012, 0.18), STEEL);
    skin.rod(
        vec3(5.6, 0.9, z + 0.2),
        vec3(5.6, 1.15, z + 0.1),
        0.015,
        5,
        STEEL,
    );
    skin.block(vec3(6.86, 0.9, 3.75), vec3(0.24, 0.9, 0.3), STEEL);
    plant(skin, vec3(3.6, 0.0, 3.8), 1.1);
    plant(skin, vec3(3.9, 0.0, -2.5), 0.9);
}

fn hotel(skin: &mut Skin, high: f32, accent: u32) {
    strip(skin, vec3(1.8, high - 0.06, 1.6), vec3(0.25, 0.0, 0.25));
    strip(skin, vec3(5.4, high - 0.06, 1.6), vec3(0.25, 0.0, 0.25));
    for u in [1.7, 5.3] {
        rug(skin, vec3(u, 0.0, -1.4), [1.35, 1.3], 0xb8977a, accent);
        bed(skin, vec3(u, 0.0, -1.75), 0.75, accent, WALNUT);
        for end in [-0.35, 0.35] {
            skin.block(
                vec3(u + end, 0.52, BACK + 0.42),
                vec3(0.27, 0.06, 0.16),
                WHITE,
            );
        }
        for end in [-1.0, 1.0] {
            let at = vec3(u + end, 0.0, BACK + 0.35);
            skin.block(at + Vec3::Y * 0.25, vec3(0.17, 0.25, 0.18), WALNUT);
            skin.lamp(at + Vec3::Y * 0.65, vec3(0.08, 0.1, 0.08), LAMP);
            skin.lamps.push((at + vec3(0.0, 0.9, 0.3), 0.3));
        }
        picture(
            skin,
            vec3(u, 1.7, BACK + 0.07),
            vec3(0.55, 0.28, 0.01),
            [0x2f4f5f, 0xd9a45a, 0xefe2cf],
        );
        // A desk with a mirror's back to the viewer.
        skin.block(vec3(u, 0.72, 3.9), vec3(0.8, 0.02, 0.24), WALNUT);
        for end in [-0.76, 0.76] {
            skin.block(vec3(u + end, 0.36, 3.9), vec3(0.02, 0.36, 0.22), WALNUT);
        }
        chair(skin, vec3(u, 0.0, 3.5), 0.0, accent);
        skin.rod(
            vec3(u + 0.55, 0.74, 3.9),
            vec3(u + 0.55, 1.0, 3.9),
            0.015,
            5,
            DARK,
        );
        skin.lamp(vec3(u + 0.55, 1.06, 3.9), vec3(0.09, 0.08, 0.09), LAMP);
    }
    // Between the two rooms.
    skin.sheet(
        vec3(3.62, high / 2.0, -1.0),
        Vec3::Y * high / 2.0,
        Vec3::Z * 1.85,
        [3, 4],
        0xd8cbbe,
    );
    skin.block(
        vec3(3.57, high / 2.0, -1.0),
        vec3(0.04, high / 2.0, 1.85),
        0xd8cbbe,
    );
    plant(skin, vec3(3.5, 0.0, 3.8), 1.2);
}

fn restaurant(skin: &mut Skin, high: f32, accent: u32) {
    let seats = Room::Restaurant.seats();
    for u in [1.45, 3.65, 5.85] {
        table(skin, vec3(u, 0.0, -1.6), 0.46, WHITE);
        pendant(skin, vec3(u, high - 1.2, -1.6), high, accent);
        skin.lamp(vec3(u, 0.8, -1.7), vec3(0.02, 0.05, 0.02), LAMP);
    }
    for u in [2.0, 5.0] {
        table(skin, vec3(u, 0.0, 3.4), 0.42, WHITE);
        pendant(skin, vec3(u, high - 1.1, 3.4), high, accent);
    }
    for seat in seats {
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        chair(skin, at, seat.face, 0x8a3f3a);
    }
    // Bottles on the wall.
    for row in 0..2 {
        let y = 1.75 + row as f32 * 0.42;
        skin.block(vec3(3.6, y, BACK + 0.2), vec3(2.6, 0.015, 0.1), OAK);
        for k in 0..26 {
            let u = 1.12 + k as f32 * 0.198;
            let color = [0x3f6a4a, 0x9a3a3a, accent, 0x5a7f9a][(k * 3 + row) % 4];
            let foot = vec3(u, y + 0.015, BACK + 0.2);
            skin.rod(foot, foot + Vec3::Y * 0.22, 0.03, 5, color);
        }
        skin.lamp(
            vec3(3.6, y - 0.03, BACK + 0.12),
            vec3(2.6, 0.008, 0.02),
            LAMP,
        );
    }
    plant(skin, vec3(3.5, 0.0, 3.8), 1.3);
    plant(skin, vec3(6.8, 0.0, 3.7), 1.4);
    plant(skin, vec3(0.45, 0.0, -2.5), 1.4);
}

fn conference(skin: &mut Skin, high: f32, accent: u32) {
    for z in [-1.4, 2.4] {
        strip(skin, vec3(2.6, high - 0.08, z), vec3(1.8, 0.0, 0.08));
    }
    for seat in Room::Conference.seats().iter().take(24) {
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        chair(skin, at, seat.face, accent);
    }
    // The screen hangs on the outer wall, and a speaker stands before it.
    let at = vec3(WING - 0.2, 1.75, -1.2);
    skin.block(at, vec3(0.03, 0.85, 1.4), DARK);
    skin.lit(
        [
            at + vec3(-0.035, -0.8, -1.35),
            at + vec3(-0.035, -0.8, 1.35),
            at + vec3(-0.035, 0.8, 1.35),
            at + vec3(-0.035, 0.8, -1.35),
        ],
        -Vec3::X,
        SCREEN,
        Some(0.8),
    );
    for (k, tall) in [0.25, 0.45, 0.35, 0.65].into_iter().enumerate() {
        let bar = at + vec3(-0.05, tall / 2.0 - 0.6, -0.8 + k as f32 * 0.5);
        skin.lamp(bar, vec3(0.005, tall / 2.0, 0.14), 0xff9a3e);
    }
    skin.block(vec3(5.9, 0.12, -1.0), vec3(0.75, 0.12, 1.6), WALNUT);
    skin.block(vec3(5.55, 0.75, 0.2), vec3(0.22, 0.52, 0.3), OAK);
    plant(skin, vec3(6.8, 0.0, 3.6), 1.6);
    plant(skin, vec3(5.6, 0.0, 3.8), 1.0);
}

fn gym(skin: &mut Skin, high: f32, accent: u32) {
    for z in [-1.4, 2.4] {
        strip(skin, vec3(3.6, high - 0.08, z), vec3(2.6, 0.0, 0.06));
    }
    for seat in Room::Gym
        .seats()
        .iter()
        .filter(|seat| seat.pose == Pose::Run)
    {
        // A treadmill.
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        skin.block(at + Vec3::Y * 0.09, vec3(0.4, 0.09, 0.85), DARK);
        skin.block(at + Vec3::Y * 0.185, vec3(0.27, 0.01, 0.8), 0x5a6068);
        for end in [-0.36, 0.36] {
            skin.rod(
                at + vec3(end, 0.15, 0.78),
                at + vec3(end, 1.3, 0.7),
                0.025,
                5,
                STEEL,
            );
        }
        skin.block(at + vec3(0.0, 1.32, 0.7), vec3(0.38, 0.14, 0.04), DARK);
        skin.lamp(at + vec3(0.0, 1.33, 0.655), vec3(0.2, 0.08, 0.004), accent);
    }
    // A bench with weights, and more of them on a rack.
    skin.block(vec3(5.9, 0.4, -1.75), vec3(0.2, 0.05, 0.6), accent);
    skin.block(vec3(5.9, 0.18, -1.75), vec3(0.06, 0.18, 0.5), DARK);
    for y in [0.45, 0.85] {
        skin.block(vec3(3.7, y, 3.95), vec3(1.4, 0.03, 0.14), DARK);
        for k in 0..7 {
            let u = 2.5 + k as f32 * 0.4;
            let at = vec3(u, y + 0.12, 3.95);
            skin.rod(at - Vec3::X * 0.13, at + Vec3::X * 0.13, 0.018, 5, STEEL);
            for end in [-0.12, 0.12] {
                let at = at + Vec3::X * end;
                skin.rod(at - Vec3::X * 0.03, at + Vec3::X * 0.03, 0.075, 8, DARK);
            }
        }
    }
    for end in [2.4, 5.0] {
        skin.block(vec3(end, 0.5, 3.95), vec3(0.03, 0.5, 0.14), DARK);
    }
    for (k, u) in [1.8, 5.6].into_iter().enumerate() {
        let color = [accent, 0x3f7fa8][k];
        skin.blob(vec3(u, 0.32, 2.75), Vec3::splat(0.32), 6, 10, color, 0.3);
    }
    plant(skin, vec3(0.5, 0.0, 3.7), 1.4);
}

fn lobby(skin: &mut Skin, high: f32, accent: u32) {
    let seats = Room::Lobby.seats();
    for u in [1.7, 4.7] {
        pendant(skin, vec3(u, high - 1.3, -1.9), high, 0xd9a45a);
        pendant(skin, vec3(u, high - 1.5, 2.9), high, 0xd9a45a);
    }
    // The desk, with whoever is on duty behind it.
    skin.block(vec3(1.7, 0.52, -1.75), vec3(0.95, 0.52, 0.22), accent);
    skin.block(vec3(1.7, 1.06, -1.72), vec3(1.05, 0.03, 0.3), WHITE);
    skin.lamp(vec3(1.7, 0.1, -1.52), vec3(0.9, 0.015, 0.01), LAMP);
    skin.block(vec3(2.1, 1.25, -1.8), vec3(0.2, 0.13, 0.012), DARK);
    sofa(skin, vec3(4.7, 0.0, -2.3), 2.5, 0.0, 0x4a6f7f);
    rug(skin, vec3(4.7, 0.0, -1.3), [1.6, 0.7], 0xc9b89a, accent);
    skin.block(vec3(4.7, 0.28, -1.2), vec3(0.45, 0.03, 0.25), WALNUT);
    skin.block(vec3(4.7, 0.13, -1.2), vec3(0.3, 0.13, 0.15), DARK);
    for seat in &seats[4..] {
        let at = vec3(seat.at.x, 0.0, seat.at.y + 0.08);
        sofa(skin, at, 0.6, seat.face, 0xb86a44);
    }
    plant(skin, vec3(3.0, 0.0, -2.4), 1.7);
    plant(skin, vec3(6.7, 0.0, -2.4), 2.0);
    plant(skin, vec3(4.2, 0.0, 3.8), 1.4);
    plant(skin, vec3(0.5, 0.0, 3.8), 1.6);
}

fn cafe(skin: &mut Skin, high: f32, accent: u32) {
    let seats = Room::Cafe.seats();
    for u in [1.5, 3.7] {
        table(skin, vec3(u, 0.0, -1.5), 0.4, OAK);
        pendant(skin, vec3(u, high - 1.7, -1.5), high, accent);
    }
    for u in [1.9, 4.5] {
        table(skin, vec3(u, 0.0, 3.4), 0.4, OAK);
        pendant(skin, vec3(u, high - 1.7, 3.4), high, accent);
    }
    for seat in &seats[1..] {
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        chair(skin, at, seat.face, accent);
    }
    // The counter, with a machine and cakes.
    skin.block(vec3(6.1, 0.5, -1.85), vec3(0.85, 0.5, 0.22), 0x2f443e);
    skin.block(vec3(6.1, 1.02, -1.85), vec3(0.9, 0.025, 0.27), OAK);
    skin.block(vec3(6.65, 1.24, -1.9), vec3(0.24, 0.2, 0.17), STEEL);
    for k in 0..4 {
        let at = vec3(5.4 + k as f32 * 0.2, 1.1, -1.8);
        let color = [0xe8c0a0, 0x7a4a32, 0xe07a8a, 0xf0e0b0][k];
        skin.rod(at - Vec3::Y * 0.05, at + Vec3::Y * 0.03, 0.07, 8, color);
    }
    shelf(skin, vec3(6.1, 1.4, BACK + 0.25), 1.6, 0.8, OAK);
    plant(skin, vec3(4.85, 0.0, -2.5), 1.5);
    plant(skin, vec3(6.75, 0.0, 3.7), 1.5);
}

fn terrace(skin: &mut Skin) {
    // Boards.
    for k in 0..24 {
        let z = BACK + 0.15 + k as f32 * 0.295;
        let color = if k % 2 == 0 { 0xb99468 } else { 0xab865c };
        skin.block(
            vec3(WING / 2.0, 0.02, z),
            vec3(WING / 2.0, 0.015, 0.138),
            color,
        );
    }
    for seat in Room::Terrace.seats().iter().take(4) {
        // Loungers.
        let at = vec3(seat.at.x, 0.0, seat.at.y);
        skin.block(at + Vec3::Y * 0.36, vec3(0.32, 0.05, 0.75), WHITE);
        skin.brick(
            at + vec3(0.0, 0.58, -0.62),
            [
                Vec3::X * 0.32,
                vec3(0.0, 0.26, -0.18),
                vec3(0.0, 0.03, 0.04),
            ],
            WHITE,
            None,
        );
        for end in [-0.6, 0.6] {
            skin.block(at + vec3(0.0, 0.16, end), vec3(0.28, 0.16, 0.03), OAK);
        }
    }
    for (k, u) in [1.95, 4.95].into_iter().enumerate() {
        // Parasols.
        let foot = vec3(u, 0.0, -2.1);
        skin.rod(foot, foot + Vec3::Y * 2.5, 0.03, 6, WHITE);
        let color = [0xe07a3e, 0x3f8a9a][k];
        skin.taper(
            foot + Vec3::Y * 2.15,
            foot + Vec3::Y * 2.65,
            [1.25, 0.05],
            8,
            color,
        );
    }
    for u in [0.6, 6.6] {
        skin.block(vec3(u, 0.3, -2.55), vec3(0.4, 0.3, 0.25), 0x8f8678);
        plant(skin, vec3(u, 0.4, -2.55), 1.4);
    }
    // Long boxes of green along the front, low enough to look over.
    skin.block(vec3(3.6, 0.2, 4.02), vec3(3.4, 0.2, 0.14), 0x8f8678);
    for k in 0..12 {
        let u = 0.5 + k as f32 * 0.565;
        let color = if k % 3 == 0 { DEEP } else { LEAF };
        skin.blob(vec3(u, 0.5, 4.02), vec3(0.3, 0.2, 0.16), 4, 6, color, 0.2);
    }
    skin.lamp(vec3(3.6, 0.42, 3.86), vec3(3.4, 0.012, 0.01), LAMP);
}
