//! Box3D's recordings. They hold what was done to a world, not where its bodies went, and
//! play back by simulating it again.
//!
//! The safe wrapper cannot tell where a body is during playback, and lends out the world
//! while it records, so this talks to Box3D itself. Only the thread that owns the world does,
//! and every pointer lives as long as the value that holds it.

use std::ptr::NonNull;

use bevy::math::{Quat, Vec3};
use boxddd_sys::ffi;

/// Playback jumps back to the nearest of the states it keeps, in at most this many bytes.
const KEPT: usize = 24 << 20;

pub struct Recording(NonNull<ffi::b3Recording>);

fn number(world: &mut boxddd::World) -> Option<ffi::b3WorldId> {
    // SAFETY: Recording only watches the world, and stops before the world goes.
    match unsafe { boxddd::raw::world_raw_guard(world) } {
        Ok(guard) => Some(guard.world_id()),
        Err(error) => {
            log::error!("Box3D gave no world to record: {error}");
            None
        }
    }
}

impl Recording {
    /// `stop` must come before either goes.
    pub fn start(world: &mut boxddd::World) -> Option<Self> {
        let world = number(world)?;
        // SAFETY: The world is alive, and the buffer lives until `self` goes.
        unsafe {
            let buffer = NonNull::new(ffi::b3CreateRecording(1 << 20))?;
            ffi::b3World_StartRecording(world, buffer.as_ptr());
            Some(Self(buffer))
        }
    }

    pub fn stop(&self, world: &mut boxddd::World) {
        if let Some(world) = number(world) {
            // SAFETY: Both are alive.
            unsafe { ffi::b3World_StopRecording(world) };
        }
    }

    /// Call it after `stop`.
    pub fn play(&self) -> Option<Player> {
        // SAFETY: The buffer is alive and whole, and the player keeps a copy of its own.
        unsafe {
            let data = ffi::b3Recording_GetData(self.0.as_ptr());
            let size = ffi::b3Recording_GetSize(self.0.as_ptr());
            let player = NonNull::new(ffi::b3CreatePlayer(data.cast(), size, 1))?;
            ffi::b3RecPlayer_SetKeyframePolicy(player.as_ptr(), KEPT, 30);
            log::info!("recording: {size} bytes");
            Some(Player(player))
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // SAFETY: Nothing else holds the buffer, and no world writes to it any more.
        unsafe { ffi::b3DestroyRecording(self.0.as_ptr()) };
    }
}

/// A recording as it plays, in a world of its own.
pub struct Player(NonNull<ffi::b3RecPlayer>);

impl Player {
    pub fn steps(&self) -> u32 {
        // SAFETY: The player lives as long as `self`, here and below.
        unsafe { ffi::b3RecPlayer_GetFrameCount(self.0.as_ptr()) }.max(0) as u32
    }

    pub fn seek(&mut self, step: u32) {
        unsafe {
            if ffi::b3RecPlayer_GetFrame(self.0.as_ptr()) != step as i32 {
                ffi::b3RecPlayer_SeekFrame(self.0.as_ptr(), step as i32);
            }
        }
    }

    /// Bodies are numbered in the order they were added. `None` before this one was.
    fn body(&self, body: usize) -> Option<ffi::b3BodyId> {
        unsafe {
            let id = ffi::b3RecPlayer_GetBodyId(self.0.as_ptr(), body as i32);
            ffi::b3Body_IsValid(id).then_some(id)
        }
    }

    pub fn pose(&self, body: usize) -> Option<(Vec3, Quat)> {
        let id = self.body(body)?;
        // SAFETY: The body is in the player's world, here and below.
        let ffi::b3Transform { p, q } = unsafe { ffi::b3Body_GetTransform(id) };
        Some((
            Vec3::new(p.x, p.y, p.z),
            Quat::from_xyzw(q.v.x, q.v.y, q.v.z, q.s),
        ))
    }

    pub fn velocity(&self, body: usize) -> Vec3 {
        self.body(body).map_or(Vec3::ZERO, |id| {
            let v = unsafe { ffi::b3Body_GetLinearVelocity(id) };
            Vec3::new(v.x, v.y, v.z)
        })
    }

    pub fn asleep(&self, body: usize) -> bool {
        self.body(body)
            .is_some_and(|id| unsafe { !ffi::b3Body_IsAwake(id) })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe { ffi::b3DestroyPlayer(self.0.as_ptr()) };
    }
}
