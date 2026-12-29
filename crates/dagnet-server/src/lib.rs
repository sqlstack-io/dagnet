//! Serve a host's HTTP API and embedded web application.
#![forbid(unsafe_code)]

pub mod access;
pub mod acknowledgements;
pub mod api;
pub mod calendars;
pub mod declarations;
pub mod discovered_sets;
pub mod events;
pub mod evidence;
pub mod groups;
pub mod health;
pub mod launchers;
pub mod platform;
pub mod process;
pub mod run_output;
pub mod runs;
pub mod scheduler;
pub mod sensor_results;
pub mod sensors;
pub mod snapshots;
pub mod worker;

pub mod changes;
pub mod dev_events;
pub mod group_outcomes;
pub mod location_health;
pub mod lost_runs;
pub mod node_states;
pub mod problems;
pub mod recall_delivery;
