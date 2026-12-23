//! A run page's follow read of a run's output: its index and a page of its lines, each authorized and audited as its own read is.

use crate::run_output::main::read_person_output_index::read_person_output_index;
use crate::run_output::main::read_person_output_page::read_person_output_page;
use crate::run_output::models::{FollowedOutput, OutputPageQuery, OutputStore};
use crate::run_output::types::{OutputAccess, PersonRunRead};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;

/// The run's output as asked: from line `from`, or its last lines; `None` when the run is not in this location and target.
pub async fn follow_person_output<A: OutputAccess>(
    store: &ControlStore,
    output: Option<&OutputStore>,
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
    let index = match read_person_output_index::<A>(store, read, None).await {
        Err(ControlError::Denied { .. }) => return Ok(Some(FollowedOutput::Refused)),
        index => index?,
    };
    let Some(index) = index else {
        return Ok(None);
    };
    let page = OutputPageQuery {
        from,
        tail: from.is_none(),
        limit,
        ..OutputPageQuery::default()
    };
    Ok(read_person_output_page::<A>(store, output, read, &page)
        .await?
        .map(|page| FollowedOutput::Read { index, page }))
}
