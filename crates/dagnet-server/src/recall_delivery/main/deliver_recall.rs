//! One pass of copying a target's finished runs' Recall into its own store.

use std::time::Instant;

use chrono::{DateTime, Utc};

use crate::recall_delivery::_helpers::copy::deliver_listed;
use crate::recall_delivery::_helpers::report::report;
use crate::recall_delivery::models::RecallDeliveryReport;
use crate::recall_delivery::types::RecallDeliveryHost;

/// List what the server holds since `since` in its rolling windows a page at a time, oldest run first, and for each page ask the store which invocations it holds, then copy the rest. Copying stops at `deadline` and the next pass continues; counting what the store lacks covers every page the pass read, and one that fails counts only the pages before it, which still name its oldest missing run.
pub fn deliver_recall<H: RecallDeliveryHost>(
    host: &H,
    since: DateTime<Utc>,
    deadline: Instant,
) -> RecallDeliveryReport {
    let (tally, error) = deliver_listed(host, since, deadline);
    report(tally, error.as_deref())
}
