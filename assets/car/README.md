# The cars

Each vehicle in Crash is made from a model by savelliy07 on Sketchfab, who offers all three under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The files here are under the same license.

| File | Made from |
| --- | --- |
| `suv.bin` | ["Hyundai ix35 (Tucson)"](https://sketchfab.com/3d-models/e239ad27c5854f4189fe467ffb1ec303) |
| `sedan.bin` | ["Kia Optima (K5)"](https://sketchfab.com/3d-models/kia-optima-k5-a50e6423aa49488bb1e6936979884748) |
| `van.bin` | ["Mercedes-Benz Sprinter"](https://sketchfab.com/3d-models/mercedes-benz-sprinter-152f62800be34652af0545487129ca2e) |

The models came from the [Objaverse](https://objaverse.allenai.org) dataset, which holds copies with the same author and license. The app is not affiliated with Hyundai, Kia or Mercedes-Benz.

What `examples/bake_car.rs` changes:

- It leaves out the textures, the badges and the parked wheels, and adds what they lack: the side windows of the SUV, and the floors and inner sides of the doors of the other two. The app draws an engine of its own.
- It rounds off coarse panels, cuts them into triangles small enough to show a dent, and thins out what is hard to see.
- It sorts the parts by what holds them up, and works out how much light reaches each corner.

To make them again, download the models as glTF and run:

```sh
cargo run --release --example bake_car -- suv ix35.glb assets/car/suv.bin
cargo run --release --example bake_car -- sedan optima.glb assets/car/sedan.bin
cargo run --release --example bake_car -- van sprinter.glb assets/car/van.bin
```

The files that end in `-far.bin` list the triangles that are left of each vehicle where many are on the screen. After a change of any of the others, make them again:

```sh
cargo run --release --example bake_far -- assets/car
```
