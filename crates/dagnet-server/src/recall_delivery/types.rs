use std::collections::BTreeSet;

use chrono::{DateTime, Utc};

use crate::runs::models::{
    RecallDeliveryInvocation, RecallDeliveryRunCursor, RecallDeliveryRunsPage,
};

/// What a delivery pass needs from its host: the server's listing of a target's finished runs, and the target's store, which alone records what has arrived. Each step that fails gives the reason the pass reports.
pub trait RecallDeliveryHost {
    /// The target's store, open for one pass.
    type Sink;
    /// One page of the finished runs that ended since `since`, oldest run first, after `after` when continuing.
    fn list(
        &self,
        since: DateTime<Utc>,
        after: Option<RecallDeliveryRunCursor>,
    ) -> Result<RecallDeliveryRunsPage, String>;
    /// The target's store, ready to write.
    fn open_sink(&self) -> Result<Self::Sink, String>;
    /// Of the asked invocation IDs, those the store holds whole; the store need look only at invocations that started at or after the asked time.
    fn delivered(
        &self,
        sink: &Self::Sink,
        asked: (&[String], DateTime<Utc>),
    ) -> Result<BTreeSet<String>, String>;
    /// Copy one invocation whole: whether it ended with its own header, `false` when the copy wrote a stand-in for it, or `None` while it waits for one and the next pass copies it.
    fn copy_invocation(
        &self,
        sink: &Self::Sink,
        invocation: &RecallDeliveryInvocation,
    ) -> Result<Option<bool>, String>;
    /// Close the store at the end of the pass.
    fn close_sink(&self, sink: Self::Sink);
}

/// A location that copies its target's finished runs' Recall on a timer: it runs each pass its own way and reports what the pass found.
pub trait RecallDeliveryLocation {
    /// One pass: its report, `None` when the target records no Recall, or why the pass could not run.
    fn pass(
        &mut self,
    ) -> impl std::future::Future<
        Output = Option<Result<crate::recall_delivery::models::RecallDeliveryReport, String>>,
    > + Send;
    /// Send the pass's report to the server as the target's health.
    fn report(
        &mut self,
        report: crate::recall_delivery::models::RecallDeliveryReport,
    ) -> impl std::future::Future<Output = ()> + Send;
    /// Tell whoever watches the location what a pass did.
    fn say(&self, line: &str);
}
