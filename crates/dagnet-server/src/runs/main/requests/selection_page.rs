use crate::runs::constants::{SELECTION_PAGE_DEFAULT, SELECTION_PAGE_MAX};
use crate::runs::models::{SelectionEvaluation, SelectionQuery};
use crate::runs::types::SelectionHost;
use dagnet_store::store::errors::ControlError;
use uuid::Uuid;
pub(crate) fn selection_page<H: SelectionHost>(
    snapshot_id: Option<Uuid>,
    keys: crate::runs::types::Evaluated,
    query: &SelectionQuery,
) -> Result<SelectionEvaluation, ControlError> {
    let keys = match keys {
        Ok(keys) => keys,
        Err(problem) => {
            return Ok(SelectionEvaluation {
                snapshot_id,
                count: 0,
                audits: 0,
                keys: Vec::new(),
                next_offset: None,
                error: Some(*problem),
            });
        }
    };
    let offset = query.offset.unwrap_or(0);
    let limit = query
        .limit
        .unwrap_or(SELECTION_PAGE_DEFAULT)
        .clamp(1, SELECTION_PAGE_MAX);
    let end = offset.saturating_add(limit);
    Ok(SelectionEvaluation {
        snapshot_id,
        count: keys.len() as u64,
        audits: H::AUDIT_KEY_PREFIX.map_or(0, |prefix| {
            keys.iter().filter(|key| key.starts_with(prefix)).count() as u64
        }),
        next_offset: ((end as usize) < keys.len()).then_some(end),
        keys: keys
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect(),
        error: None,
    })
}
