use bevy::math::{Quat, Vec2, Vec3};
use rapier2d::prelude::*;

use super::{Counts, Outline, World, angle};
use crate::{
    scene::{Blob, Body, Joint, Shape},
    settings::Tweaks,
};

pub struct Rapier {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    soft: Vec<(SoftBodyHandle, u8)>,
    tweaks: Tweaks,
}

impl Rapier {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut this = Self {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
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
        let kind = if body.fixed {
            RigidBodyBuilder::fixed()
        } else {
            RigidBodyBuilder::dynamic()
        };
        let collider = match body.shape {
            Shape::Ball(r) => ColliderBuilder::ball(r),
            Shape::Cuboid(half) => ColliderBuilder::cuboid(half.x, half.y),
            Shape::Capsule(half, r) => ColliderBuilder::capsule_y(half, r),
            Shape::Polygon(sides, r) => ColliderBuilder::convex_hull(&Shape::corners(sides, r))
                .expect("a regular polygon is convex"),
        };
        let (handle, _) = self.world.insert(
            kind.translation(body.at.truncate())
                .rotation(angle(body.turn))
                .linvel(body.velocity.truncate())
                .can_sleep(self.tweaks.sleeping),
            collider
                .density(body.density)
                .friction(self.tweaks.friction)
                .restitution(self.tweaks.bounce),
        );
        self.bodies.push(handle);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let local =
            |k: usize| (bodies[k].turn.inverse() * (joint.anchor - bodies[k].at)).truncate();
        let mut hinge = RevoluteJointBuilder::new()
            .local_anchor1(local(joint.a))
            .local_anchor2(local(joint.b))
            .contacts_enabled(false);
        if let Some((low, high)) = joint.limits {
            hinge = hinge.limits([low, high]);
        }
        self.world
            .insert_impulse_joint(self.bodies[joint.a], self.bodies[joint.b], hinge);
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
        self.world.step();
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

    fn place(&mut self, body: usize, at: Vec3) {
        let body = &mut self.world.bodies[self.bodies[body]];
        body.set_translation(at.truncate(), true);
        body.set_linvel(Vec2::ZERO, true);
        body.set_angvel(0.0, true);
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

    fn blast(&mut self, center: Vec2, strength: f32) {
        for (handle, _) in &self.soft {
            if let Some(body) = self.world.soft_bodies.get_mut(*handle) {
                body.apply_radial_impulse(center, 3.0, strength * 0.1, true);
            }
        }
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        self.world.gravity = Vec2::new(tweaks.wind, -tweaks.gravity);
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
