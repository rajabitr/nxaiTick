//! The drawing engine of nxaiTick: drawings anchored in time and price, the tools that
//! turn anchors into geometry, hit-testing, handles, creating and editing with the pointer,
//! the magnet, undo and redo, and the saved JSON document.
//!
//! The scene owns an [`Engine`], gives it the drawing commands and the pointer events that
//! fall on a plot, and asks it to paint the drawings layer and its part of the overlay.
//! The engine sees the chart through [`Chart`] and measures text through [`Measure`].
#![forbid(unsafe_code)]

pub mod alerts;
#[cfg(feature = "detect")]
pub mod detect;
pub mod engine;
pub mod geom;
pub mod history;
pub mod json;
pub mod model;
pub mod set;
pub mod style;
pub mod tools;

pub use alerts::Alerts;
pub use engine::{paint, paint_within, Crosshair, Dirty, Engine, Reply};
pub use model::{Anchor, Chart, Drawing, Measure};
pub use set::DrawingSet;
pub use style::{LevelLine, Style};
