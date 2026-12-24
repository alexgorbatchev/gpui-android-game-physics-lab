use bevy::math::{Quat, Vec3};
use boxddd::{
    BodyId, BodyType, BoxHull, Capsule, Foundation, JointId, ShapeId, Sphere, SphericalJointDef,
    Transform,
};

use super::{Counts, World};
use crate::{
    scene::{Body, Joint, Shape},
    settings::Tweaks,
};

const ALIVE: &str = "Box3D owns the body";

pub struct Box3d {
    foundation: &'static Foundation,
    world: boxddd::World,
    bodies: Vec<BodyId>,
    shapes: Vec<ShapeId>,
    joints: Vec<JointId>,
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
            joints: Vec::new(),
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }
}

impl World for Box3d {
    fn add(&mut self, body: &Body) {
        let kind = if body.fixed {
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
                    .build(),
            )
            .expect("the body is valid");
        let surface = self
            .foundation
            .shape_def_builder()
            .density(body.density)
            .friction(self.tweaks.friction)
            .restitution(self.tweaks.bounce)
            .build();
        let shape = match body.shape {
            Shape::Ball(r) | Shape::Polygon(_, r) => {
                let ball = Sphere::new(boxddd::Vec3::new(0.0, 0.0, 0.0), r);
                self.world.create_sphere_shape(id, &surface, &ball)
            }
            Shape::Cuboid(half) => {
                let hull = BoxHull::new(half.x, half.y, half.z).expect("a box has size");
                self.world.create_hull_shape(id, &surface, &hull)
            }
            Shape::Capsule(half, r) => {
                let capsule = Capsule::new(
                    boxddd::Vec3::new(0.0, -half, 0.0),
                    boxddd::Vec3::new(0.0, half, 0.0),
                    r,
                );
                self.world.create_capsule_shape(id, &surface, &capsule)
            }
        }
        .expect("the shape is valid");
        self.shapes.push(shape);
        self.bodies.push(id);
    }

    fn join(&mut self, joint: &Joint, bodies: &[Body]) {
        let frame = |k: usize| {
            let back = bodies[k].turn.inverse();
            Transform::new(vector(back * (joint.anchor - bodies[k].at)), rotation(back))
        };
        let socket = SphericalJointDef::new(self.bodies[joint.a], self.bodies[joint.b])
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

    fn cut(&mut self, joint: usize) {
        if let Err(error) = self.world.destroy_joint(self.joints[joint], true) {
            log::error!("Box3D kept a joint: {error}");
        }
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        if let Err(error) = self
            .world
            .step(dt, tweaks.substeps as i32)
            .and_then(|outcome| outcome.into_result())
        {
            log::error!("Box3D step failed: {error}");
        }
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        let id = self.bodies[body];
        let at = self.world.body_position(id).expect(ALIVE);
        let turn = self.world.body_rotation(id).expect(ALIVE);
        (
            Vec3::new(at.x, at.y, at.z),
            Quat::from_xyzw(turn.v.x, turn.v.y, turn.v.z, turn.s),
        )
    }

    fn velocity(&self, body: usize) -> Vec3 {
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

    fn place(&mut self, body: usize, at: Vec3) {
        let id = self.bodies[body];
        self.world
            .set_body_transform(id, vector(at), rotation(Quat::IDENTITY))
            .and_then(|()| self.world.set_body_linear_velocity(id, vector(Vec3::ZERO)))
            .and_then(|()| self.world.set_body_angular_velocity(id, vector(Vec3::ZERO)))
            .and_then(|()| self.world.set_body_awake(id, true))
            .expect(ALIVE);
    }

    fn asleep(&self, body: usize) -> bool {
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

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        let gravity = Vec3::new(tweaks.wind, -tweaks.gravity, 0.0);
        self.world
            .set_gravity(vector(gravity))
            .and_then(|()| self.world.enable_sleeping(tweaks.sleeping))
            .expect("the world is idle");
        for &id in &self.shapes {
            self.world
                .set_shape_friction(id, tweaks.friction)
                .and_then(|()| self.world.set_shape_restitution(id, tweaks.bounce))
                .expect("Box3D owns the shape");
        }
        for &id in &self.bodies {
            self.world.set_body_awake(id, true).expect(ALIVE);
        }
    }
}
