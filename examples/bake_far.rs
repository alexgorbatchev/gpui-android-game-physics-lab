//! Thins out the shell that `bake_car.rs` made, for scenes with so many cars that each one is
//! small: `cargo run --release --example bake_far -- assets/car`.
//!
//! It keeps corners of the shell and drops the others, so what a corner hangs on stays the same.

use bevy::math::{Vec3, vec3};
use gpui_android_game_physics_lab::crumple::{
    make::Make,
    shell::{Finish, shell, write_far},
};
use meshopt::{SimplifyOptions, VertexDataAdapter, simplify_with_attributes_and_locks};

fn main() {
    let out = std::env::args().nth(1).expect("the folder to write to");
    for make in Make::ALL {
        thin(
            make,
            &format!("{out}/{}-far.bin", make.name().to_lowercase()),
        );
    }
}

fn thin(make: Make, out: &str) {
    let mut counts = [0, 0];
    let pieces = shell(make).iter().map(|piece| {
        // Flat metal would lose all corners that a dent needs, so it is simplified as if it had
        // waves. They depend on the place only, or parts that meet would come apart.
        const WAVE: f32 = std::f32::consts::TAU / 0.34;
        let interior = matches!(
            piece.finish,
            Finish::Cabin | Finish::Leather | Finish::Mechanical | Finish::Plastic
        );
        let deep = if piece.rolls() || interior || piece.finish == Finish::Windshield {
            0.0
        } else {
            0.004
        };
        let waves = |at: Vec3| {
            at + deep
                * vec3(
                    ((at.y + at.z) * WAVE).sin(),
                    ((at.z - at.x) * WAVE).sin(),
                    ((at.x + at.y) * WAVE).sin(),
                )
        };
        let points: Vec<[f32; 3]> = piece
            .points
            .iter()
            .map(|&at| waves(at).to_array())
            .collect();
        let error = match piece.finish {
            Finish::Windshield => 0.014,
            Finish::Paint | Finish::Glass | Finish::Headlight | Finish::Lens => 0.016,
            Finish::Trim | Finish::Brakelight => 0.018,
            Finish::Rim => 0.028,
            Finish::Rubber => 0.03,
            Finish::Radiator => 0.02,
            Finish::Cabin | Finish::Leather | Finish::Mechanical => 0.08,
            _ => 0.045,
        };
        let indices = if error > 0.0 {
            let bytes = meshopt::typed_to_bytes(&points);
            let adapter = VertexDataAdapter::new(bytes, 12, 0).expect("points");
            let mut reached = 0.0;
            // How each corner is lit counts too: a normal or a shade that is off by one is as bad
            // as a corner that is off by this many meters. Less would leave stains on flat sides.
            const LOOK: f32 = 0.4;
            let look = piece.normals.iter().zip(&piece.shade);
            let look: Vec<f32> = look
                .flat_map(|(normal, &shade)| [normal.x, normal.y, normal.z, shade])
                .collect();
            simplify_with_attributes_and_locks(
                &piece.indices,
                &adapter,
                &look,
                &[LOOK; 4],
                16,
                &vec![false; points.len()],
                0,
                error,
                SimplifyOptions::ErrorAbsolute,
                Some(&mut reached),
            )
        } else {
            piece.indices.clone()
        };
        println!(
            "{:?} {:?}: {} -> {}",
            piece.owner,
            piece.finish,
            piece.indices.len() / 3,
            indices.len() / 3
        );
        counts[0] += piece.indices.len() / 3;
        counts[1] += indices.len() / 3;
        indices
    });
    let bytes = write_far(&pieces.collect::<Vec<_>>());
    std::fs::write(out, bytes).expect("a file to write");
    println!("{}: {} -> {} triangles", make.name(), counts[0], counts[1]);
}
