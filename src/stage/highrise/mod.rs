//! The building of Elevators with its people, and the sky and the city around it.
//!
//! What stands still is merged into a few meshes, and rooms of a kind share theirs. Cars,
//! weights and ropes move as they are. Doors, signals and people are each one mesh that is made
//! anew when something in it moved.

mod kit;
mod people;
mod rooms;
mod shell;

use std::{
    f32::consts::{PI, TAU},
    hash::{DefaultHasher, Hash, Hasher},
};

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    color::{Color, LinearRgba},
    ecs::{entity::Entity, world::World},
    image::Image,
    light::{EnvironmentMapLight, NotShadowCaster, NotShadowReceiver},
    material::AlphaMode,
    math::{Quat, Vec3},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff, MeshMaterial3d, StandardMaterial},
    prelude::Transform,
};

use super::light::maps;
use crate::games::elevators::{
    BEHIND, CAR_HIGH, DOOR, Doing, Door, Elevators, Lift, Plan, Pose, Room, depth, has, middle,
    pose,
};
use kit::{Paints, Skin};
use people::Figure;

/// The light outside, for the stage to set.
pub struct Air {
    pub sun: Vec3,
    pub color: Color,
    /// In lux.
    pub lux: f32,
    /// Which part of the view shadows cover, from the eye.
    pub reach: [f32; 2],
}

/// Which lamps light something.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Glow {
    Off,
    Cool,
    Warm,
}

struct Part {
    entity: Entity,
    mesh: Handle<Mesh>,
}

/// The entities of one car.
struct Car {
    cab: Entity,
    glass: Entity,
    weight: Entity,
    sheave: Entity,
    deflector: Entity,
    plunger: Entity,
    ropes: [Entity; 2],
}

pub struct Highrise {
    pub sky: EnvironmentMapLight,
    paints: Paints,
    /// How many colors the pictures were made for.
    painted: usize,
    pictures: [Handle<Image>; 2],
    /// By `Glow`.
    rooms: [Handle<StandardMaterial>; 3],
    halls: Handle<StandardMaterial>,
    outside: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    /// The cars, lit from inside.
    cabs: Handle<StandardMaterial>,
    crowd: Handle<StandardMaterial>,
    pane: Handle<StandardMaterial>,
    signal: Handle<StandardMaterial>,
    dome: Handle<StandardMaterial>,
    /// What was built, and for how many places in a car.
    built: Option<(Plan, usize)>,
    fixed: Vec<Entity>,
    /// Both wings of every floor, with how they are lit.
    wings: Vec<[(Entity, Glow); 2]>,
    cars: Vec<Car>,
    doors: Option<[Part; 2]>,
    signals: Option<Part>,
    /// Those who move, and those who sit still.
    crowds: Option<[Part; 2]>,
    /// What the meshes that change were last made from.
    seen: [u64; 3],
    /// When those who sit still were last made.
    settled: f32,
    heaven: Option<Part>,
    /// The hour that the sky was made for, and how bright the lamps were.
    hour: f32,
    lamps: [f32; 2],
    /// Last fog parameters applied to the camera.
    fog: Option<([u32; 3], u32)>,
    /// Last moving-crowd state built into `crowds[0]`.
    crowd_state: Option<(u32, [u32; 3], usize, usize)>,
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Where the sun is, as a direction. It rises on the right and goes over the viewer.
fn sun(hour: f32) -> Vec3 {
    let turn = (hour - 6.0) / 13.6 * PI;
    let high = turn.sin();
    let high = if (0.0..=PI).contains(&turn) {
        high
    } else {
        -high.abs()
    };
    Vec3::new(turn.cos() * 0.9, high * 0.75, 0.62).normalize()
}

/// How light the sky is, from 0 at night to 1, and how red it is near the horizon.
fn daylight(hour: f32) -> (f32, f32) {
    let high = sun(hour).y;
    let red = smooth(-0.24, 0.02, high) * (1.0 - smooth(0.06, 0.36, high));
    (smooth(-0.16, 0.22, high), red)
}

fn sky(way: Vec3, hour: f32) -> Vec3 {
    let (day, red) = daylight(hour);
    let up = way.y.max(0.0);
    let zenith = Vec3::new(0.006, 0.011, 0.035).lerp(Vec3::new(0.13, 0.33, 0.72), day);
    let horizon = Vec3::new(0.03, 0.042, 0.085).lerp(Vec3::new(0.6, 0.77, 0.93), day);
    let toward = way.dot(sun(hour).with_y(0.05).normalize()) * 0.5 + 0.5;
    let fire = Vec3::new(1.0, 0.42, 0.16).lerp(Vec3::new(0.62, 0.3, 0.42), 1.0 - toward);
    let horizon = horizon.lerp(fire, red * (0.35 + 0.65 * toward));
    let share = (1.0 - up).powf(3.2);
    zenith.lerp(horizon, share)
}

/// What the building mirrors by day: a pale sky, and the ground.
fn mirrored(way: Vec3) -> Vec3 {
    if way.y < 0.0 {
        let pale = Vec3::new(0.3, 0.29, 0.26);
        return pale * (0.75 + 0.25 * (1.0 + way.y));
    }
    let base = Vec3::new(0.86, 0.94, 1.06).lerp(Vec3::new(0.42, 0.6, 0.95), way.y.powf(0.6));
    // Brighter where the viewer stands, for the sun is there.
    base * (1.0 + 0.5 * way.z.max(0.0))
}

impl Highrise {
    pub fn new(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let [diffuse_map, specular_map] = maps(mirrored, mirrored).map(|map| images.add(map));
        let paints = Paints::default();
        let pictures = paints.pictures().map(|picture| images.add(picture));
        let mut all = world.resource_mut::<Assets<StandardMaterial>>();
        let mut paint = |rough: f32, metal: f32, edit: &dyn Fn(&mut StandardMaterial)| {
            let mut paint = StandardMaterial {
                base_color_texture: Some(pictures[0].clone()),
                emissive_texture: Some(pictures[1].clone()),
                perceptual_roughness: rough,
                metallic: metal,
                reflectance: 0.35,
                ..Default::default()
            };
            edit(&mut paint);
            all.add(paint)
        };
        let plain = |_: &mut StandardMaterial| {};
        let clear = |paint: &mut StandardMaterial| {
            paint.base_color = Color::srgba(0.86, 0.95, 1.0, 0.09);
            paint.alpha_mode = AlphaMode::Blend;
            paint.cull_mode = None;
            paint.double_sided = true;
            paint.reflectance = 0.4;
        };
        let unlit = |paint: &mut StandardMaterial| {
            paint.unlit = true;
            paint.fog_enabled = false;
        };
        let bare = |paint: &mut StandardMaterial| {
            unlit(paint);
            paint.base_color_texture = None;
            paint.emissive_texture = None;
            paint.cull_mode = None;
        };
        Self {
            sky: EnvironmentMapLight {
                diffuse_map,
                specular_map,
                intensity: 1.0,
                ..Default::default()
            },
            rooms: [
                paint(0.82, 0.0, &plain),
                paint(0.82, 0.0, &plain),
                paint(0.82, 0.0, &plain),
            ],
            halls: paint(0.6, 0.0, &plain),
            outside: paint(0.9, 0.0, &plain),
            steel: paint(0.36, 0.55, &plain),
            cabs: paint(0.5, 0.0, &plain),
            crowd: paint(0.85, 0.0, &plain),
            pane: paint(0.06, 0.0, &clear),
            signal: paint(1.0, 0.0, &unlit),
            dome: paint(1.0, 0.0, &bare),
            paints,
            painted: 0,
            pictures,
            built: None,
            fixed: Vec::new(),
            wings: Vec::new(),
            cars: Vec::new(),
            doors: None,
            signals: None,
            crowds: None,
            seen: [0; 3],
            settled: -1.0,
            heaven: None,
            hour: -1.0,
            lamps: [-1.0; 2],
            fog: None,
            crowd_state: None,
        }
    }

    /// Takes it all down.
    pub fn clear(&mut self, world: &mut World) {
        for entity in self.fixed.drain(..) {
            world.despawn(entity);
        }
        for (entity, _) in self.wings.drain(..).flatten() {
            world.despawn(entity);
        }
        for car in self.cars.drain(..) {
            let Car {
                cab,
                glass,
                weight,
                sheave,
                deflector,
                plunger,
                ropes: [a, b],
            } = car;
            for entity in [cab, glass, weight, sheave, deflector, plunger, a, b] {
                world.despawn(entity);
            }
        }
        let crowds = self.crowds.take().into_iter().flatten();
        let doors = self.doors.take().into_iter().flatten();
        let rest = self.signals.take().into_iter().chain(self.heaven.take());
        for part in crowds.chain(doors).chain(rest) {
            world.despawn(part.entity);
        }
        self.built = None;
        self.hour = -1.0;
        self.fog = None;
        self.crowd_state = None;
    }

    fn spawn(
        world: &mut World,
        mesh: &Handle<Mesh>,
        paint: &Handle<StandardMaterial>,
        at: Vec3,
    ) -> Entity {
        world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_translation(at),
            ))
            .id()
    }

    fn make(&mut self, world: &mut World, draw: impl FnOnce(&mut Skin)) -> Handle<Mesh> {
        let mut skin = Skin::new(&mut self.paints);
        draw(&mut skin);
        world.resource_mut::<Assets<Mesh>>().add(skin.mesh())
    }

    /// One that changes all the time.
    fn live(world: &mut World, paint: &Handle<StandardMaterial>, shadow: bool) -> Part {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(nothing());
        let entity = Self::spawn(world, &mesh, paint, Vec3::ZERO);
        world.entity_mut(entity).insert(NoFrustumCulling);
        if !shadow {
            world.entity_mut(entity).insert(NotShadowCaster);
        }
        Part { entity, mesh }
    }

    fn build(&mut self, world: &mut World, plan: &Plan, places: usize) {
        self.clear(world);
        let frame = self.make(world, |skin| shell::frame(skin, plan, places));
        self.fixed
            .push(Self::spawn(world, &frame, &self.halls, Vec3::ZERO));
        let city = self.make(world, |skin| shell::city(skin, plan));
        self.fixed
            .push(Self::spawn(world, &city, &self.outside, Vec3::ZERO));
        let glass = self.make(world, |skin| shell::glass(skin, plan));
        let glass = Self::spawn(world, &glass, &self.pane, Vec3::ZERO);
        world
            .entity_mut(glass)
            .insert((NotShadowCaster, NotShadowReceiver));
        self.fixed.push(glass);
        let mut known: Vec<(Room, usize, Handle<Mesh>)> = Vec::new();
        for (floor, rooms) in plan.rooms.iter().enumerate() {
            let mut wing = Vec::new();
            for (side, &room) in rooms.iter().enumerate() {
                let old = known.iter().find(|(a, b, _)| (*a, *b) == (room, side));
                let mesh = match old {
                    Some((.., mesh)) => mesh.clone(),
                    None => {
                        let mesh = self.make(world, |skin| {
                            skin.mirror = side == 0;
                            rooms::furnish(skin, room);
                        });
                        known.push((room, side, mesh.clone()));
                        mesh
                    }
                };
                let at = Vec3::new(plan.end(side), plan.level(floor), 0.0);
                let paint = &self.rooms[Glow::Off as usize];
                wing.push((Self::spawn(world, &mesh, paint, at), Glow::Off));
            }
            self.wings.push([wing[0], wing[1]]);
        }
        let glass = self.make(world, |skin| shell::cab_glass(skin, places));
        let weight = self.make(world, shell::weight);
        let sheave = self.make(world, shell::sheave);
        let deflector = self.make(world, shell::deflector);
        let plunger = self.make(world, shell::plunger);
        let ropes = self.make(world, shell::ropes);
        for k in 0..plan.shafts {
            let cab = self.make(world, |skin| shell::cab(skin, places, k));
            let x = plan.shaft(k);
            let at = Vec3::new(x, plan.roof(), 0.0);
            let steel = &self.steel;
            let car = Car {
                cab: Self::spawn(world, &cab, &self.cabs, at),
                glass: Self::spawn(world, &glass, &self.pane, at),
                weight: Self::spawn(world, &weight, steel, at),
                sheave: Self::spawn(world, &sheave, steel, at + shell::sheave_at(places)),
                deflector: Self::spawn(world, &deflector, steel, at + shell::DEFLECTOR),
                plunger: Self::spawn(world, &plunger, steel, at),
                ropes: [(); 2].map(|()| Self::spawn(world, &ropes, steel, at)),
            };
            world
                .entity_mut(car.glass)
                .insert((NotShadowCaster, NotShadowReceiver));
            self.cars.push(car);
        }
        self.doors = Some([
            Self::live(world, &self.steel, false),
            Self::live(world, &self.pane, false),
        ]);
        self.signals = Some(Self::live(world, &self.signal, false));
        self.crowds = Some([(); 2].map(|()| Self::live(world, &self.crowd, true)));
        self.heaven = Some(Self::live(world, &self.dome, false));
        self.seen = [0; 3];
        self.settled = -1.0;
        self.built = Some((plan.clone(), places));
    }

    /// Shows the building as it is now, for an eye at `eye`, and says how light it is outside
    /// and whether anything changed on the stage.
    pub fn show(
        &mut self,
        world: &mut World,
        tower: &Elevators,
        eye: Vec3,
        eyes: Entity,
    ) -> (Air, bool) {
        let house = &tower.house;
        let plan = &house.plan;
        let places = house.dials.places;
        let mut changed = false;
        if self
            .built
            .as_ref()
            .is_none_or(|(old, held)| old != plan || *held != places)
        {
            self.build(world, plan, places);
            changed = true;
        }
        let hour = (house.clock / 3600.0) as f32 % 24.0;
        changed |= self.weather(world, hour, eye);
        let mist = sky(Vec3::new(0.0, 0.03, -1.0), hour) * 0.92;
        let clear = tower.distance().0 + 60.0;
        let fog_key = (
            [mist.x.to_bits(), mist.y.to_bits(), mist.z.to_bits()],
            clear.to_bits(),
        );
        if self.fog != Some(fog_key) {
            self.fog = Some(fog_key);
            world.entity_mut(eyes).insert(DistanceFog {
                color: Color::linear_rgb(mist.x, mist.y, mist.z),
                // The building itself stays clear, from however far away.
                falloff: FogFalloff::Linear {
                    start: clear,
                    end: clear + 520.0,
                },
                ..Default::default()
            });
            changed = true;
        }
        changed |= self.light(world, tower, hour);
        changed |= self.haul(world, tower);
        changed |= self.open(world, tower);
        changed |= self.signal(world, tower, eye);
        changed |= self.populate(world, tower, eye, hour);
        if self.painted != self.paints.len() {
            // A color that nothing had before.
            self.painted = self.paints.len();
            let mut images = world.resource_mut::<Assets<Image>>();
            for (picture, handle) in self.paints.pictures().into_iter().zip(&self.pictures) {
                if let Some(mut old) = images.get_mut(handle) {
                    *old = picture;
                }
            }
            // The materials must take hold of the new pictures.
            let mut all = world.resource_mut::<Assets<StandardMaterial>>();
            for paint in self.materials() {
                let _ = all.get_mut(&paint);
            }
            changed = true;
        }
        let (far, inside) = tower.distance();
        let from = sun(hour);
        let high = from.y;
        let lux = 7_400.0 * smooth(0.0, 0.42, high);
        let warm = smooth(0.42, 0.04, high);
        let reach = match inside {
            Some(_) => [0.1, 60.0],
            None => [(far - 24.0).max(0.1), far + 34.0],
        };
        let air = if high > 0.0 {
            let color = Vec3::new(1.0, 0.95, 0.88).lerp(Vec3::new(1.0, 0.5, 0.24), warm);
            Air {
                sun: from,
                color: Color::linear_rgb(color.x, color.y, color.z),
                lux: lux.max(60.0),
                reach,
            }
        } else {
            Air {
                sun: Vec3::new(-0.45, 0.8, 0.7),
                color: Color::linear_rgb(0.45, 0.6, 1.0),
                lux: 130.0 + 200.0 * smooth(0.0, -0.3, high),
                reach,
            }
        };
        (air, changed)
    }

    fn materials(&self) -> Vec<Handle<StandardMaterial>> {
        let rest = [
            &self.halls,
            &self.outside,
            &self.steel,
            &self.cabs,
            &self.crowd,
            &self.pane,
            &self.signal,
        ];
        self.rooms.iter().chain(rest).cloned().collect()
    }

    /// The sky and how bright lamps look against the light outside.
    fn weather(&mut self, world: &mut World, hour: f32, eye: Vec3) -> bool {
        let mut changed = false;
        if let Some(heaven) = &self.heaven
            && let Some(mut place) = world.get_mut::<Transform>(heaven.entity)
        {
            let target = eye.with_y(0.0);
            if place.translation != target {
                place.translation = target;
                changed = true;
            }
        }
        let off = (hour - self.hour + 12.0).rem_euclid(24.0) - 12.0;
        if off.abs() < 0.03 {
            return changed;
        }
        self.hour = hour;
        let (day, _) = daylight(hour);
        if let Some(heaven) = &self.heaven {
            let _ = world
                .resource_mut::<Assets<Mesh>>()
                .insert(&heaven.mesh, dome(hour));
        }
        self.sky.intensity = 30.0 + 700.0 * day;
        true
    }

    /// Switches the lamps, in rooms with somebody in them who needs light.
    fn light(&mut self, world: &mut World, tower: &Elevators, hour: f32) -> bool {
        let mut changed = false;
        let house = &tower.house;
        let (day, _) = daylight(hour);
        let night = 1.0 - day;
        let power = match house.outage {
            Some(time) if time < 12.0 => 0.0,
            Some(_) => 0.3,
            None => 1.0,
        };
        let bright = 0.34 + 0.66 * night;
        if (self.lamps[0] - bright).abs() > 0.01 || self.lamps[1] != power {
            self.lamps = [bright, power];
            changed = true;
            let mut all = world.resource_mut::<Assets<StandardMaterial>>();
            let mut set = |paint: &Handle<StandardMaterial>, color: [f32; 3], share: f32| {
                if let Some(mut paint) = all.get_mut(paint) {
                    let [r, g, b] = color.map(|part| part * share);
                    paint.emissive = LinearRgba::rgb(r, g, b);
                }
            };
            let cool = [0.92, 1.0, 1.08];
            let warm = [1.2, 0.86, 0.55];
            set(&self.rooms[0], [0.0; 3], 0.0);
            set(&self.rooms[1], cool, bright * 1.15);
            set(&self.rooms[2], warm, bright * 1.25);
            set(
                &self.halls,
                [1.12, 0.97, 0.78],
                bright * power.max(0.05) * 1.05,
            );
            set(
                &self.steel,
                [1.1, 1.0, 0.86],
                bright * power.max(0.12) * 1.1,
            );
            set(
                &self.cabs,
                [1.15, 0.96, 0.74],
                power.max(0.15) * (1.0 + 0.2 * night),
            );
            set(&self.crowd, [1.12, 0.96, 0.78], bright * 1.05);
            set(&self.outside, [1.15, 0.9, 0.58], night.powf(1.5) * 1.1);
        }
        let mut there = vec![[false; 2]; house.plan.floors()];
        for one in &house.people {
            if let (Doing::Rest, Some(spot)) = (&one.doing, one.spot) {
                there[spot.floor][spot.side] = true;
            }
        }
        for (floor, wing) in self.wings.iter_mut().enumerate() {
            for (side, (entity, glow)) in wing.iter_mut().enumerate() {
                let room = house.plan.rooms[floor][side];
                // Not all go to bed at once.
                let own = ((floor * 7 + side * 3) % 10) as f32 * 0.17;
                let awake = (6.2 + own * 0.6..22.6 + own).contains(&hour);
                let somebody = there[floor][side];
                let on = match room {
                    Room::Lobby => true,
                    Room::Cafe => (6.4..23.0).contains(&hour),
                    Room::Restaurant => !(1.0..10.5).contains(&hour),
                    Room::Terrace => day < 0.6 && !(1.0..5.0).contains(&hour),
                    Room::Flat | Room::Hotel => somebody && awake,
                    Room::Gym => (6.0..22.0).contains(&hour) || somebody,
                    Room::Office | Room::Conference => somebody,
                };
                let next = match room {
                    _ if !on || power < 1.0 => Glow::Off,
                    Room::Office | Room::Conference | Room::Gym => Glow::Cool,
                    _ => Glow::Warm,
                };
                if next != *glow {
                    *glow = next;
                    let paint = MeshMaterial3d(self.rooms[next as usize].clone());
                    world.entity_mut(*entity).insert(paint);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Moves cars, weights, ropes and pulleys.
    fn haul(&mut self, world: &mut World, tower: &Elevators) -> bool {
        let house = &tower.house;
        let plan = &house.plan;
        let places = house.dials.places;
        let z = middle(places);
        let roof = plan.roof();
        let mut changed = false;
        let mut put = |entity: Entity, place: Transform| {
            if let Some(mut now) = world.get_mut::<Transform>(entity)
                && *now != place
            {
                *now = place;
                changed = true;
            }
        };
        for (k, car) in self.cars.iter().enumerate() {
            let x = plan.shaft(k);
            let lift = &house.lifts[k];
            let high = lift.high();
            let (hung, sprung) = tower.hangs(k);
            let at = Transform::from_xyz(x, high, z);
            put(car.cab, at);
            put(car.glass, at);
            put(car.weight, Transform::from_xyz(x, hung, BEHIND));
            put(car.plunger, Transform::from_xyz(x, sprung, z));
            let turned = tower.turned[k];
            let place = Vec3::new(x, roof, 0.0);
            put(
                car.sheave,
                Transform::from_translation(place + shell::sheave_at(places))
                    .with_rotation(Quat::from_rotation_x(-turned)),
            );
            put(
                car.deflector,
                Transform::from_translation(place + shell::DEFLECTOR)
                    .with_rotation(Quat::from_rotation_x(-turned * 1.75)),
            );
            // A rope that was cut is gone.
            let cut = matches!(
                lift.duty,
                crate::games::elevators::Duty::Falling | crate::games::elevators::Duty::Caught(_)
            ) && lift.sensed.is_some();
            let top = roof + shell::sheave_at(places).y;
            let low = [
                high + CAR_HIGH + 0.42,
                hung + crate::games::elevators::WEIGHT.y,
            ];
            let deep = [z, BEHIND];
            let tops = [top, roof + shell::DEFLECTOR.y];
            for side in 0..2 {
                let long = if cut {
                    0.4
                } else {
                    (tops[side] - low[side]).max(0.05)
                };
                put(
                    car.ropes[side],
                    Transform::from_xyz(x, tops[side], deep[side])
                        .with_scale(Vec3::new(1.0, long, 1.0)),
                );
            }
        }
        changed
    }

    fn open(&mut self, world: &mut World, tower: &Elevators) -> bool {
        let house = &tower.house;
        let plan = &house.plan;
        let places = house.dials.places;
        let mut hash = DefaultHasher::new();
        for lift in &house.lifts {
            (lift.gap.to_bits(), lift.high().to_bits(), lift.target).hash(&mut hash);
        }
        let hash = hash.finish() | 1;
        let Some([frames, panes]) = &self.doors else {
            return false;
        };
        if hash == self.seen[0] {
            return false;
        }
        self.seen[0] = hash;
        let [own, hall] = shell::tracks(places);
        // Both borrow the colors, which are all known by now.
        let mut other = Paints::default();
        let mut skin = Skin::new(&mut self.paints);
        skin.glow = 0.22;
        let mut glass = Skin::new(&mut other);
        glass.glow = 0.0;
        for (k, lift) in house.lifts.iter().enumerate() {
            let x = plan.shaft(k);
            let at = Vec3::new(x, lift.high(), own);
            shell::doors(&mut skin, &mut glass, at, lift.gap, 0.012);
            for floor in 0..plan.floors() {
                let gap = if lift.stop() == Some(floor) {
                    lift.gap
                } else {
                    0.0
                };
                let at = Vec3::new(x, plan.level(floor), hall);
                shell::doors(&mut skin, &mut glass, at, gap, 0.012);
            }
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        for (part, skin) in [(frames, skin), (panes, glass)] {
            let _ = meshes.insert(&part.mesh, skin.mesh());
        }
        true
    }

    /// Call buttons, lanterns, and where every car is.
    fn signal(&mut self, world: &mut World, tower: &Elevators, eye: Vec3) -> bool {
        let house = &tower.house;
        let plan = &house.plan;
        let (far, inside) = tower.distance();
        let near = far < 62.0;
        let blinks = house.alarm.is_some() && (tower.time * 2.0).fract() < 0.5;
        let shown = |lift: &Lift| plan.nearest(lift.high());
        let comes = |lift: &Lift, floor: usize| {
            lift.target == floor
                && (lift.door != Door::Shut
                    || lift.trip.as_ref().is_some_and(|trip| trip.braking()) && !lift.parking)
        };
        let mut hash = DefaultHasher::new();
        (near, blinks, inside, house.alarm.is_some()).hash(&mut hash);
        for (k, lift) in house.lifts.iter().enumerate() {
            (
                shown(lift),
                lift.heading,
                comes(lift, lift.target),
                lift.target,
            )
                .hash(&mut hash);
            (lift.inside | lift.sent).hash(&mut hash);
            if inside == Some(k) {
                lift.high().to_bits().hash(&mut hash);
            }
        }
        for pair in &house.calls {
            pair.map(|call| call.is_some()).hash(&mut hash);
        }
        let hash = hash.finish() | 1;
        let Some(part) = &self.signals else {
            return false;
        };
        if hash == self.seen[1] {
            return false;
        }
        self.seen[1] = hash;
        const DIM: u32 = 0x4a5058;
        const AMBER: u32 = 0xffb030;
        let mut skin = Skin::new(&mut self.paints);
        let arrow = |skin: &mut Skin, at: Vec3, up: bool, size: f32, color: u32| {
            let way = if up { 1.0 } else { -1.0 };
            let tip = at + Vec3::Y * size * way;
            let base = at - Vec3::Y * size * 0.8 * way;
            let side = Vec3::X * size;
            skin.lit(
                [base - side, base + side, tip, tip],
                Vec3::Z,
                color,
                Some(1.0),
            );
        };
        for floor in 0..plan.floors() {
            let y = plan.level(floor);
            for (k, lift) in house.lifts.iter().enumerate() {
                let x = plan.shaft(k);
                let here = comes(lift, floor);
                for (way, up) in [(0, true), (1, false)] {
                    if up && floor == plan.top() || !up && floor == 0 {
                        continue;
                    }
                    let lit = house.calls[floor][way].is_some();
                    if near || lit {
                        let off = if up { 0.07 } else { -0.07 };
                        let at = Vec3::new(x + DOOR + 0.24, y + 1.12 + off, 0.07);
                        let size = if near { 0.045 } else { 0.1 };
                        arrow(&mut skin, at, up, size, if lit { AMBER } else { DIM });
                    }
                    let goes = here
                        && (lift.heading == 0 || (lift.heading > 0) == up)
                        && lift.duty == crate::games::elevators::Duty::Service;
                    if near || goes {
                        let side = if up { -0.42 } else { 0.42 };
                        let at = Vec3::new(x + side, y + 2.52, 0.075);
                        let color = match (goes, up) {
                            (false, _) => DIM,
                            (_, true) => 0x6af09a,
                            _ => 0xff7a5a,
                        };
                        arrow(&mut skin, at, up, if near { 0.07 } else { 0.13 }, color);
                    }
                }
                if near && (y - eye.y).abs() < 30.0 {
                    let at = Vec3::new(x, y + 2.52, 0.075);
                    let text = label(shown(lift));
                    let color = if blinks { 0xff4030 } else { 0xffc060 };
                    skin.number(&text, at, 0.13, color, 1.0);
                }
            }
            if blinks {
                let at = Vec3::new(plan.end(1) - 0.4, y + 2.4, 0.06);
                skin.lamp(at, Vec3::new(0.12, 0.08, 0.02), 0xff4030);
            }
        }
        if let Some(k) = inside
            && let Some(lift) = house.lifts.get(k)
        {
            // What riders see over the doors and beside them.
            let front = middle(house.dials.places) + depth(house.dials.places) / 2.0 - 0.045;
            let at = Vec3::new(plan.shaft(k), lift.high(), front);
            skin.lamp(
                at + Vec3::new(0.0, CAR_HIGH - 0.13, -0.004),
                Vec3::new(0.24, 0.09, 0.004),
                0x181a1e,
            );
            let number = at + Vec3::new(0.0, CAR_HIGH - 0.13, -0.012);
            skin.number(&label(shown(lift)), number, 0.12, 0xffc060, -1.0);
            let floors = plan.floors();
            for floor in 0..floors {
                let (row, column) = (floor / 2, floor % 2);
                let step = 0.62 / floors.div_ceil(2).max(6) as f32;
                let spot = at
                    + Vec3::new(
                        DOOR + 0.24 - column as f32 * 0.09,
                        0.96 + row as f32 * step,
                        -0.014,
                    );
                let lit = has(lift.inside | lift.sent, floor);
                let color = if lit { AMBER } else { 0x3a4048 };
                let size = step * 0.36;
                skin.lamp(spot, Vec3::new(0.034, size, 0.003), color);
                let ink = if lit { 0x201c10 } else { 0xd8dce0 };
                skin.number(&label(floor), spot - Vec3::Z * 0.004, size * 1.2, ink, -1.0);
            }
        }
        let mesh = if skin.is_empty() {
            nothing()
        } else {
            skin.mesh()
        };
        let _ = world
            .resource_mut::<Assets<Mesh>>()
            .insert(&part.mesh, mesh);
        true
    }

    fn populate(&mut self, world: &mut World, tower: &Elevators, eye: Vec3, hour: f32) -> bool {
        let house = &tower.house;
        let key = (
            tower.time.to_bits(),
            [eye.x.to_bits(), eye.y.to_bits(), eye.z.to_bits()],
            house.people.len(),
            tower.bags().len(),
        );
        if self.crowd_state == Some(key) {
            return false;
        }
        self.crowd_state = Some(key);
        let plan = &house.plan;
        let night = !(6.0..22.5).contains(&hour);
        let lit = |floor: usize, side: usize| {
            self.wings
                .get(floor)
                .is_some_and(|wing| wing[side].1 != Glow::Off)
        };
        let (_, inside) = tower.distance();
        let mut still = Vec::new();
        let mut moving = Vec::new();
        let mut hash = DefaultHasher::new();
        for (who, one) in house.people.iter().enumerate() {
            let Some(feet) = tower.stands(who) else {
                continue;
            };
            let far = feet.distance(eye);
            let sides = match far {
                ..10.0 => 9,
                ..24.0 => 6,
                _ => 4,
            };
            if inside.is_some() && far < 2.0 && (feet - eye).with_y(0.0).length() < 0.62 {
                // The eye stands there, and would look through their head.
                continue;
            }
            let pose = pose(one, plan, night);
            let half = plan.half();
            let light = if one.riding().is_some() {
                0.62
            } else if feet.x.abs() > half {
                0.12
            } else if feet.x < plan.end(0) || feet.x > plan.end(1) {
                if lit(one.floor, usize::from(feet.x > 0.0)) {
                    0.5
                } else {
                    0.03
                }
            } else {
                0.52
            };
            let empty = tower.bags().iter().any(|(whose, ..)| *whose == who);
            let figure = Figure {
                one,
                feet,
                pose,
                light,
                sides,
                time: tower.time,
                who,
                empty,
            };
            let rests = one.doing == Doing::Rest && pose != Pose::Run;
            if rests && far > 14.0 {
                (who, one.floor, one.spot.map(|spot| (spot.side, spot.seat))).hash(&mut hash);
                (pose as u8, sides, light.to_bits()).hash(&mut hash);
                still.push(figure);
            } else {
                moving.push(figure);
            }
        }
        let Some([busy, idle]) = &self.crowds else {
            return false;
        };
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut fill = |part: &Part, all: &[Figure], paints: &mut Paints, bags: bool| {
            let mut skin = Skin::new(paints);
            for figure in all {
                figure.draw(&mut skin);
            }
            if bags {
                for &(who, at, turn) in tower.bags() {
                    let axes = [turn * Vec3::X, turn * Vec3::Y, turn * Vec3::Z];
                    people::suitcase(&mut skin, at, axes, who, Some(0.6));
                }
            }
            let mesh = if skin.is_empty() {
                nothing()
            } else {
                skin.mesh()
            };
            let _ = meshes.insert(&part.mesh, mesh);
        };
        fill(busy, &moving, &mut self.paints, true);
        let hash = hash.finish() | 1;
        if hash != self.seen[2] && (tower.time - self.settled).abs() > 0.2 {
            self.seen[2] = hash;
            self.settled = tower.time;
            fill(idle, &still, &mut self.paints, false);
        }
        true
    }
}

/// What the displays call a floor.
fn label(floor: usize) -> String {
    if floor == 0 {
        "L".into()
    } else {
        floor.to_string()
    }
}

/// A mesh that shows nothing, for one with no corners cannot be drawn.
fn nothing() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, -500.0, 0.0]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0; 2]; 3])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

/// The sky from inside, with stars at night.
fn dome(hour: f32) -> Mesh {
    const FAR: f32 = 760.0;
    const AROUND: usize = 40;
    const ROWS: usize = 14;
    let (day, _) = daylight(hour);
    let (mut points, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let paint = |way: Vec3| {
        let color = sky(way, hour);
        [color.x, color.y, color.z, 1.0]
    };
    for row in 0..=ROWS {
        // Closer together near the horizon, where the colors change.
        let up = (row as f32 / ROWS as f32).powf(1.6) * PI / 2.0 - 0.06;
        for k in 0..=AROUND {
            let turn = k as f32 / AROUND as f32 * TAU;
            let way = Vec3::new(turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos());
            points.push((way * FAR).to_array());
            colors.push(paint(way));
        }
    }
    let wide = AROUND as u32 + 1;
    for row in 0..ROWS as u32 {
        for k in 0..AROUND as u32 {
            let a = row * wide + k;
            indices.extend([a, a + 1, a + wide + 1, a, a + wide + 1, a + wide]);
        }
    }
    let shine = (1.0 - day * 1.6).max(0.0);
    if shine > 0.02 {
        let mut dice = shell::Dice(0xa11);
        for _ in 0..260 {
            let turn = dice.unit() * TAU;
            let up = (0.06 + dice.unit() * 0.94_f32).asin();
            let way = Vec3::new(turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos());
            let (u, v) = way.any_orthonormal_pair();
            let size = FAR * (0.0007 + 0.0011 * dice.unit().powi(3));
            let bright = shine * (0.25 + 0.75 * dice.unit());
            let k = points.len() as u32;
            for (a, b) in [(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0)] {
                let at = way * FAR * 0.98 + (u * a + v * b) * size;
                points.push(at.to_array());
                colors.push([bright, bright, bright * 1.1, 1.0]);
            }
            indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
    let count = points.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
