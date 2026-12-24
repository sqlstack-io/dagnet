//! Each server keeps every watched target's node list and node states in memory, derived from the control store through its host.

pub(crate) mod _helpers;
pub mod constants;
pub mod main;
pub mod models;
pub mod types;

#[cfg(any(test, feature = "test-support"))]
#[path = "../../tests/node_states/helpers.rs"]
pub mod testing;

#[cfg(test)]
mod tests;
