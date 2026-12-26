use bevy::math::{Quat, Vec2, Vec3};
use rapier2d::prelude::*;

use super::{Clutch, Counts, Outline, World, angle};
use crate::{
    scene::{Blob, Body, FLAT_HALF_WIDTH, Joint, Layer, Piece, Shape},
    settings::Tweaks,
    sim::Ray,
};

/// The belts that run, and how fast.
struct Belts(Vec<(RigidBodyHandle, f32)>);

impl PhysicsHooks for Belts {
    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        for (belt, speed) in &self.0 {
            if ![context.rigid_body1, context.rigid_body2].contains(&Some(*belt)) {
                continue;
            }
            let Some(contact) = context.rigid_mut() else {
                continue;
            };
            // How the second body moves against the first. It comes out the same whichever of
            // them is the belt, as the normal then points the other way.
            let along = -contact.normal.perp() * *speed;
            for point in contact.solver_contacts.iter_mut() {
                point.tangent_velocity = along;
            }
        }
    }
}

/// A collider, how many times the usual friction it has, and how much it bounces, if not as
/// the tweaks say.
type Surface = (ColliderHandle, f32, Option<f32>);

fn layer(layer: Layer) -> InteractionGroups {
    let group = match layer {
        Layer::Front => Group::GROUP_1,
        Layer::Back => Group::GROUP_2,
        Layer::Ghost => Group::NONE,
    };
    InteractionGroups::new(group, group, InteractionTestMode::And)
}

pub struct Rapier {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    surfaces: Vec<Surface>,
    belts: Belts,
    joints: Vec<ImpulseJointHandle>,
    soft: Vec<(SoftBodyHandle, u8)>,
    tweaks: Tweaks,
}

impl Rapier {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut this = Self {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
            surfaces: Vec::new(),
            belts: Belts(Vec::new()),
            joints: Vec::new(),
            soft: Vec::new(),
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn body(&self, k: usize) -> &RigidBody {
        &self.world.bodies[self.bodies[k]]
    }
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
        let hull = |corners: &[Vec2]| {
            ColliderBuilder::convex_hull(corners).expect("the corners are those of a convex shape")
        };
        let colliders = match body.shape {
            Shape::Ball(r)
            | Shape::Wheel(_, r)
            | Shape::Rock(_, r)
            | Shape::Globe(_, r)
            | Shape::Tile(_, r)
            | Shape::Drum(_, r)
            | Shape::Bin(_, r)
            | Shape::Die(r)
            | Shape::Cab(Vec3 { x: r, .. }) => {
                vec![(ColliderBuilder::ball(r), body.layer)]
            }
            Shape::Cuboid(half) | Shape::Wedge(half) => {
                vec![(ColliderBuilder::cuboid(half.x, half.y), body.layer)]
            }
            Shape::Land(_) => Vec::new(),
            Shape::Capsule(half, r) => vec![(ColliderBuilder::capsule_y(half, r), body.layer)],
            Shape::Polygon(sides, r) => vec![(hull(&Shape::corners(sides, r)), body.layer)],
            Shape::Gear(..) | Shape::Cup(..) | Shape::Semi(_) => {
                let pieces = body.shape.pieces().into_iter();
                let pieces = pieces.map(|(piece, layer)| match piece {
                    Piece::Disk(r) => (ColliderBuilder::ball(r), layer),
                    Piece::Hull(corners) => (hull(&corners), layer),
                });
                pieces.collect()
            }
        };
        let handle = self.world.insert_body(
            kind.translation(body.at.truncate())
                .rotation(angle(body.turn))
                .linvel(body.velocity.truncate())
                .linear_damping(body.drag)
                .angular_damping(body.drag)
                .can_sleep(self.tweaks.sleeping),
        );
        for (collider, depth) in colliders {
            let collider = collider
                .density(body.density)
                .friction(self.tweaks.friction * body.grip)
                .restitution(body.bounce.unwrap_or(self.tweaks.bounce))
                .collision_groups(layer(depth))
                .solver_groups(layer(depth));
            // The bouncier of two decides, as in Box2D, rather than their average.
            let collider = match body.bounce {
                Some(_) => collider.restitution_combine_rule(CoefficientCombineRule::Max),
                None => collider,
            };
            let collider = if body.grip == 0.0 {
                collider.friction_combine_rule(CoefficientCombineRule::Min)
            } else {
                collider
            };
            let collider = self.world.insert_collider(collider, Some(handle));
            self.surfaces.push((collider, body.grip, body.bounce));
        }
        self.bodies.push(handle);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let local =
            |k: usize| (bodies[k].turn.inverse() * (joint.anchor - bodies[k].at)).truncate();
        if let (Some(axis), Some((low, high))) = (joint.slide, joint.limits) {
            let back = |k: usize| (bodies[k].turn.inverse() * axis).truncate();
            let slide = PrismaticJointBuilder::new(back(joint.a))
                .local_axis2(back(joint.b))
                .local_anchor1(local(joint.a))
                .local_anchor2(local(joint.b))
                .contacts_enabled(false)
                .limits([low, high]);
            let slide = if joint.hold > 0.0 {
                slide.motor_velocity(0.0, 1e3).motor_max_force(joint.hold)
            } else {
                slide
            };
            self.joints.push(self.world.insert_impulse_joint(
                self.bodies[joint.a],
                self.bodies[joint.b],
                slide,
            ));
            return;
        }
        let mut hinge = RevoluteJointBuilder::new()
            .local_anchor1(local(joint.a))
            .local_anchor2(local(joint.b))
            .contacts_enabled(false);
        if let Some((low, high)) = joint.limits {
            hinge = hinge.limits([low, high]);
        }
        if joint.hold > 0.0 {
            hinge = hinge.motor_velocity(0.0, 1e3).motor_max_force(joint.hold);
        }
        self.joints.push(self.world.insert_impulse_joint(
            self.bodies[joint.a],
            self.bodies[joint.b],
            hinge,
        ));
    }

    fn pull(&self, joint: usize) -> f32 {
        let settings = &self.world.integration_parameters;
        let substep = settings.dt / settings.num_solver_iterations as f32;
        self.world
            .impulse_joints
            .get(self.joints[joint])
            .map_or(0.0, |joint| {
                Vec2::new(joint.impulses[0], joint.impulses[1]).length() / substep
            })
    }

    fn cut(&mut self, joint: usize) {
        self.world.remove_impulse_joint(self.joints[joint]);
    }

    fn free(&mut self, joint: usize) {
        if let Some(joint) = self.world.impulse_joints.get_mut(self.joints[joint], true) {
            joint.data.limit_axes.remove(JointAxesMask::ANG_X);
        }
    }

    fn run(&mut self, body: usize, speed: f32) {
        let belt = self.bodies[body];
        self.belts.0.retain(|(other, _)| *other != belt);
        self.belts.0.push((belt, speed));
        for &collider in self.world.bodies[belt].colliders() {
            self.world.colliders[collider].set_active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
        }
        self.world.wake_up_all(true);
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

    fn soften(&mut self, blob: &Blob) {
        let handle = self
            .world
            .insert_soft_body(SoftBodyBuilder::disk(blob.at, blob.radius, 18));
        self.soft.push((handle, blob.color));
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.world.integration_parameters.dt = dt;
        self.world.integration_parameters.num_solver_iterations = tweaks.substeps as usize;
        if self.belts.0.is_empty() {
            self.world.step();
        } else {
            self.world.step_with_events(&self.belts, &());
        }
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        let pose = self.body(body).position();
        (
            pose.translation.extend(0.0),
            Quat::from_rotation_z(pose.rotation.angle()),
        )
    }

    fn velocity(&self, body: usize) -> Vec3 {
        self.body(body).linvel().extend(0.0)
    }

    fn push(&mut self, body: usize, velocity: Vec3) {
        self.world.bodies[self.bodies[body]].set_linvel(velocity.truncate(), true);
    }

    fn place(&mut self, body: usize, at: Vec3, turn: Quat) {
        let body = &mut self.world.bodies[self.bodies[body]];
        body.set_position(Pose::new(at.truncate(), angle(turn)), true);
        body.set_linvel(Vec2::ZERO, true);
        body.set_angvel(0.0, true);
    }

    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, _: f32) {
        self.world.bodies[self.bodies[body]]
            .set_next_kinematic_position(Pose::new(at.truncate(), angle(turn)));
    }

    fn friction(&self) -> f32 {
        self.tweaks.friction
    }

    fn asleep(&self, body: usize) -> bool {
        self.body(body).is_sleeping()
    }

    fn counts(&self) -> Counts {
        Counts {
            awake: self.world.active_bodies().count(),
            contacts: self
                .world
                .contact_pairs()
                .filter(|pair| pair.has_any_active_contact())
                .count(),
            joints: self.world.impulse_joints().count(),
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
                    .map(|point| pose.transform_point(point.local_p1).extend(0.0)),
            );
        }
    }

    fn outlines(&self) -> Vec<Outline> {
        self.soft
            .iter()
            .filter_map(|&(handle, color)| {
                let body = self.world.soft_bodies.get(handle)?;
                let particles: Vec<Vec2> = body.particle_positions().collect();
                let edges = body
                    .boundary()
                    .iter()
                    .map(|&[a, b]| [particles[a as usize], particles[b as usize]])
                    .collect();
                Some(Outline {
                    color,
                    edges,
                    skin: body.particle_radius(),
                })
            })
            .collect()
    }

    fn blast(&mut self, center: Vec3, reach: f32, strength: f32) -> bool {
        let center = center.truncate();
        for (handle, _) in &self.soft {
            let Some(body) = self.world.soft_bodies.get_mut(*handle) else {
                continue;
            };
            for k in 0..body.num_particles() {
                let away = body.particle_position(k) - center;
                let distance = away.length();
                if distance < reach {
                    let out = (away / distance.max(0.05) + Vec2::Y * 0.4) * strength;
                    let velocity = body.particle_velocity(k) + out * (1.0 - distance / reach);
                    body.set_particle_velocity(k, velocity);
                }
            }
            body.wake_up();
        }
        false
    }

    fn clutch(&self, ray: Ray, slack: f32) -> Option<(Clutch, f32)> {
        let at = ray.from.truncate();
        self.soft.iter().enumerate().find_map(|(k, (handle, _))| {
            let body = self.world.soft_bodies.get(*handle)?;
            let spots: Vec<Vec2> = body.particle_positions().collect();
            // A line from the point crosses the outline an odd number of times from inside.
            let inside = body
                .boundary()
                .iter()
                .filter(|[a, b]| {
                    let (a, b) = (spots[*a as usize], spots[*b as usize]);
                    (a.y > at.y) != (b.y > at.y)
                        && at.x < a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x)
                })
                .count()
                % 2
                == 1;
            let nearest = spots
                .iter()
                .map(|spot| spot.distance(at))
                .min_by(f32::total_cmp)?;
            if !inside && nearest > body.particle_radius() + slack {
                return None;
            }
            // Near its edge a finger holds a handful, and in the middle all of it.
            let particles = (0..spots.len())
                .filter(|&k| spots[k].distance(at) < nearest + 0.35)
                .collect();
            let clutch = Clutch {
                body: k,
                particles,
                version: body.topology_version(),
            };
            Some((clutch, ray.from.z))
        })
    }

    fn held(&self, clutch: &Clutch) -> Option<Vec3> {
        let (handle, _) = self.soft[clutch.body];
        let body = self.world.soft_bodies.get(handle)?;
        let sum: Vec2 = clutch
            .particles
            .iter()
            .map(|&k| body.particle_position(k))
            .sum();
        Some((sum / clutch.particles.len() as f32).extend(0.0))
    }

    fn tow(&mut self, clutch: &Clutch, velocity: Vec3) {
        let (handle, _) = self.soft[clutch.body];
        if let Some(body) = self.world.soft_bodies.get_mut(handle) {
            for &k in &clutch.particles {
                body.set_particle_velocity(k, velocity.truncate());
            }
            body.wake_up();
        }
    }

    fn corral(&mut self) {
        let (least, most) = (
            Vec2::new(-FLAT_HALF_WIDTH, 0.1),
            Vec2::new(FLAT_HALF_WIDTH, f32::INFINITY),
        );
        for (handle, _) in &self.soft {
            let Some(body) = self.world.soft_bodies.get_mut(*handle) else {
                continue;
            };
            for k in 0..body.num_particles() {
                let at = body.particle_position(k);
                let back = at.clamp(least, most);
                if back != at {
                    body.set_particle_position(k, back);
                    body.set_particle_velocity(k, Vec2::ZERO);
                }
            }
        }
    }

    fn tilt(&mut self, gravity: Vec3) {
        self.world.gravity = gravity.truncate();
    }

    fn rouse(&mut self) {
        self.world.wake_up_all(true);
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        self.world.gravity = Vec2::new(tweaks.wind, -tweaks.gravity);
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
