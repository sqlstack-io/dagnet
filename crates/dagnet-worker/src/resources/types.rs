//! Only the launcher needs a process handle; the control plane sees units and grants.

use std::io;

use crate::resources::models::BoundEnvironment;
use dagnet_control::resources::models::{ClaimedTask, Grant, ResourceUnit};

pub trait ResourceProbe {
    fn probe(&self) -> io::Result<Vec<ResourceUnit>>;
}

pub trait LeaseBinder {
    fn bind(&self, grants: &[Grant]) -> io::Result<BoundEnvironment>;
}

pub trait TaskLauncher {
    type TaskHandle;
    fn launch(
        &self,
        task: &ClaimedTask,
        environment: BoundEnvironment,
    ) -> io::Result<Self::TaskHandle>;
}
