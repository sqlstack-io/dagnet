//! Bound task process requests have deadlines and must never follow credential-bearing redirects.

use dagnet_api::api::models::ClientRelease;
use uuid::Uuid;

use crate::task_process::models::TaskProcessConnection;
use dagnet_api::api::errors::ClientError;
use dagnet_api::api::main::connect_client::connect_client;

/// Connect to an API origin or path prefix using the sandbox worker's run-scoped bearer.
pub fn connect_task_process(
    release: ClientRelease,
    server_url: &str,
    bearer: &str,
    (run_id, claim_id): (Uuid, Uuid),
) -> Result<TaskProcessConnection, ClientError> {
    let connection = connect_client(server_url, bearer, release)?;
    let run_url = connection.endpoint(&["api", "runs", &run_id.to_string(), ""])?;
    Ok(TaskProcessConnection {
        connection,
        run_url,
        run_id,
        claim_id,
    })
}
