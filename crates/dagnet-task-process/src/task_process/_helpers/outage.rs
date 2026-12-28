//! How a task process says why it gave up a request.

use crate::task_process::main::spoken::spoken;
use crate::task_process::models::Unsent;

impl std::fmt::Display for Unsent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(error) => write!(formatter, "the control server refused it: {error}"),
            Self::Outage { grace, error } => write!(
                formatter,
                "the control server was unreachable for {}, the task process's grace period ({}); the last attempt failed with: {error}",
                spoken(&grace.period),
                grace.variable
            ),
        }
    }
}
