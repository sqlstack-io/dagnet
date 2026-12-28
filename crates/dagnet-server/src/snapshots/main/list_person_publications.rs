//! Reserve the first unfiltered row for the served snapshot even after many named uploads.
use crate::api::models::DefaultRole;
use crate::snapshots::_helpers::publication_history::{publication_rows, summary};
use crate::snapshots::models::{PublicationQuery, PublicationSummary};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

pub async fn list_person_publications(
    store: &ControlStore,
    person: (&AuditContext, Uuid),
    (scope, page): ((Uuid, &str), PublicationQuery),
    default_role: DefaultRole,
) -> Result<Vec<PublicationSummary>, ControlError> {
    publication_rows(store, person, (scope, Some(page)), default_role)
        .await?
        .into_iter()
        .map(summary)
        .collect()
}
