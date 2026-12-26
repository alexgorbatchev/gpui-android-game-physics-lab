# The car

`car.bin` is made from ["Hyundai ix35 (Tucson)"](https://sketchfab.com/3d-models/e239ad27c5854f4189fe467ffb1ec303) by savelliy07 on Sketchfab, which its author offers under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). `car.bin` is under the same license. The file came from the [Objaverse](https://objaverse.allenai.org) dataset, which holds a copy with the same author and license. The app is not affiliated with Hyundai.

What `examples/bake_car.rs` changes:

- It leaves out the textures, the badges and the parked wheels, and adds the side windows, which the model lacks. The app draws an engine of its own.
- It rounds off coarse panels, cuts them into triangles small enough to show a dent, and thins out what is hard to see.
- It sorts the parts by what holds them up, and works out how much light reaches each corner.

To make it again, download the model as glTF, save it as `ix35.glb` and run:

```sh
cargo run --release --example bake_car -- ix35.glb assets/car/car.bin
```

`far.bin` lists the triangles that are left of `car.bin` where many cars are on the screen. After a change of `car.bin`, make it again:

```sh
cargo run --release --example bake_far -- assets/car/far.bin
```
