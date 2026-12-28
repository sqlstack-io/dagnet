//! Retained publication counts and newest versions, default first.
use crate::api::models::DefaultRole;
use crate::snapshots::_helpers::publication_history::{publication_rows, summary};
use crate::snapshots::models::PublicationGroup;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

pub async fn list_publication_groups(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    scope: (Uuid, &str),
    default_role: DefaultRole,
) -> Result<Vec<PublicationGroup>, ControlError> {
    let mut groups: Vec<PublicationGroup> = Vec::new();
    for row in publication_rows(store, person, (scope, None), default_role).await? {
        let name = row["group_name"]
            .as_str()
            .ok_or_else(|| ControlError::Invalid("Invalid snapshot name".into()))?;
        if let Some(group) = groups.last_mut().filter(|group| group.name == name) {
            group.recent.push(summary(row)?);
        } else {
            groups.push(PublicationGroup {
                name: name.into(),
                retained: row["retained"]
                    .as_i64()
                    .ok_or_else(|| ControlError::Invalid("Invalid publication count".into()))?,
                serving_generation: row["serving_generation"].as_i64(),
                recent: vec![summary(row)?],
            });
        }
    }
    Ok(groups)
}
