use bevy::math::{Quat, Vec3};
use boxdd::{
    BodyDef, BodyId, Capsule, Circle, JointId, Polygon, Position, RevoluteJointDef, Rot, ShapeDef,
    ShapeId, Vec2, WorldDef,
};

use super::{Counts, World, angle};
use crate::{
    scene::{Body, Joint, Shape},
    settings::Tweaks,
};

pub struct Box2d {
    world: boxdd::World,
    bodies: Vec<BodyId>,
    shapes: Vec<ShapeId>,
    joints: Vec<JointId>,
    tweaks: Tweaks,
}

fn position(at: Vec3) -> Position {
    Position::new(at.x, at.y)
}

impl Box2d {
    pub fn new(tweaks: &Tweaks) -> Self {
        let world =
            boxdd::World::new(WorldDef::default().gravity(Vec2::new(tweaks.wind, -tweaks.gravity)));
        let mut this = Self {
            world,
            bodies: Vec::new(),
            shapes: Vec::new(),
            joints: Vec::new(),
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn body(&self, k: usize) -> boxdd::BodyRef<'_> {
        self.world.body(self.bodies[k]).expect("bodies stay")
    }

    fn body_mut(&mut self, k: usize) -> boxdd::BodyMut<'_> {
        self.world.body_mut(self.bodies[k]).expect("bodies stay")
    }
}

impl World for Box2d {
    fn add(&mut self, body: &Body) {
        let kind = if body.fixed {
            BodyDef::static_body()
        } else {
            BodyDef::dynamic()
        };
        let id = self.world.create_body(
            kind.position(position(body.at))
                .rotation(Rot::from_radians(angle(body.turn)))
                .linear_velocity(Vec2::new(body.velocity.x, body.velocity.y)),
        );
        let surface = ShapeDef::default().density(body.density);
        let shape = match body.shape {
            Shape::Ball(r) => {
                self.world
                    .create_circle_shape(id, surface, Circle::new(Vec2::ZERO, r))
            }
            Shape::Cuboid(half) => self.world.create_polygon_shape(
                id,
                surface,
                Polygon::try_box(half.x, half.y).expect("a box has size"),
            ),
            Shape::Capsule(half, r) => self.world.create_capsule_shape(
                id,
                surface,
                Capsule::new(Vec2::new(0.0, -half), Vec2::new(0.0, half), r),
            ),
            Shape::Polygon(sides, r) => {
                let corners: Vec<Vec2> = Shape::corners(sides, r)
                    .iter()
                    .map(|corner| Vec2::new(corner.x, corner.y))
                    .collect();
                self.world.create_polygon_shape(
                    id,
                    surface,
                    Polygon::from_points(&corners, 0.0).expect("a regular polygon is convex"),
                )
            }
        }
        .expect("the shape is valid");
        if let Some(mut shape) = self.world.shape_mut(shape) {
            shape.set_friction(self.tweaks.friction);
            shape.set_restitution(self.tweaks.bounce);
        }
        self.shapes.push(shape);
        self.bodies.push(id);
    }

    fn join(&mut self, joint: &Joint, _: &[Body]) {
        let mut hinge = RevoluteJointDef::from_world_anchor(
            &self.world,
            self.bodies[joint.a],
            self.bodies[joint.b],
            position(joint.anchor),
        )
        .expect("both bodies exist");
        if let Some((low, high)) = joint.limits {
            hinge = hinge.enable_limit(true).limits(low, high);
        }
        let hinge = self
            .world
            .create_revolute_joint(hinge)
            .expect("the joint is valid");
        self.joints.push(hinge);
    }

    fn pull(&self, joint: usize) -> f32 {
        self.world.joint(self.joints[joint]).map_or(0.0, |joint| {
            let force = joint.constraint_force();
            force.x.hypot(force.y)
        })
    }

    fn cut(&mut self, joint: usize) {
        self.world.destroy_joint(self.joints[joint]);
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.world.step(dt, tweaks.substeps as i32);
    }

    fn pose(&self, body: usize) -> (Vec3, Quat) {
        let body = self.body(body);
        let (at, turn) = (body.position(), body.rotation());
        (
            Vec3::new(at.x, at.y, 0.0),
            Quat::from_rotation_z(turn.s.atan2(turn.c)),
        )
    }

    fn velocity(&self, body: usize) -> Vec3 {
        let velocity = self.body(body).linear_velocity();
        Vec3::new(velocity.x, velocity.y, 0.0)
    }

    fn push(&mut self, body: usize, velocity: Vec3) {
        let mut body = self.body_mut(body);
        body.set_awake(true);
        body.set_linear_velocity(Vec2::new(velocity.x, velocity.y));
    }

    fn place(&mut self, body: usize, at: Vec3) {
        let mut body = self.body_mut(body);
        body.set_transform(position(at), Rot::from_radians(0.0));
        body.set_linear_velocity(Vec2::ZERO);
        body.set_angular_velocity(0.0);
        body.set_awake(true);
    }

    fn asleep(&self, body: usize) -> bool {
        !self.body(body).is_awake()
    }

    fn counts(&self) -> Counts {
        let counters = self.world.counters();
        Counts {
            awake: self.world.awake_body_count() as usize,
            contacts: counters.contact_count as usize,
            joints: counters.joint_count as usize,
            islands: Some(counters.island_count as usize),
            memory: Some(counters.byte_count),
        }
    }

    fn contacts(&self, out: &mut Vec<Vec3>) {
        for &id in &self.bodies {
            let Some(body) = self.world.body(id) else {
                continue;
            };
            for contact in body.contact_data() {
                // Both bodies list the contact; take it from the first alone.
                let Some(first) = self.world.shape(contact.shape_a) else {
                    continue;
                };
                if first.body_id() != id {
                    continue;
                }
                let center = body.world_center_of_mass();
                out.extend(contact.manifold.points().iter().map(|point| {
                    Vec3::new(
                        center.x + point.anchor_a.x,
                        center.y + point.anchor_a.y,
                        0.0,
                    )
                }));
            }
        }
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        self.world
            .set_gravity(Vec2::new(tweaks.wind, -tweaks.gravity));
        self.world.enable_sleeping(tweaks.sleeping);
        for &id in &self.shapes {
            if let Some(mut shape) = self.world.shape_mut(id) {
                shape.set_friction(tweaks.friction);
                shape.set_restitution(tweaks.bounce);
            }
        }
        for &id in &self.bodies {
            if let Some(mut body) = self.world.body_mut(id) {
                body.set_awake(true);
            }
        }
    }
}
