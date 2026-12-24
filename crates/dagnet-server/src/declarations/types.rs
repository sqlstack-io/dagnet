//! What a host adds to the reads of its published jobs, triggers and snapshots.

use std::collections::BTreeMap;
use std::future::Future;

use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

/// The host's published declarations as a person reads them.
pub trait PublishedReadHost {
    /// What a stored job declares a run of it does.
    type Work: Default + PartialEq + DeserializeOwned + Send + Sync;
    /// What a reader is shown of that work.
    type ShownWork: Serialize + Send;
    fn shown_work(work: &Self::Work) -> Self::ShownWork;
    /// A publication's connection settings as people browse them.
    type Connection: Serialize + Send;
    /// The connection settings of the target's newest `$3` publications in `scope` (`$1` location, `$2` target), by snapshot; none for one that published none.
    fn connections(
        transaction: ControlTransaction,
        scope: Vec<Parameter>,
    ) -> impl Future<
        Output = Result<(ControlTransaction, BTreeMap<Uuid, Self::Connection>), ControlError>,
    > + Send;
}
