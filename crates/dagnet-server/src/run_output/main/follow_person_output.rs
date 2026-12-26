//! A run page's follow read of a run's output: its index and a page of its lines, each authorized and audited as its own read is.

use crate::run_output::main::read_person_output_index::read_person_output_index;
use crate::run_output::main::read_person_output_page::read_person_output_page;
use crate::run_output::models::{FollowedOutput, OutputPageQuery, OutputStore};
use crate::run_output::types::{OutputAccess, PersonRunRead};
use dagnet_api::api::errors::ApiError;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

/// The run's output as asked: from line `from`, or its last lines; `None` when the run is not in this location and target. A failure to read it is the output's alone: it comes back as `Failed`, logged with request `request`, so the read's other parts still show; only the control database being unavailable fails the whole read, so the server's health records it.
pub async fn follow_person_output<A: OutputAccess>(
    store: &ControlStore,
    (output, request): (Option<&OutputStore>, Uuid),
    read: PersonRunRead<'_>,
    (asked, from, limit): (bool, Option<i64>, Option<u32>),
) -> Result<Option<FollowedOutput>, ControlError>
where
    crate::api::models::DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let output = match (asked, output) {
        (false, _) => return Ok(Some(FollowedOutput::NotAsked)),
        (true, None) => return Ok(Some(FollowedOutput::NotKept)),
        (true, Some(output)) => output,
    };
    let page = OutputPageQuery {
        from,
        tail: from.is_none(),
        limit,
        ..OutputPageQuery::default()
    };
    let read_output = async {
        let Some(index) = read_person_output_index::<A>(store, read, None).await? else {
            return Ok(None);
        };
        Ok(read_person_output_page::<A>(store, output, read, &page)
            .await?
            .map(|page| FollowedOutput::Read { index, page }))
    };
    match read_output.await {
        Err(ControlError::Denied { .. }) => Ok(Some(FollowedOutput::Refused)),
        Err(error) if ApiError::from(&error).cause.is_none() => {
            let (_, (_, _, run_id), _) = read;
            eprintln!(
                "Follow of run {run_id} (request {request}) came without its output: {error}"
            );
            Ok(Some(FollowedOutput::Failed {
                reason: ApiError::from(&error).message,
            }))
        }
        result => result,
    }
}
