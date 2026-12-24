//! The rendering of a [`Call`](crate::Call) against the command tree a tool
//! builds at runtime. The call's data lives in crumbkit-codes.

mod render;

pub use render::RenderCall;
pub(crate) use render::{render, words};
