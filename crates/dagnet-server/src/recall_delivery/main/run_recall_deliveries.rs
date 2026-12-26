//! A location's delivery passes on a timer.

use std::time::Duration;

use tokio::time::MissedTickBehavior;

use crate::recall_delivery::_helpers::report::announcement;
use crate::recall_delivery::constants::{RECALL_DELIVERY_FIRST_PASS, RECALL_DELIVERY_INTERVAL};
use crate::recall_delivery::models::RecallDeliveryReport;
use crate::recall_delivery::types::RecallDeliveryLocation;

/// A pass soon after start, then one per interval, or every `seconds` when set; each pass's finding is reported as the target's health, a pass that could not run reports why, and a pass that copied or failed says so.
pub async fn run_recall_deliveries<L: RecallDeliveryLocation>(
    location: &mut L,
    seconds: Option<u64>,
) {
    let (first, every) = seconds.map_or(
        (RECALL_DELIVERY_FIRST_PASS, RECALL_DELIVERY_INTERVAL),
        |seconds| (Duration::from_secs(seconds), Duration::from_secs(seconds)),
    );
    let mut clock = tokio::time::interval_at(tokio::time::Instant::now() + first, every);
    clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        clock.tick().await;
        let report = match location.pass().await {
            Some(Ok(report)) => report,
            Some(Err(reason)) => RecallDeliveryReport {
                error: Some(reason),
                ..RecallDeliveryReport::default()
            },
            None => continue,
        };
        if let Some(line) = announcement(&report) {
            location.say(&line);
        }
        location.report(report).await;
    }
}
