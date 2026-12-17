//! Shared contract for the collector (`phtt`), the adapters, and the server.
//!
//! Everything that crosses a crate or network boundary is defined here so the
//! three sides cannot drift apart.

pub mod adapter;
pub mod consts;
pub mod model;
pub mod wire;

pub use adapter::{Adapter, Discovery, Env};
pub use model::{Agent, UsageRecord};
