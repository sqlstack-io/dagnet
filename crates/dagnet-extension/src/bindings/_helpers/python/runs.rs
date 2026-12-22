//! Preserve the server's complete records in JSON while projecting the fields used by text views.
use chrono::{DateTime, Utc};
use dagnet_api::api::models::ClientRelease;
use dagnet_commands::argv::main::text::text;
use dagnet_commands::argv::models::Namespace;
use dagnet_commands::location::main::run_republish::run_republish;
use dagnet_commands::person_login::main::run_reads_invocation::run_reads_invocation;
use dagnet_commands::person_login::models::LoginHost;
use dagnet_commands::person_login::types::RunViews;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::runs::types::FamilyMember;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

const GROUP: &str = "job_group";
const ADHOC: &str = "adhoc";
const FAILED: &str = "failed";

#[derive(Debug, Deserialize, Serialize)]
struct Run {
    run_id: Uuid,
    kind: String,
    status: RunStatus,
    job_key: Option<String>,
    queued_at: DateTime<Utc>,
    started_at: Option<DateTime<Utc>>,
    ended_at: Option<DateTime<Utc>>,
    status_reason: Option<String>,
    last_event_storage_id: i64,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

impl FamilyMember for Run {
    fn run_id(&self) -> Uuid {
        self.run_id
    }
    fn version(&self) -> i64 {
        self.last_event_storage_id
    }
    fn status(&self) -> RunStatus {
        self.status
    }
    fn is_group(&self) -> bool {
        self.kind == GROUP
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct Node {
    node_key: String,
    status: String,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Failure {
    node_key: String,
    message: Option<String>,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Root {
    job_key: String,
    node_key: Option<String>,
    blocked_node_count: i64,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

struct Views;
impl RunViews for Views {
    type Run = Run;
    type Node = Node;
    type Failure = Failure;
    type Root = Root;
    fn queued_at(run: &Run) -> DateTime<Utc> {
        run.queued_at
    }
    fn started_at(run: &Run) -> Option<DateTime<Utc>> {
        run.started_at
    }
    fn ended_at(run: &Run) -> Option<DateTime<Utc>> {
        run.ended_at
    }
    fn status_reason(run: &Run) -> Option<&str> {
        run.status_reason.as_deref()
    }
    fn job(run: &Run) -> Option<&str> {
        run.job_key.as_deref()
    }
    fn is_adhoc(run: &Run) -> bool {
        run.kind == ADHOC
    }
    fn failed_key(node: &Node) -> Option<&str> {
        (node.status == FAILED).then_some(&node.node_key)
    }
    fn root(failure: &Root) -> (&str, Option<&str>, i64) {
        (
            &failure.job_key,
            failure.node_key.as_deref(),
            failure.blocked_node_count,
        )
    }
    fn error(failure: &Failure) -> (&str, Option<&str>) {
        (&failure.node_key, failure.message.as_deref())
    }
}

fn release() -> ClientRelease {
    ClientRelease {
        header: "x-dagnet-version",
        version: Some(env!("CARGO_PKG_VERSION")),
    }
}

pub(super) fn read(host: LoginHost, args: &Namespace) -> Option<i32> {
    if text(args, "location_command").as_deref() == Some("republish") {
        return Some(run_republish((host, release), args));
    }
    run_reads_invocation::<Views>((host, release()), args)
}
