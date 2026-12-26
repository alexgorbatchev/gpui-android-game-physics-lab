use bevy::math::{Quat, Vec3};
use boxdd::{
    BodyDef, BodyId, Capsule, Circle, ExplosionDef, Filter, JointId, Polygon, Position,
    PrismaticJointDef, RevoluteJointDef, Rot, ShapeDef, ShapeId, Vec2, WorldDef,
};

use super::{Counts, World, angle, rig};
use crate::{
    scene::{Body, Joint, Layer, Piece, Rig, Shape},
    settings::Tweaks,
};

/// A shape, how many times the usual friction it has, and how much it bounces, if not as the
/// tweaks say.
type Surface = (ShapeId, f32, Option<f32>);

fn layer(layer: Layer) -> Filter {
    let bits = match layer {
        Layer::Front => 1,
        Layer::Back => 2,
        Layer::Ghost => 0,
    };
    Filter::new(bits, bits, 0)
}

fn hull(corners: &[bevy::math::Vec2]) -> Polygon {
    let corners: Vec<Vec2> = corners.iter().map(|at| Vec2::new(at.x, at.y)).collect();
    Polygon::from_points(&corners, 0.0).expect("the corners are those of a convex shape")
}

pub struct Box2d {
    world: boxdd::World,
    bodies: Vec<BodyId>,
    shapes: Vec<Surface>,
    joints: Vec<JointId>,
    rig: Option<Rig>,
    /// Seconds since the scene began.
    time: f32,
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
            rig: None,
            time: 0.0,
            tweaks: tweaks.clone(),
        };
        this.retune(tweaks);
        this
    }

    fn body(&self, k: usize) -> boxdd::BodyRef<'_> {
        self.world.body(self.bodies[k]).expect("bodies stay")
    }

    fn wake(&mut self) {
        for &id in &self.bodies {
            if let Some(mut body) = self.world.body_mut(id) {
                body.set_awake(true);
            }
        }
    }

    fn body_mut(&mut self, k: usize) -> boxdd::BodyMut<'_> {
        self.world.body_mut(self.bodies[k]).expect("bodies stay")
    }
}

impl World for Box2d {
    fn add(&mut self, body: &Body) {
        let kind = if body.guided {
            BodyDef::kinematic()
        } else if body.fixed {
            BodyDef::static_body()
        } else {
            BodyDef::dynamic()
        };
        let id = self.world.create_body(
            kind.position(position(body.at))
                .rotation(Rot::from_radians(angle(body.turn)))
                .linear_velocity(Vec2::new(body.velocity.x, body.velocity.y))
                .linear_damping(body.drag)
                .angular_damping(body.drag),
        );
        let surface = |depth| {
            let surface = ShapeDef::default().density(body.density);
            surface.filter(layer(depth))
        };
        let own = surface(body.layer);
        let shapes = match body.shape {
            Shape::Ball(r)
            | Shape::Wheel(_, r)
            | Shape::Rock(_, r)
            | Shape::Globe(_, r)
            | Shape::Tile(_, r)
            | Shape::Drum(_, r)
            | Shape::Bin(_, r)
            | Shape::Die(r)
            | Shape::Cab(Vec3 { x: r, .. }) => {
                let ball = Circle::new(Vec2::ZERO, r);
                vec![self.world.create_circle_shape(id, own, ball)]
            }
            Shape::Land(_) => Vec::new(),
            Shape::Cuboid(half) | Shape::Wedge(half) => {
                let block = Polygon::try_box(half.x, half.y).expect("a box has size");
                vec![self.world.create_polygon_shape(id, own, block)]
            }
            Shape::Capsule(half, r) => {
                let bar = Capsule::new(Vec2::new(0.0, -half), Vec2::new(0.0, half), r);
                vec![self.world.create_capsule_shape(id, own, bar)]
            }
            Shape::Polygon(sides, r) => {
                let block = hull(&Shape::corners(sides, r));
                vec![self.world.create_polygon_shape(id, own, block)]
            }
            Shape::Gear(..) | Shape::Cup(..) | Shape::Semi(_) => {
                let pieces = body.shape.pieces().into_iter();
                let pieces = pieces.map(|(piece, depth)| match piece {
                    Piece::Disk(r) => {
                        let ball = Circle::new(Vec2::ZERO, r);
                        self.world.create_circle_shape(id, surface(depth), ball)
                    }
                    Piece::Hull(corners) => {
                        self.world
                            .create_polygon_shape(id, surface(depth), hull(&corners))
                    }
                });
                pieces.collect()
            }
        };
        for shape in shapes {
            let shape = shape.expect("the shape is valid");
            if let Some(mut shape) = self.world.shape_mut(shape) {
                shape.set_friction(self.tweaks.friction * body.grip);
                shape.set_restitution(body.bounce.unwrap_or(self.tweaks.bounce));
            }
            self.shapes.push((shape, body.grip, body.bounce));
        }
        self.bodies.push(id);
    }

    fn join(&mut self, joint: &Joint, _: &[Body]) {
        if let (Some(axis), Some((low, high))) = (joint.slide, joint.limits) {
            let slide = PrismaticJointDef::from_world_anchor_and_axis(
                &self.world,
                self.bodies[joint.a],
                self.bodies[joint.b],
                position(joint.anchor),
                Vec2::new(axis.x, axis.y),
            )
            .expect("both bodies exist")
            .enable_limit(true)
            .limits(low, high)
            .enable_motor(joint.hold > 0.0)
            .max_motor_force(joint.hold);
            let slide = self.world.create_prismatic_joint(slide);
            self.joints.push(slide.expect("the joint is valid"));
            return;
        }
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
        if joint.hold > 0.0 {
            hinge = hinge.enable_motor(true).max_motor_torque(joint.hold);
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

    fn free(&mut self, joint: usize) {
        if let Ok(mut hinge) = self.world.revolute_joint_mut(self.joints[joint]) {
            hinge.enable_limit(false);
            hinge.wake_bodies();
        }
    }

    fn run(&mut self, body: usize, speed: f32) {
        let belt = self.bodies[body];
        for (shape, ..) in &self.shapes {
            if let Some(mut shape) = self.world.shape_mut(*shape)
                && shape.body_id() == belt
            {
                let surface = shape.surface_material().tangent_speed(speed);
                shape.set_surface_material(surface);
            }
        }
        self.wake();
    }

    fn drive(&mut self, joint: usize, speed: f32, push: f32) {
        if let Ok(mut slide) = self.world.prismatic_joint_mut(self.joints[joint]) {
            slide.set_target_motor_speed(speed);
            slide.set_max_motor_force(push);
            slide.wake_bodies();
        }
    }

    fn touched(&self, body: usize, least: f32) -> bool {
        let own = self.bodies[body];
        self.body(body).contact_data().iter().any(|contact| {
            [contact.shape_a, contact.shape_b].iter().any(|&shape| {
                let other = self.world.shape(shape).map(|shape| shape.body_id());
                let other = other.filter(|other| *other != own);
                let other = other.and_then(|other| self.world.body(other));
                other.is_some_and(|other| {
                    other.body_type() == boxdd::BodyType::Dynamic && other.mass() > least
                })
            })
        })
    }

    fn rig(&mut self, rig: &Rig, _: &[Body]) {
        self.rig = Some(rig.clone());
    }

    fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.time += dt;
        let wind = rig::breeze(self.time);
        for &(id, ..) in &self.shapes {
            let Some(mut shape) = self.world.shape_mut(id) else {
                continue;
            };
            match &self.rig {
                Some(Rig::Water(water)) => {
                    let still = Vec2::ZERO;
                    shape.apply_buoyancy(
                        Vec2::Y,
                        position(water.high),
                        1.0,
                        still,
                        2.5,
                        1.0,
                        false,
                    );
                }
                Some(Rig::Wind) => {
                    shape.apply_wind(Vec2::new(wind.x, 0.0), 1.0, 0.6, true);
                }
                _ => break,
            }
        }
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

    fn place(&mut self, body: usize, at: Vec3, turn: Quat) {
        let mut body = self.body_mut(body);
        body.set_transform(position(at), Rot::from_radians(angle(turn)));
        body.set_linear_velocity(Vec2::ZERO);
        body.set_angular_velocity(0.0);
        body.set_awake(true);
    }

    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, dt: f32) {
        let mut body = self.body_mut(body);
        let (from, was) = (body.position(), body.rotation());
        // The short way around.
        let by = Quat::from_rotation_z(angle(turn) - was.s.atan2(was.c));
        body.set_awake(true);
        body.set_linear_velocity(Vec2::new((at.x - from.x) / dt, (at.y - from.y) / dt));
        body.set_angular_velocity(angle(by) / dt);
    }

    fn friction(&self) -> f32 {
        self.tweaks.friction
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

    fn blast(&mut self, center: Vec3, reach: f32, strength: f32) -> bool {
        self.world.explode(ExplosionDef {
            position: position(center),
            radius: reach * 0.15,
            falloff: reach * 0.85,
            // Its push grows with a body's width, and the weight with its area.
            impulse_per_length: strength * 0.4,
            ..Default::default()
        });
        true
    }

    fn tilt(&mut self, gravity: Vec3) {
        self.world.set_gravity(Vec2::new(gravity.x, gravity.y));
    }

    fn rouse(&mut self) {
        self.wake();
    }

    fn retune(&mut self, tweaks: &Tweaks) {
        self.tweaks = tweaks.clone();
        self.world
            .set_gravity(Vec2::new(tweaks.wind, -tweaks.gravity));
        self.world.enable_sleeping(tweaks.sleeping);
        for &(id, grip, bounce) in &self.shapes {
            if let Some(mut shape) = self.world.shape_mut(id) {
                shape.set_friction(tweaks.friction * grip);
                shape.set_restitution(bounce.unwrap_or(tweaks.bounce));
            }
        }
        self.wake();
    }
}
