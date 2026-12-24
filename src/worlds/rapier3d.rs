use bevy::math::{Mat3, Quat, Vec3};
use rapier3d::prelude::*;

use super::{Cloth, Clutch, Counts, World};
use crate::{
    scene::{Body, Joint, Shape, Sheet},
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

pub struct Rapier {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    joints: Vec<ImpulseJointHandle>,
    /// The impulse each joint met at the start of the last step.
    jerks: Vec<f32>,
    tweaks: Tweaks,
}

impl Rapier {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut this = Self {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
            joints: Vec::new(),
            jerks: Vec::new(),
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
        (give.inverse() * parting).length()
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
        let kind = if body.fixed {
            RigidBodyBuilder::fixed()
        } else {
            RigidBodyBuilder::dynamic()
        };
        let collider = match body.shape {
            Shape::Ball(r) | Shape::Polygon(_, r) => ColliderBuilder::ball(r),
            Shape::Cuboid(half) => ColliderBuilder::cuboid(half.x, half.y, half.z),
            Shape::Capsule(half, r) => ColliderBuilder::capsule_y(half, r),
        };
        let (handle, _) = self.world.insert(
            kind.pose(Pose::from_parts(body.at, body.turn))
                .linvel(body.velocity)
                .can_sleep(self.tweaks.sleeping),
            collider
                .density(body.density)
                .friction(self.tweaks.friction)
                .restitution(self.tweaks.bounce),
        );
        self.bodies.push(handle);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let local = |k: usize| bodies[k].turn.inverse() * (joint.anchor - bodies[k].at);
        let socket = SphericalJointBuilder::new()
            .local_anchor1(local(joint.a))
            .local_anchor2(local(joint.b))
            .contacts_enabled(false);
        self.joints.push(self.world.insert_impulse_joint(
            self.bodies[joint.a],
            self.bodies[joint.b],
            socket,
        ));
    }

    fn pull(&self, joint: usize) -> f32 {
        let settings = &self.world.integration_parameters;
        let substep = settings.dt / settings.num_solver_iterations as f32;
        self.world
            .impulse_joints
            .get(self.joints[joint])
            .map_or(0.0, |found| {
                // These are the last substep's alone, and the first already absorbed any jerk.
                let [x, y, z] = [0, 1, 2].map(|axis| found.impulses[axis]);
                Vec3::new(x, y, z).length() / substep + self.jerks[joint] / GIVE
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

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.world.integration_parameters.dt = dt;
        self.world.integration_parameters.num_solver_iterations = tweaks.substeps as usize;
        self.jerks = self.joints.iter().map(|&joint| self.jerk(joint)).collect();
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

    fn place(&mut self, body: usize, at: Vec3) {
        let body = &mut self.world.bodies[self.bodies[body]];
        body.set_translation(at, true);
        body.set_linvel(Vec3::ZERO, true);
        body.set_angvel(Vec3::ZERO, true);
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

    fn blast(&mut self, center: Vec3, reach: f32, strength: f32) {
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
