//! Camera app (owner request 2026-12-08, OpenSpec `camera-bringup` 3.3): a live viewfinder, the
//! shutter, a front/back switch. The core runs `cyore-camera stream` (`camera` command) and the
//! helper writes /run/cyore/camera/{frame.ppm,state,shot}; `worker.rs` reads those files on a
//! background thread (decoding and rotating each frame there), `model.rs` holds the pure state, and
//! `render.rs` draws the screen (content coordinates, like gps_screen.rs). Photos go to
//! /root/Pictures, so the Media screen lists them.

mod model;
mod render;
pub mod worker;

#[cfg(test)]
mod tests;

pub use model::{parse_shot, parse_state, rotation, CamState, CameraModel, Shot, KEEPALIVE_MS};
pub use render::{layout, render, CameraLayout, CameraTarget, View};
