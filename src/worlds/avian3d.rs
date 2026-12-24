use std::time::Duration;

use avian3d::{
    dynamics::solver::islands::{PhysicsIslands, WakeBody},
    prelude::*,
};
use bevy::{
    MinimalPlugins,
    app::{App, Update},
    ecs::entity::Entity,
    math::{Quat, Vec3},
    prelude::{Command, Transform, TransformPlugin},
    time::TimeUpdateStrategy,
};

use super::{Counts, World};
use crate::{
    scene::{Body, Joint, Shape},
    settings::Tweaks,
};

/// Without these, a hard blast makes Avian's joints feed on their own corrections until what
/// they hold flies off.
const LIMITS: (MaxLinearSpeed, MaxAngularSpeed) = (MaxLinearSpeed(40.0), MaxAngularSpeed(15.0));

/// Avian lives in a Bevy world of its own, with no renderer, so its step can be timed
/// alone and compared with the other engines.
pub struct Avian {
    app: App,
    bodies: Vec<Entity>,
    joints: Vec<Entity>,
    tweaks: Tweaks,
}

impl Avian {
    pub fn new(tweaks: &Tweaks) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, PhysicsPlugins::new(Update)));
        app.finish();
        app.cleanup();
        let mut this = Self {
            app,
            bodies: Vec::new(),
            joints: Vec::new(),
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn get<C: bevy::ecs::component::Component>(&self, body: usize) -> Option<&C> {
        self.app.world().get::<C>(self.bodies[body])
    }
}

impl World for Avian {
    fn add(&mut self, body: &Body) {
        let kind = if body.fixed {
            RigidBody::Static
        } else {
            RigidBody::Dynamic
        };
        let collider = match body.shape {
            Shape::Ball(r) | Shape::Polygon(_, r) => Collider::sphere(r),
            Shape::Cuboid(half) => Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
            Shape::Capsule(half, r) => Collider::capsule(r, half * 2.0),
        };
        let mut entity = self.app.world_mut().spawn((
            kind,
            collider,
            ColliderDensity(body.density),
            Transform::from_translation(body.at).with_rotation(body.turn),
            Position(body.at),
            Rotation(body.turn),
            LinearVelocity(body.velocity),
            LIMITS,
        ));
        if !self.tweaks.sleeping {
            entity.insert(SleepingDisabled);
        }
        self.bodies.push(entity.id());
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let local = |k: usize| bodies[k].turn.inverse() * (joint.anchor - bodies[k].at);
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

    fn cut(&mut self, joint: usize) {
        let world = self.app.world_mut();
        let ends = world
            .get::<SphericalJoint>(self.joints[joint])
            .map(|socket| [socket.body1, socket.body2]);
        world.despawn(self.joints[joint]);
        for body in ends.into_iter().flatten() {
            wake(world, body);
        }
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        let world = self.app.world_mut();
        world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            dt,
        )));
        world.insert_resource(SubstepCount(tweaks.substeps));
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

    fn place(&mut self, body: usize, at: Vec3) {
        let entity = self.bodies[body];
        let world = self.app.world_mut();
        world.entity_mut(entity).insert((
            Position(at),
            Transform::from_translation(at),
            LinearVelocity(Vec3::ZERO),
            AngularVelocity(Vec3::ZERO),
        ));
        wake(world, entity);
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
                .count(),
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

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        let world = self.app.world_mut();
        world.insert_resource(Gravity(Vec3::new(tweaks.wind, -tweaks.gravity, 0.0)));
        world.insert_resource(DefaultFriction(Friction::new(tweaks.friction)));
        world.insert_resource(DefaultRestitution(Restitution::new(tweaks.bounce)));
        for &body in &self.bodies {
            if tweaks.sleeping {
                world.entity_mut(body).remove::<SleepingDisabled>();
            } else {
                world.entity_mut(body).insert(SleepingDisabled);
            }
            wake(world, body);
        }
    }
}

fn wake(world: &mut bevy::ecs::world::World, body: Entity) {
    if world.get::<Sleeping>(body).is_some()
        && let Err(error) = WakeBody(body).apply(world)
    {
        log::warn!("Avian could not wake a body: {error}");
    }
}
