//! Models that a game puts together in code.

use std::sync::Arc;

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    color::LinearRgba,
    ecs::{entity::Entity, world::World},
    light::NotShadowCaster,
    mesh::{Mesh, Mesh3d, PrimitiveTopology},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Transform, Visibility},
};

use crate::{
    form::{Form, Paint},
    sim::Sim,
};

struct Shown {
    entity: Entity,
    form: Arc<Form>,
    paint: Paint,
}

#[derive(Default)]
pub struct Models {
    /// One for each paint, made on first use.
    paints: Vec<Handle<StandardMaterial>>,
    shown: Vec<Shown>,
    /// Models that look alike share a mesh.
    meshes: Vec<(Arc<Form>, Handle<Mesh>)>,
}

impl Models {
    /// Brings what is on the stage in line with what the game has now. Returns whether anything
    /// changed.
    pub fn show(&mut self, world: &mut World, sim: &Sim) -> bool {
        let all = sim.game.as_ref().map_or(&[][..], |game| game.models());
        let mut changed = false;
        for old in self.shown.drain(all.len().min(self.shown.len())..) {
            world.despawn(old.entity);
            changed = true;
        }
        if all.is_empty() {
            self.meshes.clear();
            return changed;
        }
        if self.paints.is_empty() {
            self.paints = paints(world);
        }
        for (k, model) in all.iter().enumerate() {
            let (at, turn) = match model.body {
                Some(body) => {
                    let (at, turn) = sim.shown(body);
                    (at + turn * model.at, turn * model.turn)
                }
                None => (model.at, model.turn),
            };
            let place = Transform::from_translation(at)
                .with_rotation(turn)
                .with_scale(bevy::math::Vec3::splat(model.scale));
            let seen = if model.hidden {
                Visibility::Hidden
            } else {
                Visibility::Visible
            };
            let paint = MeshMaterial3d(self.paints[model.paint as usize].clone());
            let Some(old) = self.shown.get_mut(k) else {
                let mesh = Mesh3d(self.mesh(world, &model.form));
                let mut entity = world.spawn((mesh, paint, place, seen));
                if model.paint == Paint::Glow {
                    entity.insert(NotShadowCaster);
                }
                let entity = entity.id();
                self.shown.push(Shown {
                    entity,
                    form: model.form.clone(),
                    paint: model.paint,
                });
                changed = true;
                continue;
            };
            let entity = old.entity;
            if let Some(mut now) = world.get_mut::<Transform>(entity)
                && *now != place
            {
                *now = place;
                changed = true;
            }
            if let Some(mut now) = world.get_mut::<Visibility>(entity)
                && *now != seen
            {
                *now = seen;
                changed = true;
            }
            if old.paint != model.paint {
                old.paint = model.paint;
                let mut entity = world.entity_mut(entity);
                entity.insert(paint);
                if model.paint == Paint::Glow {
                    entity.insert(NotShadowCaster);
                } else {
                    entity.remove::<NotShadowCaster>();
                }
                changed = true;
            }
            if !Arc::ptr_eq(&old.form, &model.form) {
                old.form = model.form.clone();
                let mesh = Mesh3d(self.mesh(world, &model.form));
                world.entity_mut(entity).insert(mesh);
                changed = true;
            }
        }
        // The game keeps the forms that it may show again.
        let shown = &self.shown;
        self.meshes
            .retain(|(form, _)| shown.iter().any(|one| Arc::ptr_eq(&one.form, form)));
        changed
    }

    fn mesh(&mut self, world: &mut World, form: &Arc<Form>) -> Handle<Mesh> {
        if let Some((_, mesh)) = self
            .meshes
            .iter()
            .find(|(known, _)| Arc::ptr_eq(known, form))
        {
            return mesh.clone();
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, form.points.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, form.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, form.colors.clone());
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        self.meshes.push((form.clone(), mesh.clone()));
        mesh
    }
}

/// In the order of `Paint`. A model's own colors show through each.
fn paints(world: &mut World) -> Vec<Handle<StandardMaterial>> {
    let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
    let plain = StandardMaterial {
        perceptual_roughness: 0.55,
        ..Default::default()
    };
    let lit = StandardMaterial {
        emissive: LinearRgba::rgb(0.18, 0.14, 0.04),
        ..plain.clone()
    };
    let bad = StandardMaterial {
        base_color: LinearRgba::rgb(1.0, 0.18, 0.14).into(),
        emissive: LinearRgba::rgb(0.3, 0.02, 0.01),
        ..plain.clone()
    };
    let glow = StandardMaterial {
        base_color: LinearRgba::rgb(2.2, 2.0, 1.8).into(),
        unlit: true,
        ..plain.clone()
    };
    [plain, lit, bad, glow]
        .map(|paint| paints.add(paint))
        .to_vec()
}
