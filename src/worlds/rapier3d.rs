use bevy::math::{Mat3, Quat, Vec3};
use rapier3d::{
    control::{CharacterAutostep, CharacterLength, KinematicCharacterController},
    math::DVector,
    prelude::*,
};

use super::{
    AWAY, Cloth, Clutch, Counts, World,
    rig::{self, Gait},
};
use crate::{
    scene::{
        Body, Joint, Layer, Rig, Shape, Sheet, Weld,
        truck::{RADIUS, Shock, Truck},
    },
    settings::Tweaks,
    sim::Ray,
};

/// How far a cloth's thread stretches before it breaks, as a share of its length.
const TEAR: f32 = 0.15;
/// How many threads a cloth loses in one step. A blast that broke them all at once would hold
/// up the frame.
const MOST_TEARS: u32 = 16;
/// The smallest piece that comes off, in triangles.
const SCRAP: u32 = 30;
/// How long a cable takes to stop what jerks at it, in seconds, for it gives a little.
const GIVE: f32 = 0.15;
/// How far around a finger a cloth is held, in meters.
const HANDFUL: f32 = 0.35;
/// Where a piece of cloth that fell off the floor is forgotten.
const ABYSS: f32 = -15.0;

/// How firmly a weld holds: with a spring of so many hertz, much damped, about as in Box3D. A stiffer
/// one answers every knock with a load that breaks it.
const WELD: SpringCoefficients<f32> = SpringCoefficients {
    natural_frequency: 120.0,
    damping_ratio: 2.0,
};
/// How firmly an arm's motors hold it.
const STIFFNESS: f32 = 220.0;
const DAMPING: f32 = 26.0;
/// How far an arm's hand aims ahead of where it is, in meters.
const LUNGE: f32 = 1.2;

/// A machine, and what it was last told.
enum Machine {
    /// The player's, and any that race it.
    Cars(Vec<rig::Motors>),
    Walker(Gait),
    Arm {
        hand: MultibodyJointHandle,
        to: Option<Vec3>,
    },
}

pub struct Rapier {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    joints: Vec<ImpulseJointHandle>,
    /// Each collider, how many times the usual friction it has, and its own bounce.
    surfaces: Vec<(ColliderHandle, f32, Option<f32>)>,
    /// The impulse each joint met at the start of the last step.
    jerks: Vec<f32>,
    machine: Option<Machine>,
    /// Whether anything is welded, which takes more passes to hold firm.
    welded: bool,
    /// Solver iterations beyond what the tweaks say.
    passes: usize,
    tweaks: Tweaks,
}

impl Rapier {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut this = Self {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
            joints: Vec::new(),
            surfaces: Vec::new(),
            jerks: Vec::new(),
            machine: None,
            welded: false,
            passes: 0,
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn body(&self, k: usize) -> &RigidBody {
        &self.world.bodies[self.bodies[k]]
    }

    /// The impulse it takes to stop the two ends of a joint from parting.
    fn jerk(&self, joint: ImpulseJointHandle) -> f32 {
        let Some(joint) = self.world.impulse_joints.get(joint) else {
            return 0.0;
        };
        let (mut parting, mut give) = (Vec3::ZERO, Mat3::ZERO);
        for (body, anchor, side) in [
            (joint.body1(), joint.data.local_anchor1(), -1.0),
            (joint.body2(), joint.data.local_anchor2(), 1.0),
        ] {
            let body = &self.world.bodies[body];
            let at = body.position().transform_point(anchor);
            parting += body.velocity_at_point(at) * side;
            if !body.is_dynamic() {
                continue;
            }
            // How the anchor moves when pushed along each axis.
            let mass = body.mass_properties();
            let arm = at - mass.world_com;
            let answer = |push: Vec3| {
                let spin = mass.effective_world_inv_inertia.mul_vec(arm.cross(push));
                mass.effective_inv_mass * push + spin.cross(arm)
            };
            give += Mat3::from_cols(answer(Vec3::X), answer(Vec3::Y), answer(Vec3::Z));
        }
        let delta = if give.determinant().abs() > 1e-12 {
            give.inverse() * parting
        } else {
            // Planar bodies lock Z translation; solve the 2x2 X-Y submatrix.
            let det = give.x_axis.x * give.y_axis.y - give.x_axis.y * give.y_axis.x;
            if det.abs() > 1e-12 {
                Vec3::new(
                    (give.y_axis.y * parting.x - give.y_axis.x * parting.y) / det,
                    (-give.x_axis.y * parting.x + give.x_axis.x * parting.y) / det,
                    0.0,
                )
            } else {
                Vec3::ZERO
            }
        };
        delta.length()
    }

    fn soft(&self, k: usize) -> Option<(SoftBodyHandle, &SoftBody)> {
        self.world.soft_bodies.iter().nth(k)
    }

    /// The free particles of soft body `k` around `at`.
    fn handful(&self, k: usize, at: Vec3) -> Option<Clutch> {
        let (_, body) = self.soft(k)?;
        let particles: Vec<usize> = (0..body.num_particles())
            .filter(|&k| !body.particles()[k].is_pinned())
            .filter(|&k| body.particle_position(k).distance(at) < HANDFUL)
            .collect();
        (!particles.is_empty()).then(|| Clutch {
            body: k,
            particles,
            version: body.topology_version(),
        })
    }
}

impl Rapier {
    /// Fits a truck with its springs, and gives its motors.
    fn car(&mut self, truck: &Truck) -> rig::Motors {
        // The frame spans the wheel wells. Let the arms and tires move through
        // that space while all parts still strike the track, the crates and other trucks.
        let own = Group::from_bits_retain(Group::GROUP_2.bits() << truck.order);
        let group = InteractionGroups::new(own, !own, InteractionTestMode::And);
        for k in truck.wheels {
            let wheel = &mut self.world.bodies[self.bodies[k]];
            wheel.set_allow_fast_rotation(true);
            wheel.set_soft_ccd_prediction(0.25);
        }
        for k in truck.bodies() {
            let handle = self.body(k).colliders()[0];
            self.world.colliders[handle].set_collision_groups(if truck.feels(k) {
                group
            } else {
                InteractionGroups::none()
            });
        }
        if truck.slim {
            // A tire with square shoulders lets go sideways at speed, however much it grips. So
            // a ball meets the ground in its place, and the tire meets only the other trucks.
            const REST: Group = Group::GROUP_1;
            for (_, other) in self.world.all_colliders_mut() {
                if other.collision_groups() == InteractionGroups::all() {
                    other.set_collision_groups(InteractionGroups::new(
                        REST,
                        Group::ALL,
                        InteractionTestMode::And,
                    ));
                }
            }
            for k in truck.wheels {
                let tire = self.body(k).colliders()[0];
                let tire = &mut self.world.colliders[tire];
                let test = InteractionTestMode::And;
                tire.set_collision_groups(InteractionGroups::new(own, !own & !REST, test));
                let &(_, grip, bounce) = &self.surfaces[k];
                let ball = ColliderBuilder::ball(RADIUS)
                    .density(0.0)
                    .friction(self.tweaks.friction * grip)
                    .restitution(bounce.unwrap_or(self.tweaks.bounce))
                    .collision_groups(InteractionGroups::new(own, REST, test));
                let ball = self.world.insert_collider(ball, Some(self.bodies[k]));
                self.surfaces.push((ball, grip, bounce));
            }
        }
        for shock in truck.shocks {
            let a = self.bodies[truck.chassis];
            let b = self.bodies[shock.arm];
            // A truck in a race rides on springs that are twice as stiff, or it wallows.
            let (length, stiff, damping) = match truck.slim {
                true => (shock.span.length() + 0.065, 2000.0, 170.0),
                false => (shock.free_length(), 1000.0, 140.0),
            };
            let spring = SpringJointBuilder::new(length, stiff, damping)
                .local_anchor1(shock.top)
                .local_anchor2(shock.foot)
                .contacts_enabled(false);
            self.world.insert_impulse_joint(a, b, spring);
            // Bump stop and droop strap measure vertical travel in the frame.
            let height = shock.span.y;
            let stops = GenericJointBuilder::new(JointAxesMask::empty())
                .local_anchor1(shock.top)
                .local_anchor2(shock.foot)
                .limits(
                    JointAxis::LinY,
                    [height - Shock::DROOP, height + Shock::BUMP],
                )
                .contacts_enabled(false);
            self.world.insert_impulse_joint(a, b, stops);
        }
        rig::Motors::new(truck)
    }

    /// Moves the machine on before a step.
    fn work(&mut self, dt: f32) {
        let gravity = self.tweaks.gravity;
        let world = &mut self.world;
        match &mut self.machine {
            None => {}
            Some(Machine::Cars(cars)) => {
                for car in cars {
                    let wheels = car
                        .wheels
                        .map(|k| world.bodies[self.bodies[k]].translation());
                    let chassis = &mut world.bodies[self.bodies[car.chassis]];
                    if car.to != Vec3::ZERO {
                        chassis.wake_up(true);
                    }
                    let speed = chassis.linvel().dot(chassis.position().rotation * Vec3::Z);
                    let targets = car.targets(dt, speed);
                    let frame = rig::Motion {
                        at: chassis.translation(),
                        turn: chassis.position().rotation,
                        velocity: chassis.linvel(),
                        spin: chassis.angvel(),
                    };
                    if let Some((push, spin)) = car.steady(dt, frame, wheels) {
                        chassis.set_linvel(frame.velocity + push, false);
                        chassis.set_angvel(frame.spin + spin, false);
                    }
                    let torque = if targets.braking { 46.0 } else { 32.0 } + targets.extra_torque;
                    let torque = torque * targets.share;
                    for (k, rate) in car.spin.into_iter().zip(targets.rates) {
                        if let Some(hinge) = world.impulse_joints.get_mut(self.joints[k], false) {
                            hinge
                                .data
                                .set_motor_velocity(JointAxis::AngX, rate, 1e3)
                                .set_motor_max_force(JointAxis::AngX, torque);
                        }
                    }
                    for (k, angle) in car.steer.into_iter().zip(targets.angles) {
                        if let Some(hinge) = world.impulse_joints.get_mut(self.joints[k], false) {
                            hinge
                                .data
                                .set_motor_model(JointAxis::AngX, MotorModel::ForceBased)
                                .set_motor_position(JointAxis::AngX, angle, 700.0, 17.0)
                                .set_motor_max_force(JointAxis::AngX, 180.0);
                        }
                    }
                }
            }
            Some(Machine::Walker(gait)) => {
                let handle = self.bodies[gait.body];
                let pose = *world.bodies[handle].position();
                let stride = gait.stride(dt, gravity) * dt;
                let shape = world.colliders[world.bodies[handle].colliders()[0]].shape();
                let legs = KinematicCharacterController {
                    offset: CharacterLength::Absolute(0.02),
                    autostep: Some(CharacterAutostep {
                        max_height: CharacterLength::Absolute(rig::STEP),
                        min_width: CharacterLength::Absolute(0.2),
                        include_dynamic_bodies: false,
                    }),
                    snap_to_ground: Some(CharacterLength::Absolute(0.3)),
                    ..Default::default()
                };
                let queries = world.query_pipeline_with_filter(QueryFilter::only_fixed());
                let moved = legs.move_shape(dt, &queries, shape, &pose, stride, |_| {});
                if moved.grounded {
                    gait.fall = 0.0;
                }
                let next = Pose::from_parts(pose.translation + moved.translation, gait.turn);
                world.bodies[handle].set_next_kinematic_position(next);
            }
            Some(Machine::Arm { hand, to }) => {
                let Some(to) = *to else { return };
                let Some((arm, link)) = world.multibody_joints.get_mut(*hand) else {
                    return;
                };
                let Some(tip) = arm.link(link).map(|link| *link.local_to_world()) else {
                    return;
                };
                let to = tip.translation + (to - tip.translation).clamp_length_max(LUNGE);
                let mut bends = DVector::zeros(arm.ndofs());
                let options = InverseKinematicsOption {
                    damping: 0.6,
                    constrained_axes: JointAxesMask::LIN_AXES,
                    ..Default::default()
                };
                let goal = Pose::from_parts(to, tip.rotation);
                arm.inverse_kinematics(&world.bodies, link, &options, &goal, |_| true, &mut bends);
                for k in 1..arm.num_links() {
                    let Some(link) = arm.link_mut(k) else {
                        continue;
                    };
                    world.bodies[link.rigid_body_handle()].wake_up(true);
                    let bend = link.joint.coords()[3] + bends[link.assembly_id()];
                    link.joint
                        .data
                        .set_motor_position(JointAxis::AngX, bend, STIFFNESS, DAMPING);
                }
            }
        }
    }
}

/// How far along a ray it meets a triangle, from either side.
fn meets(ray: Ray, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let p = ray.along.cross(ac);
    let area = ab.dot(p);
    if area.abs() < 1e-9 {
        return None;
    }
    let from = ray.from - a;
    let q = from.cross(ab);
    let (u, v) = (from.dot(p) / area, ray.along.dot(q) / area);
    let distance = ac.dot(q) / area;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 0.0).then_some(distance)
}

impl World for Rapier {
    fn add(&mut self, body: &Body) {
        let kind = if body.guided {
            RigidBodyBuilder::kinematic_position_based()
        } else if body.fixed {
            RigidBodyBuilder::fixed()
        } else {
            RigidBodyBuilder::dynamic()
        };
        let collider = match body.shape {
            Shape::Ball(r) | Shape::Polygon(_, r) | Shape::Cup(r, _) | Shape::Globe(_, r) => {
                ColliderBuilder::ball(r)
            }
            Shape::Gear(..)
            | Shape::Rock(..)
            | Shape::Tile(..)
            | Shape::Bin(..)
            | Shape::Semi(_)
            | Shape::Cab(..) => {
                let pieces = body.shape.prisms().into_iter().map(|prism| {
                    let points: Vec<Vec3> = prism.points().collect();
                    let hull = SharedShape::convex_hull(&points).expect("a prism has volume");
                    (Pose::IDENTITY, hull)
                });
                ColliderBuilder::compound(pieces.collect())
            }
            Shape::Wedge(_) | Shape::Drum(..) => {
                let points = body.shape.hull().unwrap_or_default();
                ColliderBuilder::convex_hull(&points).expect("a hull has volume")
            }
            Shape::Cuboid(half) => ColliderBuilder::cuboid(half.x, half.y, half.z),
            Shape::Die(half) => ColliderBuilder::cuboid(half, half, half),
            Shape::Land(land) if body.fixed => {
                let (points, triangles) = (land.points.clone(), land.triangles.clone());
                // A tire must not trip over the edges between triangles.
                let smooth = TriMeshFlags::FIX_INTERNAL_EDGES;
                ColliderBuilder::trimesh_with_flags(points, triangles, smooth)
                    .expect("a land has triangles")
            }
            Shape::Land(land) => {
                ColliderBuilder::convex_hull(&land.points).expect("a prop has volume")
            }
            Shape::Capsule(half, r) => ColliderBuilder::capsule_y(half, r),
            Shape::Wheel(half, r) => {
                ColliderBuilder::cylinder(half, r).rotation(Vec3::Z * std::f32::consts::FRAC_PI_2)
            }
        };
        let collider = match body.shape {
            Shape::Cuboid(half) if body.ballast > 0.0 => {
                let mut weight = MassProperties::from_cuboid(body.density, half);
                weight.local_com = Vec3::NEG_Y * body.ballast;
                collider.mass_properties(weight)
            }
            _ => collider.density(body.density),
        };
        // The bouncier of two decides, rather than their average.
        let collider = match body.bounce {
            Some(_) => collider.restitution_combine_rule(CoefficientCombineRule::Max),
            None => collider,
        };
        // What has no grip slides on anything, rather than half as well as usual.
        let collider = match body.grip {
            0.0 => collider.friction_combine_rule(CoefficientCombineRule::Min),
            _ => collider,
        };
        let kind = if body.afloat {
            kind.gravity_scale(0.0)
                .enabled_translations(true, true, body.roams)
                .enabled_rotations(!body.level, !body.level, true)
        } else if body.planar {
            kind.enabled_translations(true, true, false)
                .enabled_rotations(false, false, true)
        } else {
            kind
        };
        let collider = match body.layer {
            Layer::Front => collider,
            Layer::Back => collider.collision_groups(InteractionGroups::new(
                Group::GROUP_32,
                !Group::GROUP_32,
                InteractionTestMode::And,
            )),
            Layer::Ghost => collider.collision_groups(InteractionGroups::none()),
        };
        // Rapier's horizontal cylinder-on-plane contact has a small rolling drift (~0.08 m/s) that
        // sits above its 0.05 m/s sleep threshold; extra angular damping and a slightly higher
        // sleep threshold on damped cylinders (barrels, loose wheels) lets them come to rest.
        let damped_wheel = body.drag > 0.0 && matches!(body.shape, Shape::Wheel(..));
        let spin_drag = if damped_wheel {
            body.drag * 2.5
        } else {
            body.drag
        };
        let mut builder = kind
            .pose(Pose::from_parts(body.at, body.turn))
            .linvel(body.velocity)
            .linear_damping(body.drag)
            .angular_damping(spin_drag)
            .can_sleep(self.tweaks.sleeping);
        if self.tweaks.sleeping && damped_wheel {
            builder = builder.sleeping(false);
        }
        let (handle, collider) = self.world.insert(
            builder,
            collider
                .friction(self.tweaks.friction * body.grip)
                .restitution(body.bounce.unwrap_or(self.tweaks.bounce)),
        );
        if self.tweaks.sleeping && damped_wheel {
            self.world.bodies[handle]
                .activation_mut()
                .normalized_linear_threshold = 0.14;
        }
        self.surfaces.push((collider, body.grip, body.bounce));
        self.bodies.push(handle);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        // A slide moves along x of its own frame, and a hinge turns about it.
        let planar_hinge = joint.slide.is_none()
            && joint.axis == Some(Vec3::Z)
            && bodies[joint.a].planar
            && bodies[joint.b].planar;
        let (free, motor, axis) = match (joint.slide, joint.axis) {
            (Some(way), _) => (JointAxesMask::LOCKED_PRISMATIC_AXES, JointAxis::LinX, way),
            (None, Some(axis)) if planar_hinge => {
                // Local X maps to world Z (already locked on planar bodies); lock only Y and Z
                // (world Y and -X) so we never over-constrain locked axes.
                (
                    JointAxesMask::LIN_Y | JointAxesMask::LIN_Z,
                    JointAxis::AngX,
                    axis,
                )
            }
            (None, Some(axis)) => (JointAxesMask::LOCKED_REVOLUTE_AXES, JointAxis::AngX, axis),
            (None, None) => (
                JointAxesMask::LOCKED_SPHERICAL_AXES,
                JointAxis::AngX,
                Vec3::X,
            ),
        };
        let frame = Quat::from_rotation_arc(Vec3::X, axis);
        let local = |k: usize| {
            let back = bodies[k].turn.inverse();
            Pose::from_parts(back * (joint.anchor - bodies[k].at), back * frame)
        };
        let mut link = GenericJointBuilder::new(free)
            .local_frame1(local(joint.a))
            .local_frame2(local(joint.b))
            .contacts_enabled(false);
        if let Some((low, high)) = joint.limits {
            link = link.limits(motor, [low, high]);
        }
        if joint.hold > 0.0 {
            link = link
                .motor_velocity(motor, 0.0, 1e3)
                .motor_max_force(motor, joint.hold);
        }
        self.joints.push(self.world.insert_impulse_joint(
            self.bodies[joint.a],
            self.bodies[joint.b],
            link,
        ));
    }

    fn weld(&mut self, weld: &Weld, bodies: &[Body]) {
        // Both frames lie along the axes of the world.
        let local = |k: usize| {
            let back = bodies[k].turn.inverse();
            Pose::from_parts(back * (weld.at - bodies[k].at), back)
        };
        let planar = bodies[weld.a].planar && bodies[weld.b].planar;
        let link = if planar {
            // Planar bodies already lock LinZ, AngX, and AngY; coupling AngX|AngY on zero inverse
            // inertia would divide by zero in Rapier's solver. A zero-force motor on unlocked LinZ
            // keeps planar welds out of Rapier's 4-wide SIMD joint solver without adding force.
            let planar_weld = SpringCoefficients {
                natural_frequency: 30.0,
                damping_ratio: 1.0,
            };
            GenericJointBuilder::new(
                JointAxesMask::LIN_X | JointAxesMask::LIN_Y | JointAxesMask::ANG_Z,
            )
            .motor_velocity(JointAxis::LinZ, 0.0, 0.0)
            .motor_max_force(JointAxis::LinZ, 0.0)
            .softness(planar_weld)
            .local_frame1(local(weld.a))
            .local_frame2(local(weld.b))
            .contacts_enabled(false)
        } else {
            // The limit on axes that are locked anyway does nothing but keep the weld out of the
            // solver that takes four joints at a time, which mixes force and torque up in the
            // figures that `strain` reads.
            GenericJointBuilder::new(JointAxesMask::LOCKED_FIXED_AXES)
                .coupled_axes(JointAxesMask::ANG_X | JointAxesMask::ANG_Y)
                .limits(JointAxis::AngX, [0.0, 0.0])
                .softness(WELD)
                .local_frame1(local(weld.a))
                .local_frame2(local(weld.b))
                .contacts_enabled(false)
        };
        self.welded = true;
        self.joints.push(self.world.insert_impulse_joint(
            self.bodies[weld.a],
            self.bodies[weld.b],
            link,
        ));
    }

    fn strain(&self, joint: usize) -> (Vec3, Vec3) {
        let settings = &self.world.integration_parameters;
        let substep = settings.dt / settings.num_solver_iterations as f32;
        let Some(found) = self.world.impulse_joints.get(self.joints[joint]) else {
            return (Vec3::ZERO, Vec3::ZERO);
        };
        let turn =
            self.world.bodies[found.body1()].position().rotation * found.data.local_frame1.rotation;
        let part = |from: usize| Vec3::from([0, 1, 2].map(|axis| found.impulses[from + axis]));
        // Rapier gives what the first body gets.
        let force = turn * part(0) / -substep;
        // Its rows for turning are half as long as they should be, and it counts what the force
        // turns as torque.
        let (mut give, mut share) = (Mat3::ZERO, Vec3::ZERO);
        for (body, anchor) in [
            (found.body1(), found.data.local_anchor1()),
            (found.body2(), found.data.local_anchor2()),
        ] {
            let body = &self.world.bodies[body];
            if !body.is_dynamic() {
                continue;
            }
            let mass = body.mass_properties();
            let arm = body.position().transform_point(anchor) - mass.world_com;
            let answer = |turn: Vec3| mass.effective_world_inv_inertia.mul_vec(turn);
            give += Mat3::from_cols(answer(Vec3::X), answer(Vec3::Y), answer(Vec3::Z));
            share += answer(arm.cross(force));
        }
        let extra = if give.determinant().abs() > 1e-12 {
            give.inverse() * share
        } else if give.z_axis.z.abs() > 1e-12 {
            Vec3::new(0.0, 0.0, share.z / give.z_axis.z)
        } else {
            Vec3::ZERO
        };
        let torque = turn * part(3) / (-2.0 * substep) - extra;
        (force, torque)
    }

    fn tether(&mut self, a: usize, b: usize) {
        let length = self.pose(a).0.distance(self.pose(b).0);
        let cable = RopeJointBuilder::new(length).contacts_enabled(false);
        self.joints.push(
            self.world
                .insert_impulse_joint(self.bodies[a], self.bodies[b], cable),
        );
    }

    fn crank(&mut self, joint: usize, rate: f32, torque: f32) {
        if let Some(joint) = self.world.impulse_joints.get_mut(self.joints[joint], true) {
            joint
                .data
                .set_motor_velocity(JointAxis::AngX, rate, 1e3)
                .set_motor_max_force(JointAxis::AngX, torque);
        }
    }

    fn brace(&mut self, passes: u32) {
        self.passes = passes as usize;
    }

    fn free(&mut self, joint: usize) {
        if let Some(joint) = self.world.impulse_joints.get_mut(self.joints[joint], true) {
            joint.data.limit_axes.remove(JointAxesMask::ANG_X);
        }
    }

    fn drive(&mut self, joint: usize, speed: f32, push: f32) {
        if let Some(joint) = self.world.impulse_joints.get_mut(self.joints[joint], true) {
            joint
                .data
                .set_motor_velocity(JointAxis::LinX, speed, 1e3)
                .set_motor_max_force(JointAxis::LinX, push);
        }
    }

    fn touched(&self, body: usize, least: f32) -> bool {
        let own = self.bodies[body];
        self.body(body).colliders().iter().any(|&collider| {
            let mut pairs = self.world.contact_pairs_with(collider);
            pairs.any(|pair| {
                pair.has_any_active_contact()
                    && [pair.collider1, pair.collider2].iter().any(|&other| {
                        let other = self.world.colliders[other].parent();
                        other.is_some_and(|id| {
                            let other = &self.world.bodies[id];
                            id != own && other.is_dynamic() && other.mass() > least
                        })
                    })
            })
        })
    }

    fn pull(&self, joint: usize) -> f32 {
        let settings = &self.world.integration_parameters;
        let substep = settings.dt / settings.num_solver_iterations as f32;
        self.world
            .impulse_joints
            .get(self.joints[joint])
            .map_or(0.0, |found| {
                // These are the last substep's alone, and the first already absorbed any jerk.
                if !found.data.coupled_axes.is_empty() {
                    return found.data.limits[0].impulse.abs() / substep;
                }
                let [x, y, z] = [0, 1, 2].map(|axis| found.impulses[axis]);
                Vec3::new(x, y, z).length() / substep + self.jerks.get(joint).unwrap_or(&0.0) / GIVE
            })
    }

    fn cut(&mut self, joint: usize) {
        self.world.remove_impulse_joint(self.joints[joint]);
    }

    fn hang(&mut self, sheet: &Sheet) {
        let threads = |length: f32| (length / sheet.cell).round() as usize + 1;
        let (across, down) = (threads(sheet.width), threads(sheet.height));
        let cloth = SoftBodyBuilder::cloth(
            sheet.corner,
            Vec3::X * sheet.cell,
            Vec3::NEG_Y * sheet.cell,
            across,
            down,
        )
        .pinned_particles((0..across).map(|k| (k * down) as u32))
        .material(SoftBodyMaterial {
            bend_softness: SpringCoefficients::new(3.0, 1.0),
            tear_strain: self.tweaks.tearing.then_some(TEAR),
            max_tears_per_step: MOST_TEARS,
            min_piece: Some(SCRAP),
            ..SoftBodyMaterial::uniform(SpringCoefficients::new(60.0, 1.0))
        })
        .particle_mass(0.02)
        .particle_radius(0.06)
        .linear_damping(0.2)
        .can_sleep(self.tweaks.sleeping)
        .surface_collider(
            ColliderBuilder::ball(0.06)
                .friction(self.tweaks.friction)
                .restitution(self.tweaks.bounce),
        )
        // Pieces torn off keep it.
        .user_data(u128::from(sheet.color));
        self.world.insert_soft_body(cloth);
    }

    fn rig(&mut self, rig: &Rig, bodies: &[Body]) {
        self.machine = match rig {
            Rig::Car(truck) => {
                // Hard CCD can stop a single tire mid-step while its bearing travels on.
                // Predict wheel contacts instead, so the solver reacts through the joints.
                self.world.integration_parameters.max_ccd_substeps = 0;
                // A crate kicked down by a tire can cross its own height in a step.
                for (body, &handle) in bodies[..truck.chassis].iter().zip(&self.bodies) {
                    if !body.fixed {
                        let height = 2.0 * body.shape.half_extents().y;
                        self.world.bodies[handle].set_soft_ccd_prediction(height);
                    }
                }
                Some(Machine::Cars(vec![self.car(truck)]))
            }
            Rig::Walker(body) => {
                self.world.bodies[self.bodies[*body]]
                    .set_body_type(RigidBodyType::KinematicPositionBased, true);
                Some(Machine::Walker(Gait::new(*body)))
            }
            Rig::Arm { links, hinges } => {
                let mut hand = None;
                for (pair, hinge) in links.windows(2).zip(hinges) {
                    // A hinge turns about x of its own frame.
                    let frame = Quat::from_rotation_arc(Vec3::X, hinge.axis);
                    let local = |k: usize| {
                        let back = bodies[k].turn.inverse();
                        Pose::from_parts(back * (hinge.anchor - bodies[k].at), back * frame)
                    };
                    let joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES)
                        .local_frame1(local(pair[0]))
                        .local_frame2(local(pair[1]))
                        .contacts_enabled(false);
                    hand = self.world.insert_multibody_joint(
                        self.bodies[pair[0]],
                        self.bodies[pair[1]],
                        joint,
                    );
                }
                hand.map(|hand| Machine::Arm { hand, to: None })
            }
            Rig::Pulleys(_) | Rig::Water(_) | Rig::Wind => None,
        };
    }

    fn steer(&mut self, to: Vec3) {
        match &mut self.machine {
            Some(Machine::Cars(cars)) => cars[0].to = to,
            Some(Machine::Walker(gait)) => gait.to = to,
            Some(Machine::Arm { to: told, .. }) => *told = Some(to),
            None => {}
        }
    }

    fn rival(&mut self, truck: &Truck, _bodies: &[Body]) {
        let motors = self.car(truck);
        if let Some(Machine::Cars(cars)) = &mut self.machine {
            cars.push(motors);
        }
    }

    fn urge(&mut self, rival: usize, to: Vec3) {
        if let Some(Machine::Cars(cars)) = &mut self.machine {
            cars[rival + 1].to = to;
        }
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.work(dt);
        self.world.integration_parameters.dt = dt;
        let mut passes = tweaks.substeps as usize + self.passes;
        if let Some(Machine::Cars(cars)) = &self.machine {
            // The small crates need enough passes to support a stack at low step
            // rates. The closed suspension loops need more still.
            let truck = passes + (dt * 360.0).round() as usize;
            passes = passes.max((dt * 180.0).round() as usize);
            for car in cars {
                self.world.bodies[self.bodies[car.chassis]]
                    .set_additional_solver_iterations(truck - passes);
            }
        } else if self.welded {
            passes += super::FIRM as usize;
        } else if self.passes > 0 {
            // Many joints that hold the same thing would each count what jerks at all of them.
            self.jerks = vec![0.0; self.joints.len()];
        } else {
            self.jerks = self.joints.iter().map(|&joint| self.jerk(joint)).collect();
        }
        self.world.integration_parameters.num_solver_iterations = passes;
        self.world.step();
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        let pose = self.body(body).position();
        (pose.translation, pose.rotation)
    }

    fn velocity(&self, body: usize) -> Vec3 {
        self.body(body).linvel()
    }

    fn push(&mut self, body: usize, velocity: Vec3) {
        self.world.bodies[self.bodies[body]].set_linvel(velocity, true);
    }

    fn place(&mut self, body: usize, at: Vec3, turn: Quat) {
        let body = &mut self.world.bodies[self.bodies[body]];
        body.set_position(Pose::from_parts(at, turn), true);
        body.set_linvel(Vec3::ZERO, true);
        body.set_angvel(Vec3::ZERO, true);
    }

    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, _: f32) {
        self.world.bodies[self.bodies[body]]
            .set_next_kinematic_position(Pose::from_parts(at, turn));
    }

    fn spin(&mut self, body: usize, rate: Vec3) {
        self.world.bodies[self.bodies[body]].set_angvel(rate, true);
    }

    fn shove(&mut self, body: usize, impulse: Vec3, at: Vec3) {
        self.world.bodies[self.bodies[body]].apply_impulse_at_point(impulse, at, true);
    }

    fn friction(&self) -> f32 {
        self.tweaks.friction
    }

    fn shift(&mut self, body: usize, at: Vec3) {
        self.world.bodies[self.bodies[body]].set_translation(at, true);
    }

    fn remove(&mut self, body: usize) {
        self.place(body, AWAY, Quat::IDENTITY);
        self.world.bodies[self.bodies[body]].set_enabled(false);
    }

    fn asleep(&self, body: usize) -> bool {
        self.body(body).is_sleeping()
    }

    fn counts(&self) -> Counts {
        Counts {
            // A guided body that is told to stay where it is counts as active for good.
            awake: self
                .world
                .active_bodies()
                .filter(|(_, body)| !body.is_kinematic() || body.linvel().length() > 1e-3)
                .count(),
            contacts: self
                .world
                .contact_pairs()
                .filter(|pair| pair.has_any_active_contact())
                .count(),
            joints: self.world.impulse_joints().count() + self.world.multibody_joints().count(),
            islands: None,
            memory: None,
        }
    }

    fn contacts(&self, out: &mut Vec<Vec3>) {
        for pair in self
            .world
            .contact_pairs()
            .filter(|pair| pair.has_any_active_contact())
        {
            let pose = *self.world.colliders[pair.collider1].position();
            out.extend(
                pair.manifolds()
                    .iter()
                    .flat_map(|manifold| &manifold.points)
                    .filter(|point| point.dist < 0.01)
                    .map(|point| pose.transform_point(point.local_p1)),
            );
        }
    }

    fn cloths(&self) -> Vec<Cloth> {
        self.world
            .soft_bodies
            .iter()
            .map(|(_, body)| Cloth {
                color: body.user_data as u8,
                points: body.particle_positions().collect(),
                speeds: body.particle_velocities().map(Vec3::length).collect(),
                asleep: body.is_sleeping(),
                triangles: body.boundary().to_vec(),
            })
            .collect()
    }

    fn clutch(&self, ray: Ray, slack: f32) -> Option<(Clutch, f32)> {
        self.world
            .soft_bodies
            .iter()
            .enumerate()
            .filter_map(|(k, (_, body))| {
                let distance = body
                    .boundary()
                    .iter()
                    .filter_map(|corners| {
                        meets(ray, corners.map(|k| body.particle_position(k as usize)))
                    })
                    .min_by(f32::total_cmp)
                    // Just past an edge.
                    .or_else(|| {
                        body.particle_positions()
                            .filter_map(|at| {
                                let along = (at - ray.from).dot(ray.along);
                                let off = at.distance(ray.from + ray.along * along);
                                (off < slack).then_some(along)
                            })
                            .min_by(f32::total_cmp)
                    })?;
                Some((k, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .and_then(|(k, distance)| {
                let clutch = self.handful(k, ray.from + ray.along * distance)?;
                Some((clutch, distance))
            })
    }

    fn regrip(&self, at: Vec3) -> Option<Clutch> {
        (0..self.world.soft_bodies.len())
            .filter_map(|k| self.handful(k, at))
            .max_by_key(|clutch| clutch.particles.len())
    }

    fn held(&self, clutch: &Clutch) -> Option<Vec3> {
        let (_, body) = self.soft(clutch.body)?;
        if body.topology_version() != clutch.version {
            return None;
        }
        let sum: Vec3 = clutch
            .particles
            .iter()
            .map(|&k| body.particle_position(k))
            .sum();
        Some(sum / clutch.particles.len() as f32)
    }

    fn tow(&mut self, clutch: &Clutch, velocity: Vec3) {
        if let Some((_, body)) = self.world.soft_bodies.iter_mut().nth(clutch.body) {
            for &k in &clutch.particles {
                body.set_particle_velocity(k, velocity);
            }
            body.wake_up();
        }
    }

    fn corral(&mut self) {
        let fallen: Vec<SoftBodyHandle> = self
            .world
            .soft_bodies
            .iter()
            .filter(|(_, body)| body.center_of_mass().y < ABYSS)
            .map(|(handle, _)| handle)
            .collect();
        for handle in fallen {
            self.world.remove_soft_body(handle);
        }
    }

    fn blast(&mut self, center: Vec3, reach: f32, strength: f32) -> bool {
        for (_, body) in self.world.soft_bodies.iter_mut() {
            for k in 0..body.num_particles() {
                let away = body.particle_position(k) - center;
                let distance = away.length();
                // A pinned particle would keep the velocity for good.
                if distance < reach && !body.particles()[k].is_pinned() {
                    let out = (away / distance.max(0.05) + Vec3::Y * 0.4) * strength;
                    let velocity = body.particle_velocity(k) + out * (1.0 - distance / reach);
                    body.set_particle_velocity(k, velocity);
                }
            }
            body.wake_up();
        }
        false
    }

    fn tilt(&mut self, gravity: Vec3) {
        self.world.gravity = gravity;
    }

    fn rouse(&mut self) {
        self.world.wake_up_all(true);
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        for (_, body) in self.world.soft_bodies.iter_mut() {
            body.material_mut().tear_strain = tweaks.tearing.then_some(TEAR);
        }
        self.world.gravity = Vec3::new(tweaks.wind, -tweaks.gravity, 0.0);
        for (_, collider) in self.world.all_colliders_mut() {
            collider.set_friction(tweaks.friction);
            collider.set_restitution(tweaks.bounce);
        }
        for (collider, grip, bounce) in &self.surfaces {
            if let Some(collider) = self.world.colliders.get_mut(*collider) {
                collider.set_friction(tweaks.friction * grip);
                collider.set_restitution(bounce.unwrap_or(tweaks.bounce));
            }
        }
        for (_, body) in self.world.rigid_bodies_mut() {
            *body.activation_mut() = if tweaks.sleeping {
                RigidBodyActivation::active()
            } else {
                RigidBodyActivation::cannot_sleep()
            };
        }
        self.world.wake_up_all(true);
    }
}
