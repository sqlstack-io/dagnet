use crate::api::models::{PublicationSettings, PublicationStore};
use crate::api::types::PublicationTargets;
use crate::run_output::main::open_output_store::open_output_store;
use dagnet_store::store::errors::ControlError;
use std::collections::BTreeMap;

/// Each configured target's artifact store, opened.
pub fn publication_targets(
    targets: BTreeMap<String, PublicationSettings>,
) -> Result<PublicationTargets, ControlError> {
    let mut opened: BTreeMap<String, PublicationStore> = BTreeMap::new();
    for (name, settings) in targets {
        opened.insert(
            name,
            PublicationStore {
                objects: open_output_store(settings.artifact_store, None)?,
                allow_named_snapshots: settings.allow_named_snapshots,
            },
        );
    }
    Ok(opened.into())
}
