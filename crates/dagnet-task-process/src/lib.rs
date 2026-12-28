//! A task process's side of the control API: an ordered outbox of run changes sent in batches, and requests retried through a control server outage for at most the task process's grace period.
#![forbid(unsafe_code)]

pub mod task_process;
