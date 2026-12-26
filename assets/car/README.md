# The car

`car.bin` is made from ["Car Concept"](https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/CarConcept) in the glTF Sample Assets, © 2024 Eric Chadwick, Darmstadt Graphics Group GmbH, after a public-domain model by Unity Fan. It is licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and so is `car.bin`.

What `examples/bake_car.rs` changes:

- It leaves out the textures, the logos, the license plate and the motor. The app draws a motor of its own.
- It cuts panels into triangles small enough to show a dent, and thins out what is hard to see.
- It sorts the parts by what holds them up, and works out how much light reaches each corner.

To make it again, download `CarConcept.glb` from the page above and run:

```sh
cargo run --release --example bake_car -- CarConcept.glb assets/car/car.bin
```
