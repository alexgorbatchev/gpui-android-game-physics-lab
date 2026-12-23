use bevy::math::{Quat, Vec3};
use rapier3d::prelude::*;

use super::{Counts, World};
use crate::{
    scene::{Body, Joint, Shape},
    settings::Tweaks,
};

pub struct Rapier {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    tweaks: Tweaks,
}

impl Rapier {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut this = Self {
            world: PhysicsWorld::new(),
            bodies: Vec::new(),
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
        self.world
            .insert_impulse_joint(self.bodies[joint.a], self.bodies[joint.b], socket);
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.world.integration_parameters.dt = dt;
        self.world.integration_parameters.num_solver_iterations = tweaks.substeps as usize;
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

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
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
