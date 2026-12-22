use crate::declarations::models::TriggerDefinition;
use crate::scheduler::models::TriggerStatus;
use chrono::{DateTime, TimeDelta, Utc};
use dagnet_control::scheduler::main::next_schedule_time::next_schedule_time;
use dagnet_store::store::errors::ControlError;
pub fn trigger_timing(
    definition: &TriggerDefinition,
    started_at: DateTime<Utc>,
    last_tick_for: Option<DateTime<Utc>>,
    status_override: Option<TriggerStatus>,
) -> Result<(TriggerStatus, Option<DateTime<Utc>>), ControlError> {
    let status = status_override.unwrap_or(definition.default_status);
    let after = last_tick_for.unwrap_or(
        started_at
            .checked_sub_signed(TimeDelta::microseconds(1))
            .ok_or_else(|| ControlError::Invalid("trigger start is out of range".into()))?,
    );
    let next = if status == TriggerStatus::Running {
        next_schedule_time(&definition.schedule, after)?
    } else {
        None
    };
    Ok((status, next))
}
