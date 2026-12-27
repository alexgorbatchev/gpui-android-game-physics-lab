use std::time::Duration;

use avian3d::{
    dynamics::{
        joints::{EntityConstraint, joint_graph::JointGraphPlugin},
        solver::{
            islands::{PhysicsIslands, WakeBody},
            joint_damping,
            schedule::SubstepSolverSystems,
            solver_body::{SolverBody, SolverBodyInertia},
            xpbd::{
                AngularConstraint, PositionConstraint, XpbdConstraint, XpbdConstraintSolverData,
                XpbdSolverSystems, prepare_xpbd_joint, solve_xpbd_joint,
            },
        },
    },
    prelude::*,
};
use bevy::{
    MinimalPlugins,
    app::{App, Update},
    ecs::{
        component::Component,
        entity::{Entity, EntityMapper, MapEntities},
        schedule::IntoScheduleConfigs,
        system::SystemState,
    },
    math::{Mat3, Quat, Vec3},
    prelude::{Command, Transform, TransformPlugin},
    time::TimeUpdateStrategy,
};

use super::{AWAY, Counts, World, rig::Gait};
use crate::{
    scene::{Body, Joint, Layer, Pulley, Rig, Shape, Weld},
    settings::Tweaks,
};

/// Without these, a hard blast makes Avian's joints feed on their own corrections until what
/// they hold flies off.
const LIMITS: (MaxLinearSpeed, MaxAngularSpeed) = (MaxLinearSpeed(40.0), MaxAngularSpeed(15.0));

/// Marks the colliders that stand still, which are all a walker minds.
const GROUND: u32 = 2;
/// Marks the colliders in the back layer.
const BACK: u32 = 4;

/// A rope over a beam: a constraint of our own, as Avian has none like it. What hangs down on
/// both sides never adds up to more than its length.
#[derive(Component)]
#[require(Slack)]
struct Rope {
    ends: [Entity; 2],
    knots: [Vec3; 2],
    over: [Vec3; 2],
    length: f32,
}

/// Each side of the rope at the start of a step.
#[derive(Component, Default)]
struct Slack {
    /// From where it leaves the beam to the middle of the weight.
    hang: [Vec3; 2],
    /// From there to the knot.
    arm: [Vec3; 2],
}

impl XpbdConstraintSolverData for Slack {}
impl PositionConstraint for Rope {}
impl AngularConstraint for Rope {}

impl EntityConstraint<2> for Rope {
    fn entities(&self) -> [Entity; 2] {
        self.ends
    }
}

impl MapEntities for Rope {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        self.ends = self.ends.map(|end| mapper.get_mapped(end));
    }
}

impl XpbdConstraint<2> for Rope {
    type SolverData = Slack;

    fn prepare(&mut self, bodies: [&RigidBodyQueryReadOnlyItem; 2], slack: &mut Slack) {
        for (side, body) in bodies.into_iter().enumerate() {
            let middle = body.rotation * body.center_of_mass.0;
            slack.hang[side] = body.position.0 + middle - self.over[side];
            slack.arm[side] = body.rotation * self.knots[side] - middle;
        }
    }

    fn solve(
        &mut self,
        bodies: [&mut SolverBody; 2],
        inertias: [&SolverBodyInertia; 2],
        slack: &mut Slack,
        _: f32,
    ) {
        let [first, second] = bodies;
        let mut hanging = 0.0;
        let mut give = 0.0;
        let mut sides = [(Vec3::ZERO, Vec3::ZERO); 2];
        for (side, (body, inertia)) in [&*first, &*second].into_iter().zip(inertias).enumerate() {
            let arm = body.delta_rotation * slack.arm[side];
            let down = slack.hang[side] + body.delta_position + arm;
            let (down, length) = (down.normalize_or(Vec3::NEG_Y), down.length());
            hanging += length;
            give += PositionConstraint::compute_generalized_inverse_mass(
                self,
                inertia.effective_inv_mass().max_element(),
                inertia.effective_inv_angular_inertia(),
                arm,
                down,
            );
            sides[side] = (arm, down);
        }
        let extra = hanging - self.length;
        if extra <= 0.0 || give <= 0.0 {
            return;
        }
        // Both ends are drawn up alike.
        let pull = extra / give;
        for ((body, inertia), (arm, down)) in [first, second].into_iter().zip(inertias).zip(sides) {
            let pull = down * -pull;
            body.delta_position += pull * inertia.effective_inv_mass();
            let resist = inertia.effective_inv_angular_inertia();
            let turn = <Self as PositionConstraint>::get_delta_rot(resist, arm, pull);
            body.delta_rotation = turn * body.delta_rotation;
        }
    }
}

/// Two bodies held together as if they were one: a constraint of our own. Avian's fixed joint
/// puts right first how they are turned and then where they are, each at the cost of the other,
/// and what is built of many of them shakes itself apart. This one does both at once.
#[derive(Component)]
#[require(Bond)]
struct Weldment {
    ends: [Entity; 2],
    /// Where they are held, and how each was turned when nothing was, from each body.
    knots: [Vec3; 2],
    rest: [Quat; 2],
}

/// What a weld needs to know during a step, and what it bore.
#[derive(Component, Default)]
struct Bond {
    /// From the middle of each body to where it is held.
    arm: [Vec3; 2],
    /// From the middle of the first body to that of the second.
    between: Vec3,
    /// How much more the second one is turned than the first.
    turned: Quat,
    /// On the second body.
    force: Vec3,
    torque: Vec3,
}

impl XpbdConstraintSolverData for Bond {
    fn clear_lagrange_multipliers(&mut self) {
        self.force = Vec3::ZERO;
        self.torque = Vec3::ZERO;
    }
}

impl EntityConstraint<2> for Weldment {
    fn entities(&self) -> [Entity; 2] {
        self.ends
    }
}

impl MapEntities for Weldment {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        self.ends = self.ends.map(|end| mapper.get_mapped(end));
    }
}

/// The cross product with this, as a matrix.
fn crossed(by: Vec3) -> Mat3 {
    Mat3::from_cols(by.cross(Vec3::X), by.cross(Vec3::Y), by.cross(Vec3::Z))
}

impl XpbdConstraint<2> for Weldment {
    type SolverData = Bond;

    fn prepare(&mut self, bodies: [&RigidBodyQueryReadOnlyItem; 2], bond: &mut Bond) {
        let middle = bodies.map(|body| body.rotation * body.center_of_mass.0);
        for (side, body) in bodies.into_iter().enumerate() {
            bond.arm[side] = body.rotation * self.knots[side] - middle[side];
        }
        let [first, second] = bodies;
        bond.between = second.position.0 + middle[1] - first.position.0 - middle[0];
        let [one, two] = [0, 1].map(|side| bodies[side].rotation.0 * self.rest[side]);
        bond.turned = two * one.inverse();
    }

    fn solve(
        &mut self,
        bodies: [&mut SolverBody; 2],
        inertias: [&SolverBodyInertia; 2],
        bond: &mut Bond,
        _: f32,
    ) {
        let [first, second] = bodies;
        let arms = [
            first.delta_rotation * bond.arm[0],
            second.delta_rotation * bond.arm[1],
        ];
        let apart = bond.between + second.delta_position - first.delta_position + arms[1] - arms[0];
        let turned = second.delta_rotation * bond.turned * first.delta_rotation.inverse();
        let turned = turned.xyz() * 2.0 * turned.w.signum();
        // A push at the knot moves both and turns both, and so does a twist. Solved for the pair
        // of them that leaves the bodies neither apart nor turned.
        let gives = inertias.map(|inertia| Mat3::from(inertia.effective_inv_angular_inertia()));
        let crosses = arms.map(crossed);
        let light: Vec3 = inertias
            .iter()
            .map(|inertia| inertia.effective_inv_mass())
            .sum();
        let mut moves = Mat3::from_diagonal(light);
        let mut turns = Mat3::ZERO;
        for (give, cross) in gives.into_iter().zip(crosses) {
            moves -= cross * give * cross;
            turns += give * cross;
        }
        let twists = gives[0] + gives[1];
        let (force, torque) = if twists.determinant().abs() >= 1e-12 {
            let back = twists.inverse();
            let both = moves - turns.transpose() * back * turns;
            let force = both.inverse() * (turns.transpose() * (back * turned) - apart);
            let torque = back * (-turned - turns * force);
            (force, torque)
        } else if twists.z_axis.z.abs() > 1e-12 && light.x > 1e-12 && light.y > 1e-12 {
            // Planar X-Y weld with rotation only about Z: solve the reduced 2D+Z Schur system.
            let g0 = gives[0].z_axis.z;
            let g1 = gives[1].z_axis.z;
            let back_z = 1.0 / (g0 + g1);
            let m00 = light.x + g0 * arms[0].y * arms[0].y + g1 * arms[1].y * arms[1].y;
            let m11 = light.y + g0 * arms[0].x * arms[0].x + g1 * arms[1].x * arms[1].x;
            let m01 = -(g0 * arms[0].x * arms[0].y + g1 * arms[1].x * arms[1].y);
            let tx = -(g0 * arms[0].y + g1 * arms[1].y);
            let ty = g0 * arms[0].x + g1 * arms[1].x;
            let b00 = m00 - back_z * tx * tx;
            let b01 = m01 - back_z * tx * ty;
            let b11 = m11 - back_z * ty * ty;
            let det = b00 * b11 - b01 * b01;
            if det.abs() < 1e-12 {
                return;
            }
            let rx = tx * (back_z * turned.z) - apart.x;
            let ry = ty * (back_z * turned.z) - apart.y;
            let fx = (b11 * rx - b01 * ry) / det;
            let fy = (-b01 * rx + b00 * ry) / det;
            let tz = back_z * (-turned.z - (tx * fx + ty * fy));
            (Vec3::new(fx, fy, 0.0), Vec3::new(0.0, 0.0, tz))
        } else {
            return;
        };
        bond.force += force;
        bond.torque += torque;
        for (k, (body, way)) in [(first, -1.0), (second, 1.0)].into_iter().enumerate() {
            body.delta_position += force * inertias[k].effective_inv_mass() * way;
            let by = gives[k] * (arms[k].cross(force) + torque) * way;
            body.delta_rotation = Quat::from_scaled_axis(by) * body.delta_rotation;
        }
    }
}

/// Avian lives in a Bevy world of its own, with no renderer, so its step can be timed
/// alone and compared with the other engines.
pub struct Avian {
    app: App,
    bodies: Vec<Entity>,
    joints: Vec<Entity>,
    /// How many times the usual friction each body has.
    grips: Vec<f32>,
    gait: Option<Gait>,
    ropes: usize,
    /// Whether anything is welded, which takes more substeps to hold firm.
    welded: bool,
    /// How long the last step was, in seconds.
    last: f32,
    /// Substeps beyond what the tweaks say.
    passes: u32,
    tweaks: Tweaks,
}

impl Avian {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, PhysicsPlugins::new(Update)));
        app.add_plugins(JointGraphPlugin::<Rope>::default());
        app.add_plugins(JointGraphPlugin::<Weldment>::default());
        app.add_systems(
            PhysicsSchedule,
            (prepare_xpbd_joint::<Rope>, prepare_xpbd_joint::<Weldment>)
                .in_set(SolverSystems::PreSubstep),
        );
        app.add_systems(
            SubstepSchedule,
            (
                solve_xpbd_joint::<Rope>,
                // Once more, for where welds close a ring and hand on what is left to each other.
                solve_xpbd_joint::<Weldment>,
                solve_xpbd_joint::<Weldment>,
            )
                .chain()
                .in_set(XpbdSolverSystems::SolveUserConstraints),
        );
        app.add_systems(
            SubstepSchedule,
            joint_damping::<Weldment>.after(SubstepSolverSystems::Damping),
        );
        app.finish();
        app.cleanup();
        let mut this = Self {
            app,
            bodies: Vec::new(),
            joints: Vec::new(),
            grips: Vec::new(),
            gait: None,
            ropes: 0,
            welded: false,
            last: 0.0,
            passes: 0,
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn get<C: bevy::ecs::component::Component>(&self, body: usize) -> Option<&C> {
        self.app.world().get::<C>(self.bodies[body])
    }

    /// The point a body balances on.
    fn balance(&self, body: usize) -> Vec3 {
        let (at, turn) = self.pose(body);
        let middle = self.get::<ComputedCenterOfMass>(body);
        at + turn * middle.map_or(Vec3::ZERO, |middle| middle.0)
    }

    /// Gives the walker the velocity that takes it past what is in its way.
    fn walk(&mut self, dt: f32) {
        let Some(gait) = &mut self.gait else { return };
        let stride = gait.stride(dt, self.tweaks.gravity);
        let walker = self.bodies[gait.body];
        let world = self.app.world_mut();
        let (Some(&Position(at)), Some(shape)) = (
            world.get::<Position>(walker),
            world.get::<Collider>(walker).cloned(),
        ) else {
            return;
        };
        let mut state = SystemState::<MoveAndSlide>::new(world);
        let moved = state.get(world).map(|mover| {
            mover.move_and_slide(
                &shape,
                at,
                Quat::IDENTITY,
                stride,
                Duration::from_secs_f32(dt),
                &MoveAndSlideConfig::default(),
                &SpatialQueryFilter::from_mask(LayerMask(GROUND)),
                |_| MoveAndSlideHitResponse::Accept,
            )
        });
        let Ok(moved) = moved else { return };
        gait.fall = moved.projected_velocity.y.min(0.0);
        let turn = gait.turn;
        world
            .entity_mut(walker)
            .insert((LinearVelocity((moved.position - at) / dt), Rotation(turn)));
    }
}

impl World for Avian {
    fn add(&mut self, body: &Body) {
        let kind = if body.guided {
            RigidBody::Kinematic
        } else if body.fixed {
            RigidBody::Static
        } else {
            RigidBody::Dynamic
        };
        let collider = match body.shape {
            Shape::Ball(r)
            | Shape::Polygon(_, r)
            | Shape::Wheel(_, r)
            | Shape::Cup(r, _)
            | Shape::Globe(_, r) => Collider::sphere(r),
            Shape::Gear(..)
            | Shape::Rock(..)
            | Shape::Tile(..)
            | Shape::Bin(..)
            | Shape::Semi(_)
            | Shape::Cab(..) => {
                let pieces = body.shape.prisms().into_iter().map(|prism| {
                    let points: Vec<Vec3> = prism.points().collect();
                    let hull = Collider::convex_hull(&points).expect("a prism has volume");
                    (Vec3::ZERO, Quat::IDENTITY, hull)
                });
                Collider::compound(pieces.collect())
            }
            Shape::Wedge(_) | Shape::Drum(..) => {
                let points = body.shape.hull().unwrap_or_default();
                Collider::convex_hull(&points).expect("a hull has volume")
            }
            Shape::Cuboid(half) => Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
            Shape::Die(half) => Collider::cuboid(half * 2.0, half * 2.0, half * 2.0),
            Shape::Capsule(half, r) => Collider::capsule(r, half * 2.0),
            Shape::Land(land) if body.fixed => {
                Collider::trimesh(land.points.clone(), land.triangles.clone())
            }
            Shape::Land(land) => Collider::convex_hull(&land.points).expect("a prop has volume"),
        };
        let layers = match body.layer {
            Layer::Front if body.fixed => CollisionLayers::new(1 | GROUND, LayerMask::ALL),
            Layer::Front => CollisionLayers::new(1, LayerMask::ALL),
            Layer::Back => CollisionLayers::new(BACK, !BACK),
            Layer::Ghost => CollisionLayers::NONE,
        };
        let mut entity = self.app.world_mut().spawn((
            kind,
            collider,
            ColliderDensity(body.density),
            layers,
            Transform::from_translation(body.at).with_rotation(body.turn),
            Position(body.at),
            Rotation(body.turn),
            LinearVelocity(body.velocity),
            LinearDamping(body.drag),
            AngularDamping(body.drag),
            LIMITS,
        ));
        if body.afloat {
            let axes = if body.roams {
                LockedAxes::new()
            } else {
                LockedAxes::new().lock_translation_z()
            };
            let axes = if body.level {
                axes.lock_rotation_x().lock_rotation_y()
            } else {
                axes
            };
            entity.insert((GravityScale(0.0), axes));
        } else if body.planar {
            entity.insert(
                LockedAxes::new()
                    .lock_translation_z()
                    .lock_rotation_x()
                    .lock_rotation_y(),
            );
        }
        if !self.tweaks.sleeping {
            entity.insert(SleepingDisabled);
        }
        if body.grip != 1.0 {
            entity.insert(friction(&self.tweaks, body.grip));
        }
        if let Some(bounce) = body.bounce {
            // The bouncier of two decides, rather than their average.
            entity.insert(Restitution::new(bounce).with_combine_rule(CoefficientCombine::Max));
        }
        self.bodies.push(entity.id());
        self.grips.push(body.grip);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let local = |k: usize| bodies[k].turn.inverse() * (joint.anchor - bodies[k].at);
        let back = |k: usize| bodies[k].turn.inverse();
        let (a, b) = (self.bodies[joint.a], self.bodies[joint.b]);
        // Stiff enough to reach its speed at once, short of overshooting in one substep.
        let motor = MotorModel::AccelerationBased {
            stiffness: 0.0,
            damping: 100.0,
        };
        if let Some(way) = joint.slide {
            let mut slide = PrismaticJoint::new(a, b)
                .with_slider_axis(way)
                .with_local_anchor1(local(joint.a))
                .with_local_anchor2(local(joint.b))
                .with_local_basis1(back(joint.a))
                .with_local_basis2(back(joint.b));
            if let Some((low, high)) = joint.limits {
                slide = slide.with_limits(low, high);
            }
            if joint.hold > 0.0 {
                slide = slide.with_motor(LinearMotor::new(motor).with_max_force(joint.hold));
            }
            let slide = (slide, JointCollisionDisabled, JointForces::new());
            self.joints.push(self.app.world_mut().spawn(slide).id());
            return;
        }
        if let Some(axis) = joint.axis {
            let mut hinge = RevoluteJoint::new(a, b)
                .with_hinge_axis(axis)
                .with_local_anchor1(local(joint.a))
                .with_local_anchor2(local(joint.b))
                .with_local_basis1(back(joint.a))
                .with_local_basis2(back(joint.b));
            if let Some((low, high)) = joint.limits {
                hinge = hinge.with_angle_limits(low, high);
            }
            if joint.hold > 0.0 {
                hinge = hinge.with_motor(AngularMotor::new(motor).with_max_torque(joint.hold));
            }
            let hinge = (hinge, JointCollisionDisabled, JointForces::new());
            self.joints.push(self.app.world_mut().spawn(hinge).id());
            return;
        }
        let socket = self.app.world_mut().spawn((
            SphericalJoint::new(self.bodies[joint.a], self.bodies[joint.b])
                .with_local_anchor1(local(joint.a))
                .with_local_anchor2(local(joint.b)),
            JointCollisionDisabled,
            JointForces::new(),
        ));
        self.joints.push(socket.id());
    }

    fn pull(&self, joint: usize) -> f32 {
        self.app
            .world()
            .get::<JointForces>(self.joints[joint])
            .map_or(0.0, |forces| forces.force().length())
    }

    fn weld(&mut self, weld: &Weld, bodies: &[Body]) {
        // Both frames lie along the axes of the world.
        let back = |k: usize| bodies[k].turn.inverse();
        let local = |k: usize| back(k) * (weld.at - bodies[k].at);
        let ends = [weld.a, weld.b];
        let weld = (
            Weldment {
                ends: ends.map(|end| self.bodies[end]),
                knots: ends.map(local),
                rest: ends.map(back),
            },
            JointCollisionDisabled,
            // Without it, what is welded in rings never quite comes to rest.
            JointDamping {
                linear: 0.0,
                angular: 20.0,
            },
        );
        self.joints.push(self.app.world_mut().spawn(weld).id());
        self.welded = true;
    }

    fn strain(&self, joint: usize) -> (Vec3, Vec3) {
        let world = self.app.world();
        // Added up over the substeps, as Avian does for joints of its own.
        let steps = world.resource::<SubstepCount>().0 as f32;
        let share = steps / self.last.powi(2).max(1e-9);
        world
            .get::<Bond>(self.joints[joint])
            .map_or((Vec3::ZERO, Vec3::ZERO), |bond| {
                (bond.force * share, bond.torque * share)
            })
    }

    fn cut(&mut self, joint: usize) {
        let world = self.app.world_mut();
        let id = self.joints[joint];
        let joined = world.entity(id);
        let ends = (joined
            .get::<SphericalJoint>()
            .map(EntityConstraint::entities))
        .or_else(|| joined.get::<Weldment>().map(EntityConstraint::entities))
        .or_else(|| {
            joined
                .get::<RevoluteJoint>()
                .map(EntityConstraint::entities)
        })
        .or_else(|| {
            joined
                .get::<PrismaticJoint>()
                .map(EntityConstraint::entities)
        })
        .or_else(|| {
            joined
                .get::<DistanceJoint>()
                .map(EntityConstraint::entities)
        });
        world.despawn(id);
        for body in ends.into_iter().flatten() {
            wake(world, body);
        }
    }

    fn tether(&mut self, a: usize, b: usize) {
        let length = self.pose(a).0.distance(self.pose(b).0);
        let cable = DistanceJoint::new(self.bodies[a], self.bodies[b])
            .with_local_anchor1(Vec3::ZERO)
            .with_local_anchor2(Vec3::ZERO)
            .with_limits(0.0, length);
        let cable = (cable, JointCollisionDisabled, JointForces::new());
        self.joints.push(self.app.world_mut().spawn(cable).id());
    }

    fn crank(&mut self, joint: usize, rate: f32, torque: f32) {
        let world = self.app.world_mut();
        if let Some(mut hinge) = world.get_mut::<RevoluteJoint>(self.joints[joint]) {
            hinge.motor.target_velocity = rate;
            hinge.motor.max_torque = torque;
            let ends = [hinge.body1, hinge.body2];
            for body in ends {
                wake(world, body);
            }
        }
    }

    fn brace(&mut self, passes: u32) {
        self.passes = passes;
    }

    fn free(&mut self, joint: usize) {
        let world = self.app.world_mut();
        if let Some(mut hinge) = world.get_mut::<RevoluteJoint>(self.joints[joint]) {
            hinge.angle_limit = None;
            let ends = [hinge.body1, hinge.body2];
            for body in ends {
                wake(world, body);
            }
        }
    }

    fn drive(&mut self, joint: usize, speed: f32, push: f32) {
        let world = self.app.world_mut();
        if let Some(mut slide) = world.get_mut::<PrismaticJoint>(self.joints[joint]) {
            slide.motor.target_velocity = speed;
            slide.motor.max_force = push;
            // It takes no force at all for no limit.
            slide.motor.enabled = push > 0.0;
            let ends = [slide.body1, slide.body2];
            for body in ends {
                wake(world, body);
            }
        }
    }

    fn touched(&self, body: usize, least: f32) -> bool {
        let own = self.bodies[body];
        let world = self.app.world();
        let mut pairs = world.resource::<ContactGraph>().contact_pairs_with(own);
        pairs.any(|pair| {
            pair.is_touching()
                && [pair.collider1, pair.collider2].iter().any(|&other| {
                    other != own
                        && world.get::<RigidBody>(other) == Some(&RigidBody::Dynamic)
                        && world
                            .get::<ComputedMass>(other)
                            .is_some_and(|mass| mass.value() > least)
                })
        })
    }

    fn rig(&mut self, rig: &Rig, _: &[Body]) {
        match rig {
            Rig::Walker(body) => {
                self.gait = Some(Gait::new(*body));
                let walker = self.bodies[*body];
                self.app
                    .world_mut()
                    .entity_mut(walker)
                    .insert((RigidBody::Kinematic, SleepingDisabled));
            }
            Rig::Pulleys(pulleys) => {
                for &Pulley {
                    weights,
                    knots,
                    over,
                    length,
                } in pulleys
                {
                    self.app.world_mut().spawn(Rope {
                        ends: weights.map(|weight| self.bodies[weight]),
                        knots,
                        over,
                        length,
                    });
                }
                self.ropes = pulleys.len();
            }
            Rig::Car(_) | Rig::Arm { .. } | Rig::Water(_) | Rig::Wind => {}
        }
    }

    fn steer(&mut self, to: Vec3) {
        if let Some(gait) = &mut self.gait {
            gait.to = to;
        }
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.last = dt;
        self.walk(dt);
        let world = self.app.world_mut();
        world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            dt,
        )));
        let firm = if self.welded { super::FIRM } else { 0 };
        world.insert_resource(SubstepCount(tweaks.substeps + self.passes + firm));
        self.app.update();
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        (
            self.get::<Position>(body).map_or(Vec3::ZERO, |at| at.0),
            self.get::<Rotation>(body)
                .map_or(Quat::IDENTITY, |turn| turn.0),
        )
    }

    fn velocity(&self, body: usize) -> Vec3 {
        self.get::<LinearVelocity>(body)
            .map_or(Vec3::ZERO, |velocity| velocity.0)
    }

    fn push(&mut self, body: usize, velocity: Vec3) {
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        world.entity_mut(entity).insert(LinearVelocity(velocity));
        wake(world, entity);
    }

    fn place(&mut self, body: usize, at: Vec3, turn: Quat) {
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        world.entity_mut(entity).insert((
            Position(at),
            Rotation(turn),
            Transform::from_translation(at).with_rotation(turn),
            LinearVelocity(Vec3::ZERO),
            AngularVelocity(Vec3::ZERO),
        ));
        wake(world, entity);
    }

    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, dt: f32) {
        let (from, was) = self.pose(body);
        let by = turn * was.inverse();
        // The short way around.
        let by = if by.w < 0.0 { -by } else { by };
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        world.entity_mut(entity).insert((
            LinearVelocity((at - from) / dt),
            AngularVelocity(by.to_scaled_axis() / dt),
        ));
        wake(world, entity);
    }

    fn spin(&mut self, body: usize, rate: Vec3) {
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        world.entity_mut(entity).insert(AngularVelocity(rate));
        wake(world, entity);
    }

    fn shove(&mut self, body: usize, impulse: Vec3, at: Vec3) {
        let arm = at - self.balance(body);
        let turn = self.pose(body).1;
        let lighter = self
            .get::<ComputedMass>(body)
            .map_or(0.0, |mass| mass.inverse());
        let resist = self.get::<ComputedAngularInertia>(body);
        let spin = resist.map_or(Vec3::ZERO, |inertia| {
            inertia.rotated(turn).inverse() * arm.cross(impulse)
        });
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        if let Some(mut velocity) = world.get_mut::<LinearVelocity>(entity) {
            velocity.0 += impulse * lighter;
        }
        if let Some(mut turning) = world.get_mut::<AngularVelocity>(entity) {
            turning.0 += spin;
        }
        wake(world, entity);
    }

    fn friction(&self) -> f32 {
        self.tweaks.friction
    }

    fn shift(&mut self, body: usize, at: Vec3) {
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        let turn = world
            .get::<Rotation>(entity)
            .map_or(Quat::IDENTITY, |t| t.0);
        world.entity_mut(entity).insert((
            Position(at),
            Transform::from_translation(at).with_rotation(turn),
        ));
        wake(world, entity);
    }

    fn remove(&mut self, body: usize) {
        self.place(body, AWAY, Quat::IDENTITY);
        self.app
            .world_mut()
            .entity_mut(self.bodies[body])
            .insert((RigidBodyDisabled, ColliderDisabled));
    }

    fn asleep(&self, body: usize) -> bool {
        self.get::<Sleeping>(body).is_some()
    }

    fn counts(&self) -> Counts {
        let world = self.app.world();
        let moving = self
            .bodies
            .iter()
            .filter(|&&body| {
                world.get::<RigidBody>(body) == Some(&RigidBody::Dynamic)
                    && world.get::<Sleeping>(body).is_none()
            })
            .count();
        Counts {
            awake: moving,
            contacts: world
                .resource::<ContactGraph>()
                .iter_active_touching()
                .count(),
            joints: self
                .joints
                .iter()
                .filter(|&&joint| world.get_entity(joint).is_ok())
                .count()
                + self.ropes,
            islands: world
                .get_resource::<PhysicsIslands>()
                .map(|islands| islands.iter().count()),
            memory: None,
        }
    }

    fn contacts(&self, out: &mut Vec<Vec3>) {
        for pair in self
            .app
            .world()
            .resource::<ContactGraph>()
            .iter_active_touching()
        {
            out.extend(
                pair.manifolds
                    .iter()
                    .flat_map(|manifold| &manifold.points)
                    .map(|point| point.point),
            );
        }
    }

    fn tilt(&mut self, gravity: Vec3) {
        self.app.world_mut().insert_resource(Gravity(gravity));
    }

    fn rouse(&mut self) {
        let world = self.app.world_mut();
        for &body in &self.bodies {
            wake(world, body);
        }
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        let world = self.app.world_mut();
        world.insert_resource(Gravity(Vec3::new(tweaks.wind, -tweaks.gravity, 0.0)));
        world.insert_resource(DefaultFriction(Friction::new(tweaks.friction)));
        world.insert_resource(DefaultRestitution(Restitution::new(tweaks.bounce)));
        for (&body, &grip) in self.bodies.iter().zip(&self.grips) {
            if grip != 1.0 {
                world.entity_mut(body).insert(friction(tweaks, grip));
            }
            if tweaks.sleeping {
                world.entity_mut(body).remove::<SleepingDisabled>();
            } else {
                world.entity_mut(body).insert(SleepingDisabled);
            }
            wake(world, body);
        }
    }
}

fn friction(tweaks: &Tweaks, grip: f32) -> Friction {
    let friction = Friction::new(tweaks.friction * grip);
    if grip == 0.0 {
        // What has no grip slides on anything, rather than half as well as usual.
        friction.with_combine_rule(CoefficientCombine::Min)
    } else {
        friction
    }
}

fn wake(world: &mut bevy::ecs::world::World, body: Entity) {
    if world.get::<Sleeping>(body).is_some()
        && let Err(error) = WakeBody(body).apply(world)
    {
        log::warn!("Avian could not wake a body: {error}");
    }
}
