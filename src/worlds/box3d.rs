use bevy::math::{Quat, Vec3};
use boxddd::{
    BodyId, BodyType, BoxHull, Capsule, CollisionPlane, DistanceJointDef, ExplosionDef, Filter,
    Foundation, Hull, JointId, JointTuning, MeshDataBuilder, MotionLockJointDef, PrismaticJointDef,
    QueryFilter, RevoluteJointDef, ShapeId, Sphere, SphericalJointDef, Transform, WeldJointDef,
    WorldTransform, clip_vector, solve_planes,
};

use super::{
    AWAY, Counts, World,
    rig::{self, Gait},
    tape::{Player, Recording},
};
use crate::{
    scene::{
        Body, Joint, Layer, Rig, Shape, Water, Weld,
        truck::{RADIUS, Shock, Truck},
    },
    settings::Tweaks,
};

const ALIVE: &str = "Box3D owns the body";

/// Marks the shapes that stand still, which are all a walker minds.
const GROUND: u64 = 2;
/// Marks the shapes in the back layer.
const BACK: u64 = 8;
/// A wheel's base drive torque and brake torque, in newton meters.
const TORQUE: f32 = 26.0;
const BRAKE: f32 = 42.0;
/// How far ahead of the car its motors aim, for they never quite reach their speed.
const CHASE: f32 = 1.1;
/// What more it takes for each m/s. The wheels have flat sides, so they roll worse when fast.
const DRAG: f32 = 2.5;
/// Where bodies are kept that a recording has not come to yet.
const NOWHERE: Vec3 = Vec3::new(0.0, -1000.0, 0.0);

/// A machine, and what it was last told.
enum Machine {
    /// The player's, and any that race it.
    Cars(Vec<rig::Motors>),
    Walker(Gait, Capsule),
    Water(Water),
    Wind,
}

pub struct Box3d {
    foundation: &'static Foundation,
    world: boxddd::World,
    bodies: Vec<BodyId>,
    shapes: Vec<ShapeId>,
    /// Each shape, how many times the usual friction it has, and its own bounce.
    surfaces: Vec<(ShapeId, f32, Option<f32>)>,
    joints: Vec<JointId>,
    /// Whether anything is welded, which takes more substeps to hold firm.
    welded: bool,
    machine: Option<Machine>,
    /// Substeps beyond what the tweaks say.
    passes: i32,
    /// Seconds since the scene began.
    time: f32,
    recording: Option<Recording>,
    player: Option<Player>,
    tweaks: Tweaks,
}

fn vector(v: Vec3) -> boxddd::Vec3 {
    boxddd::Vec3::new(v.x, v.y, v.z)
}

fn rotation(q: Quat) -> boxddd::Quat {
    boxddd::Quat {
        v: boxddd::Vec3::new(q.x, q.y, q.z),
        s: q.w,
    }
}

impl Box3d {
    pub fn new(tweaks: &Tweaks) -> Self {
        // One foundation serves the whole process.
        let foundation = Foundation::get()
            .or_else(|_| Foundation::initialize_default())
            .expect("Box3D starts");
        let world = foundation
            .create_world(foundation.world_def_builder().build())
            .expect("Box3D has room for another world");
        let mut this = Self {
            foundation,
            world,
            bodies: Vec::new(),
            shapes: Vec::new(),
            surfaces: Vec::new(),
            joints: Vec::new(),
            welded: false,
            machine: None,
            passes: 0,
            time: 0.0,
            recording: None,
            player: None,
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }
}

impl Drop for Box3d {
    fn drop(&mut self) {
        if let Some(recording) = &self.recording {
            recording.stop(&mut self.world);
        }
    }
}

impl Box3d {
    /// Keeps a body at its depth. Bodies have no such lock of their own, so a joint to a spot
    /// that never moves does it.
    fn float(&mut self, id: BodyId, body: &Body) {
        let at = vector(body.at * Vec3::Z);
        let anchor = self.foundation.body_def_builder().position(at).build();
        let anchor = self.world.create_body(anchor).expect("the spot is valid");
        let mut lock = MotionLockJointDef::new(anchor, id).local_frame_b(Transform::new(
            vector(Vec3::ZERO),
            rotation(body.turn.inverse()),
        ));
        lock.lock_linear_z = body.planar || !body.roams;
        lock.lock_angular_xy = body.planar || body.level;
        self.world.create_joint(lock).expect("the joint is valid");
    }

    /// Fits a truck with its springs and motors.
    fn car(&mut self, truck: &Truck, bodies: &[Body]) -> rig::Motors {
        // The first of the bits that tell trucks apart.
        const TRUCK: u64 = 4;
        let own = TRUCK << truck.order;
        // An individual CCD sweep can stop a link or tire part way through a step
        // while its pivots keep going. Base fast motion on the wheel diameter,
        // not on the thickness of a link. A rolling tread travels twice as far.
        for k in truck.bodies() {
            let filter = Filter {
                category_bits: own,
                mask_bits: if truck.feels(k) { !own } else { 0 },
                ..Default::default()
            };
            self.world
                .set_shape_filter(self.shapes[k], filter, true)
                .expect(ALIVE);
            let extent = bodies[k].shape.half_extents().min_element();
            let rolling = truck.wheels.contains(&k);
            let sweep = if rolling { 4.0 } else { 2.0 } * RADIUS;
            self.world
                .set_body_safety_factor(self.bodies[k], sweep / extent)
                .expect(ALIVE);
            if rolling {
                self.world
                    .set_body_fast_rotation_allowed(self.bodies[k], true)
                    .expect(ALIVE);
            }
        }
        if truck.slim {
            // A tire with square shoulders lets go sideways at speed, however much it grips. So
            // a ball meets the ground in its place, and the tire meets only the other trucks.
            const REST: u64 = 1 | GROUND;
            for k in truck.wheels {
                let filter = |mask_bits| Filter {
                    category_bits: own,
                    mask_bits,
                    ..Default::default()
                };
                self.world
                    .set_shape_filter(self.shapes[k], filter(!own & !REST), true)
                    .expect(ALIVE);
                let (grip, bounce) = (bodies[k].grip, bodies[k].bounce);
                let surface = self
                    .foundation
                    .shape_def_builder()
                    .density(0.0)
                    .friction(self.tweaks.friction * grip)
                    .restitution(bounce.unwrap_or(self.tweaks.bounce))
                    .filter(filter(REST))
                    .build();
                let ball = Sphere::new(boxddd::Vec3::new(0.0, 0.0, 0.0), RADIUS);
                let shape = self
                    .world
                    .create_sphere_shape(self.bodies[k], &surface, &ball)
                    .expect("the shape is valid");
                self.surfaces.push((shape, grip, bounce));
            }
        }
        for &joint in &self.joints {
            self.world
                .set_joint_constraint_tuning(joint, JointTuning::new(105.0, 1.2))
                .expect(ALIVE);
        }
        for shock in truck.shocks {
            let pin = |at| Transform::new(vector(at), rotation(Quat::IDENTITY));
            let length = shock.span.length();
            // A truck in a race rides on stiffer springs, or it wallows.
            let (free, hertz, damping) = match truck.slim {
                true => (length + 0.07, 10.0, 2.0),
                false => (shock.free_length(), 7.5, 2.5),
            };
            let spring = DistanceJointDef::new(self.bodies[truck.chassis], self.bodies[shock.arm])
                .local_frame_a(pin(shock.top))
                .local_frame_b(pin(shock.foot))
                .length(free)
                .spring(true, hertz, damping)
                .limit(true, length - Shock::BUMP, length + Shock::DROOP);
            self.world.create_joint(spring).expect("the shock fits");
        }
        for k in truck.spin {
            self.world
                .enable_revolute_joint_motor(self.joints[k], true)
                .expect(ALIVE);
        }
        for hub in truck.front {
            let joint = self.joints[hub.steer];
            self.world
                .enable_revolute_joint_spring(joint, true)
                .expect(ALIVE);
            self.world
                .set_revolute_joint_spring_hertz(joint, 52.0)
                .expect(ALIVE);
            self.world
                .set_revolute_joint_spring_damping_ratio(joint, 1.0)
                .expect(ALIVE);
            self.world
                .set_revolute_joint_max_spring_torque(joint, 180.0)
                .expect(ALIVE);
        }
        rig::Motors::new(truck)
    }

    /// Moves the machine on before a step.
    fn work(&mut self, dt: f32) -> boxddd::Result<()> {
        self.time += dt;
        match &mut self.machine {
            None => {}
            Some(Machine::Cars(cars)) => {
                for car in cars {
                    let id = self.bodies[car.chassis];
                    let turn = self.world.body_rotation(id)?;
                    let turn = Quat::from_xyzw(turn.v.x, turn.v.y, turn.v.z, turn.s);
                    let velocity = self.world.body_linear_velocity(id)?;
                    let velocity = Vec3::new(velocity.x, velocity.y, velocity.z);
                    let targets = car.targets(dt, velocity.dot(turn * Vec3::Z));
                    let speed = velocity.dot(turn * Vec3::Z);
                    let at = self.world.body_position(id)?;
                    let spin = self.world.body_angular_velocity(id)?;
                    let frame = rig::Motion {
                        at: Vec3::new(at.x, at.y, at.z),
                        turn,
                        velocity,
                        spin: Vec3::new(spin.x, spin.y, spin.z),
                    };
                    let mut wheels = [Vec3::ZERO; 4];
                    for (wheel, k) in wheels.iter_mut().zip(car.wheels) {
                        let at = self.world.body_position(self.bodies[k])?;
                        *wheel = Vec3::new(at.x, at.y, at.z);
                    }
                    if let Some((push, spin)) = car.steady(dt, frame, wheels) {
                        self.world
                            .set_body_linear_velocity(id, vector(velocity + push))?;
                        self.world
                            .set_body_angular_velocity(id, vector(frame.spin + spin))?;
                    }
                    if car.to != Vec3::ZERO {
                        self.world.set_body_awake(id, true)?;
                    }
                    let torque = if targets.braking {
                        BRAKE
                    } else {
                        TORQUE + DRAG * speed.abs()
                    } + targets.extra_torque;
                    let torque = torque * targets.share;
                    for (k, rate) in car.spin.into_iter().zip(targets.rates) {
                        let wheel = self.joints[k];
                        self.world
                            .set_revolute_joint_motor_speed(wheel, rate * CHASE)?;
                        self.world
                            .set_revolute_joint_max_motor_torque(wheel, torque)?;
                    }
                    for (k, angle) in car.steer.into_iter().zip(targets.angles) {
                        self.world
                            .set_revolute_joint_target_angle(self.joints[k], angle)?;
                    }
                }
            }
            Some(Machine::Walker(gait, capsule)) => {
                let id = self.bodies[gait.body];
                let at = self.world.body_position(id)?;
                let mut at = Vec3::new(at.x, at.y, at.z);
                let stride = gait.stride(dt, self.tweaks.gravity);
                let goal = at + stride * dt;
                let filter = QueryFilter::new().mask_bits(GROUND);
                let mut planes = Vec::new();
                // The way Box3D's own mover goes: find what is in the way, solve for the
                // nearest free spot, and sweep there.
                for _ in 0..5 {
                    planes = self
                        .world
                        .collide_mover(vector(at), capsule, filter)?
                        .iter()
                        .map(|found| CollisionPlane::new(found.plane, f32::MAX, true))
                        .collect::<boxddd::Result<_>>()?;
                    let mut by = goal - at;
                    if !planes.is_empty() {
                        let free = solve_planes(vector(by), &mut planes)?.delta;
                        by = Vec3::new(free.x, free.y, free.z);
                    }
                    let share = self
                        .world
                        .cast_mover(vector(at), capsule, vector(by), filter)?;
                    at += by * share;
                    if by.length() < 0.001 {
                        break;
                    }
                }
                if !planes.is_empty() {
                    gait.fall = clip_vector(vector(stride), &planes)?.y.min(0.0);
                }
                let target = WorldTransform::new(vector(at).into(), rotation(gait.turn));
                self.world.set_body_target_transform(id, target, dt, true)?;
            }
            Some(Machine::Water(water)) => {
                for (&id, &shape) in self.bodies.iter().zip(&self.shapes) {
                    let at = self.world.body_position(id)?;
                    let inside = (water.low.x..water.high.x).contains(&at.x)
                        && (water.low.z..water.high.z).contains(&at.z);
                    if inside && self.world.body_awake(id)? {
                        let (up, still) = (vector(Vec3::Y), vector(Vec3::ZERO));
                        let top = vector(water.high);
                        self.world
                            .apply_buoyancy(shape, up, top, 1.0, still, 2.5, 1.0, false)?;
                    }
                }
            }
            Some(Machine::Wind) => {
                let wind = vector(rig::wind(self.time));
                for &shape in &self.shapes {
                    self.world.apply_shape_wind(shape, wind, 1.0, 0.5, true)?;
                }
            }
        }
        Ok(())
    }
}

impl World for Box3d {
    fn add(&mut self, body: &Body) {
        let kind = if body.guided {
            BodyType::Kinematic
        } else if body.fixed {
            BodyType::Static
        } else {
            BodyType::Dynamic
        };
        let id = self
            .world
            .create_body(
                self.foundation
                    .body_def_builder()
                    .body_type(kind)
                    .position(vector(body.at))
                    .rotation(rotation(body.turn))
                    .linear_velocity(vector(body.velocity))
                    .linear_damping(body.drag)
                    .angular_damping(body.drag)
                    .gravity_scale(if body.afloat { 0.0 } else { 1.0 })
                    .build(),
            )
            .expect("the body is valid");
        let (own, others) = match body.layer {
            Layer::Front if body.fixed => (1 | GROUND, u64::MAX),
            Layer::Front => (1, u64::MAX),
            Layer::Back => (BACK, !BACK),
            Layer::Ghost => (0, 0),
        };
        let surface = self
            .foundation
            .shape_def_builder()
            .density(body.density)
            .friction(self.tweaks.friction * body.grip)
            .restitution(body.bounce.unwrap_or(self.tweaks.bounce))
            .filter(Filter {
                category_bits: own,
                mask_bits: others,
                ..Default::default()
            })
            .build();
        let shape = match body.shape {
            Shape::Ball(r) | Shape::Polygon(_, r) | Shape::Cup(r, _) | Shape::Globe(_, r) => {
                let ball = Sphere::new(boxddd::Vec3::new(0.0, 0.0, 0.0), r);
                self.world.create_sphere_shape(id, &surface, &ball)
            }
            Shape::Cuboid(_) | Shape::Die(_) => {
                let half = body.shape.half_extents();
                let hull = BoxHull::new(half.x, half.y, half.z).expect("a box has size");
                self.world.create_hull_shape(id, &surface, &hull)
            }
            Shape::Land(land) if body.fixed => {
                let points: Vec<_> = land.points.iter().copied().map(vector).collect();
                let corners: Vec<i32> =
                    land.triangles.iter().flatten().map(|&k| k as i32).collect();
                // A tire must not trip over the edges between triangles.
                let mesh = MeshDataBuilder::new(points, corners)
                    .weld_vertices(true)
                    .weld_tolerance(0.001)
                    .identify_edges(true)
                    .build()
                    .expect("a land has triangles");
                self.world
                    .create_mesh_shape(id, &surface, mesh, vector(Vec3::ONE))
            }
            Shape::Land(land) => {
                let points: Vec<_> = land.points.iter().copied().map(vector).collect();
                let hull = Hull::from_points(points, 32).expect("a prop has volume");
                self.world.create_created_hull_shape(id, &surface, &hull)
            }
            Shape::Capsule(half, r) => {
                let capsule = Capsule::new(
                    boxddd::Vec3::new(0.0, -half, 0.0),
                    boxddd::Vec3::new(0.0, half, 0.0),
                    r,
                );
                self.world.create_capsule_shape(id, &surface, &capsule)
            }
            Shape::Gear(..)
            | Shape::Rock(..)
            | Shape::Tile(..)
            | Shape::Bin(..)
            | Shape::Semi(_)
            | Shape::Cab(..) => {
                let mut shapes = body.shape.prisms().into_iter().map(|prism| {
                    let points: Vec<_> = prism.points().map(vector).collect();
                    let hull = Hull::from_points(points, 64).expect("a prism has volume");
                    self.world.create_created_hull_shape(id, &surface, &hull)
                });
                let first = shapes.next().expect("a gear has a disk");
                let rest: Vec<ShapeId> = shapes
                    .collect::<boxddd::Result<_>>()
                    .expect("the shape is valid");
                self.surfaces
                    .extend(rest.iter().map(|&k| (k, body.grip, body.bounce)));
                first
            }
            Shape::Wedge(_) | Shape::Drum(..) => {
                let points = body.shape.hull().unwrap_or_default();
                let points: Vec<_> = points.into_iter().map(vector).collect();
                let hull = Hull::from_points(&points, points.len() as i32);
                let hull = hull.expect("a hull has volume");
                self.world.create_created_hull_shape(id, &surface, &hull)
            }
            Shape::Wheel(half, r) => {
                // A coarse tread bounces from one flat to the next under hard acceleration.
                // The hull needs three edges per side out of Box3D's limit of 128.
                const SIDES: usize = 40;
                let rim: Vec<boxddd::Vec3> = (0..2 * SIDES)
                    .map(|k| {
                        let (y, z) =
                            ((k % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                        let side = if k < SIDES { half } else { -half };
                        boxddd::Vec3::new(side, y * r, z * r)
                    })
                    .collect();
                let hull = Hull::from_points(&rim, rim.len() as i32).expect("a wheel has size");
                self.world.create_created_hull_shape(id, &surface, &hull)
            }
        }
        .expect("the shape is valid");
        if body.ballast > 0.0 && !body.fixed {
            self.world
                .body_mass_data(id)
                .and_then(|mut weight| {
                    weight.center = vector(Vec3::NEG_Y * body.ballast);
                    self.world.set_body_mass_data(id, weight)
                })
                .expect(ALIVE);
        }
        if body.planar || (body.afloat && !(body.roams && !body.level)) {
            self.float(id, body);
        }
        self.shapes.push(shape);
        self.surfaces.push((shape, body.grip, body.bounce));
        self.bodies.push(id);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        // A slide moves along x of its own frame, and a hinge turns about z.
        let turn = match (joint.slide, joint.axis) {
            (Some(way), _) => Quat::from_rotation_arc(Vec3::X, way),
            (None, Some(axis)) => Quat::from_rotation_arc(Vec3::Z, axis),
            (None, None) => Quat::IDENTITY,
        };
        let frame = |k: usize| {
            let back = bodies[k].turn.inverse();
            Transform::new(
                vector(back * (joint.anchor - bodies[k].at)),
                rotation(back * turn),
            )
        };
        let (a, b) = (self.bodies[joint.a], self.bodies[joint.b]);
        let limited = joint.limits.is_some();
        let (low, high) = joint.limits.unwrap_or_default();
        if joint.slide.is_some() {
            let slide = PrismaticJointDef::new(a, b)
                .local_frame_a(frame(joint.a))
                .local_frame_b(frame(joint.b))
                .limit(limited, low, high)
                .motor(joint.hold > 0.0, 0.0, joint.hold);
            let slide = self.world.create_joint(slide).expect("the joint is valid");
            self.joints.push(slide);
            return;
        }
        if joint.axis.is_some() {
            let hinge = RevoluteJointDef::new(a, b)
                .local_frame_a(frame(joint.a))
                .local_frame_b(frame(joint.b))
                .limit(limited, low, high)
                .motor(joint.hold > 0.0, 0.0, joint.hold);
            let hinge = self.world.create_joint(hinge).expect("the joint is valid");
            self.joints.push(hinge);
            return;
        }
        let socket = SphericalJointDef::new(a, b)
            .local_frame_a(frame(joint.a))
            .local_frame_b(frame(joint.b));
        let socket = self.world.create_joint(socket).expect("the joint is valid");
        self.joints.push(socket);
    }

    fn pull(&self, joint: usize) -> f32 {
        self.world
            .joint_constraint_force(self.joints[joint])
            .map_or(0.0, |force| Vec3::new(force.x, force.y, force.z).length())
    }

    fn weld(&mut self, weld: &Weld, bodies: &[Body]) {
        // Both frames lie along the axes of the world.
        let frame = |k: usize| {
            let back = bodies[k].turn.inverse();
            let at = vector(back * (weld.at - bodies[k].at));
            Transform::new(at, rotation(back))
        };
        let weld = WeldJointDef::new(self.bodies[weld.a], self.bodies[weld.b])
            .local_frame_a(frame(weld.a))
            .local_frame_b(frame(weld.b));
        let weld = self.world.create_joint(weld).expect("the weld is valid");
        self.joints.push(weld);
        self.welded = true;
    }

    fn strain(&self, joint: usize) -> (Vec3, Vec3) {
        let joint = self.joints[joint];
        let given = |found: boxddd::Result<boxddd::Vec3>| {
            found.map_or(Vec3::ZERO, |all| Vec3::new(all.x, all.y, all.z))
        };
        (
            given(self.world.joint_constraint_force(joint)),
            given(self.world.joint_constraint_torque(joint)),
        )
    }

    fn cut(&mut self, joint: usize) {
        if let Err(error) = self.world.destroy_joint(self.joints[joint], true) {
            log::error!("Box3D kept a joint: {error}");
        }
    }

    fn tether(&mut self, a: usize, b: usize) {
        let length = self.pose(a).0.distance(self.pose(b).0);
        // Only a spring may have limits, so it is one without any strength.
        let cable = DistanceJointDef::new(self.bodies[a], self.bodies[b])
            .length(length)
            .spring(true, 0.0, 0.0)
            .limit(true, 0.05, length);
        let cable = self.world.create_joint(cable).expect("the cable fits");
        self.joints.push(cable);
    }

    fn crank(&mut self, joint: usize, rate: f32, torque: f32) {
        let joint = self.joints[joint];
        self.world
            .set_revolute_joint_motor_speed(joint, rate)
            .and_then(|()| {
                self.world
                    .set_revolute_joint_max_motor_torque(joint, torque)
            })
            .and_then(|()| self.world.wake_joint_bodies(joint))
            .expect("Box3D owns the hinge");
    }

    fn brace(&mut self, passes: u32) {
        self.passes = passes as i32;
    }

    fn free(&mut self, joint: usize) {
        let joint = self.joints[joint];
        self.world
            .enable_revolute_joint_limit(joint, false)
            .and_then(|()| self.world.wake_joint_bodies(joint))
            .expect("Box3D owns the hinge");
    }

    fn drive(&mut self, joint: usize, speed: f32, push: f32) {
        let joint = self.joints[joint];
        self.world
            .set_prismatic_joint_motor_speed(joint, speed)
            .and_then(|()| self.world.set_prismatic_joint_max_motor_force(joint, push))
            .and_then(|()| self.world.wake_joint_bodies(joint))
            .expect("Box3D owns the slide");
    }

    fn touched(&self, body: usize, least: f32) -> bool {
        let own = self.bodies[body];
        let contacts = self.world.body_contacts(own).unwrap_or_default();
        contacts.iter().any(|contact| {
            let touches = contact
                .manifolds
                .iter()
                .any(|manifold| !manifold.points().is_empty());
            touches
                && [contact.shape_id_a, contact.shape_id_b]
                    .iter()
                    .any(|&shape| {
                        let other = self.world.shape_body(shape).ok();
                        let other = other.filter(|other| *other != own);
                        other.is_some_and(|other| {
                            self.world.body_type(other).ok() == Some(BodyType::Dynamic)
                                && self.world.body_mass(other).is_ok_and(|mass| mass > least)
                        })
                    })
        })
    }

    fn rig(&mut self, rig: &Rig, bodies: &[Body]) {
        self.machine = match rig {
            Rig::Car(truck) => Some(Machine::Cars(vec![self.car(truck, bodies)])),
            Rig::Walker(body) => {
                self.world
                    .set_body_type(self.bodies[*body], BodyType::Kinematic)
                    .expect(ALIVE);
                let Shape::Capsule(half, r) = bodies[*body].shape else {
                    return;
                };
                let (low, high) = (vector(Vec3::NEG_Y * half), vector(Vec3::Y * half));
                Some(Machine::Walker(
                    Gait::new(*body),
                    Capsule::new(low, high, r),
                ))
            }
            Rig::Water(water) => Some(Machine::Water(*water)),
            Rig::Wind => Some(Machine::Wind),
            Rig::Arm { .. } | Rig::Pulleys(_) => None,
        };
    }

    fn steer(&mut self, to: Vec3) {
        match &mut self.machine {
            Some(Machine::Cars(cars)) => cars[0].to = to,
            Some(Machine::Walker(gait, _)) => gait.to = to,
            _ => {}
        }
    }

    fn rival(&mut self, truck: &Truck, bodies: &[Body]) {
        let motors = self.car(truck, bodies);
        if let Some(Machine::Cars(cars)) = &mut self.machine {
            cars.push(motors);
        }
    }

    fn urge(&mut self, rival: usize, to: Vec3) {
        if let Some(Machine::Cars(cars)) = &mut self.machine {
            cars[rival + 1].to = to;
        }
    }

    fn record(&mut self) {
        self.recording = Recording::start(&mut self.world);
    }

    fn rewind(&mut self) -> Option<u32> {
        let recording = self.recording.take()?;
        recording.stop(&mut self.world);
        let player = recording.play()?;
        let steps = player.steps();
        self.player = (steps > 0).then_some(player);
        self.player.is_some().then_some(steps)
    }

    fn seek(&mut self, step: u32) {
        if let Some(player) = &mut self.player {
            player.seek(step);
        }
    }

    fn resume(&mut self) {
        self.player = None;
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        if let Err(error) = self.work(dt) {
            log::error!("Box3D did not move the machine: {error}");
        }
        // A closed linkage needs several passes through all the joints, even on the
        // slowest step rate. The substep control adds accuracy on top of those passes.
        let extra = if matches!(self.machine, Some(Machine::Cars(_))) {
            (dt * 240.0).round() as i32
        } else if self.welded {
            super::FIRM as i32
        } else {
            self.passes
        };
        if let Err(error) = self
            .world
            .step(dt, tweaks.substeps as i32 + extra)
            .and_then(|outcome| outcome.into_result())
        {
            log::error!("Box3D step failed: {error}");
        }
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        if let Some(player) = &self.player {
            return player.pose(body).unwrap_or((NOWHERE, Quat::IDENTITY));
        }
        let id = self.bodies[body];
        let at = self.world.body_position(id).expect(ALIVE);
        let turn = self.world.body_rotation(id).expect(ALIVE);
        (
            Vec3::new(at.x, at.y, at.z),
            Quat::from_xyzw(turn.v.x, turn.v.y, turn.v.z, turn.s),
        )
    }

    fn velocity(&self, body: usize) -> Vec3 {
        if let Some(player) = &self.player {
            return player.velocity(body);
        }
        let velocity = self
            .world
            .body_linear_velocity(self.bodies[body])
            .expect(ALIVE);
        Vec3::new(velocity.x, velocity.y, velocity.z)
    }

    fn push(&mut self, body: usize, velocity: Vec3) {
        let id = self.bodies[body];
        self.world.set_body_awake(id, true).expect(ALIVE);
        self.world
            .set_body_linear_velocity(id, vector(velocity))
            .expect(ALIVE);
    }

    fn place(&mut self, body: usize, at: Vec3, turn: Quat) {
        let id = self.bodies[body];
        self.world
            .set_body_transform(id, vector(at), rotation(turn))
            .and_then(|()| self.world.set_body_linear_velocity(id, vector(Vec3::ZERO)))
            .and_then(|()| self.world.set_body_angular_velocity(id, vector(Vec3::ZERO)))
            .and_then(|()| self.world.set_body_awake(id, true))
            .expect(ALIVE);
    }

    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, dt: f32) {
        let to = WorldTransform::new(vector(at).into(), rotation(turn));
        self.world
            .set_body_target_transform(self.bodies[body], to, dt, true)
            .expect(ALIVE);
    }

    fn spin(&mut self, body: usize, rate: Vec3) {
        let id = self.bodies[body];
        self.world.set_body_awake(id, true).expect(ALIVE);
        self.world
            .set_body_angular_velocity(id, vector(rate))
            .expect(ALIVE);
    }

    fn shove(&mut self, body: usize, impulse: Vec3, at: Vec3) {
        self.world
            .apply_linear_impulse(self.bodies[body], vector(impulse), vector(at), true)
            .expect(ALIVE);
    }

    fn friction(&self) -> f32 {
        self.tweaks.friction
    }

    fn shift(&mut self, body: usize, at: Vec3) {
        let id = self.bodies[body];
        let turn = self.world.body_rotation(id).expect(ALIVE);
        self.world
            .set_body_transform(id, vector(at), turn)
            .expect(ALIVE);
    }

    fn remove(&mut self, body: usize) {
        self.place(body, AWAY, Quat::IDENTITY);
        self.world.disable_body(self.bodies[body]).expect(ALIVE);
    }

    fn asleep(&self, body: usize) -> bool {
        if let Some(player) = &self.player {
            return player.asleep(body);
        }
        !self.world.body_awake(self.bodies[body]).expect(ALIVE)
    }

    fn counts(&self) -> Counts {
        let counters = self.world.counters().expect("the world is idle");
        Counts {
            awake: self.world.awake_body_count().unwrap_or_default() as usize,
            contacts: counters.contact_count as usize,
            joints: counters.joint_count as usize,
            islands: Some(counters.island_count as usize),
            memory: Some(counters.byte_count as usize),
        }
    }

    fn contacts(&self, out: &mut Vec<Vec3>) {
        if self.player.is_some() {
            return;
        }
        for &id in &self.bodies {
            let Ok(contacts) = self.world.body_contacts(id) else {
                continue;
            };
            for contact in contacts {
                // Both bodies list the contact; take it from the first alone.
                if self.world.shape_body(contact.shape_id_a).ok() != Some(id) {
                    continue;
                }
                let center = self.world.body_world_center_of_mass(id).expect(ALIVE);
                out.extend(contact.manifolds.iter().flat_map(|manifold| {
                    manifold.points().iter().map(|point| {
                        Vec3::new(
                            center.x + point.anchor_a.x,
                            center.y + point.anchor_a.y,
                            center.z + point.anchor_a.z,
                        )
                    })
                }));
            }
        }
    }

    fn blast(&mut self, center: Vec3, reach: f32, strength: f32) -> bool {
        let blast = ExplosionDef {
            position: vector(center).into(),
            radius: reach * 0.15,
            falloff: reach * 0.85,
            // Its push grows with the side a body shows, and the weight with its volume.
            impulse_per_area: strength * 0.5,
            ..Default::default()
        };
        if let Err(error) = self.world.explode(&blast) {
            log::error!("Box3D did not explode: {error}");
        }
        true
    }

    fn tilt(&mut self, gravity: Vec3) {
        self.world
            .set_gravity(vector(gravity))
            .expect("the world is idle");
    }

    fn rouse(&mut self) {
        for &id in &self.bodies {
            self.world.set_body_awake(id, true).expect(ALIVE);
        }
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        let gravity = Vec3::new(tweaks.wind, -tweaks.gravity, 0.0);
        self.world
            .set_gravity(vector(gravity))
            .and_then(|()| self.world.enable_sleeping(tweaks.sleeping))
            .expect("the world is idle");
        for &(id, grip, bounce) in &self.surfaces {
            self.world
                .set_shape_friction(id, tweaks.friction * grip)
                .and_then(|()| {
                    self.world
                        .set_shape_restitution(id, bounce.unwrap_or(tweaks.bounce))
                })
                .expect("Box3D owns the shape");
        }
        self.rouse();
    }
}
