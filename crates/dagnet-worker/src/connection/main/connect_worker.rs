//! Authenticate a worker incarnation once and keep every request on that origin.

use crate::connection::models::WorkerConnection;
use dagnet_api::api::errors::ClientError;
use dagnet_api::api::main::{client_response::client_response, connect_client::connect_client};
use dagnet_api::api::models::ClientRelease;
use uuid::Uuid;
pub async fn connect_worker(
    origin: &str,
    token: &str,
    id: Uuid,
) -> Result<WorkerConnection, ClientError> {
    let client = connect_client(
        origin,
        token,
        ClientRelease {
            header: "x-dagnet-version",
            version: Some(env!("CARGO_PKG_VERSION")),
        },
    )?;
    if token.trim().is_empty()
        || (client.base_url.scheme() != crate::connection::constants::HTTPS
            && !matches!(client.base_url.host_str(), Some("127.0.0.1" | "[::1]")))
    {
        return Err(ClientError::Configuration(
            "provide a worker token and use HTTPS or a loopback tunnel",
        ));
    }
    let connection = WorkerConnection { client, id };
    let endpoint = connection.endpoint("protocol")?;
    let version: u32 = client_response(connection.client.client.get(endpoint)).await?;
    if version != 1 {
        return Err(ClientError::Configuration(
            "worker needs protocol v1; install a matching Dagnet version",
        ));
    }
    Ok(connection)
}
