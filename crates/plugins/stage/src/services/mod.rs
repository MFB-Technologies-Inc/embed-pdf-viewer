//! `services/`: what every area is built on. The events and the scene
//! model, and the placement latch; the host's clock is a field of
//! [`crate::controller::Inner`].

pub mod events;
pub(crate) mod placement_latch;
pub mod scene;
