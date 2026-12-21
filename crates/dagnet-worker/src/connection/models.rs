//! Authenticate a worker incarnation once and keep every request on that origin.

use dagnet_api::api::errors::ClientError;
use dagnet_api::api::main::{client_refusal::client_refusal, client_response::client_response};
use dagnet_api::api::models::ControlClient;
use dagnet_control::resources::models::{ClaimedTask, Completion, Heartbeat};
use reqwest::{RequestBuilder, Url};
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug)]
pub struct WorkerConnection {
    pub(super) client: ControlClient,
    pub(super) id: Uuid,
}

impl WorkerConnection {
    pub async fn heartbeat(&self, report: &Heartbeat) -> Result<(), ClientError> {
        Self::send(self.post("heartbeat")?.json(report)).await
    }

    pub async fn claim(&self) -> Result<Option<ClaimedTask>, ClientError> {
        client_response(self.post("claim")?).await
    }

    pub async fn finish(&self, result: &Completion) -> Result<(), ClientError> {
        Self::send(self.post("finish")?.json(result)).await
    }

    pub async fn deregister(&self) -> Result<(), ClientError> {
        Self::send(self.post("deregister")?).await
    }

    pub(super) fn endpoint(&self, action: &str) -> Result<Url, ClientError> {
        self.client
            .endpoint(&["api", "v1", "workers", &self.id.to_string(), action])
    }

    fn post(&self, action: &str) -> Result<RequestBuilder, ClientError> {
        Ok(self
            .client
            .client
            .post(self.endpoint(action)?)
            .timeout(Duration::from_secs(5)))
    }

    async fn send(request: RequestBuilder) -> Result<(), ClientError> {
        let response = request.send().await.map_err(reqwest::Error::without_url)?;
        if !response.status().is_success() {
            return Err(client_refusal(response).await);
        }
        Ok(())
    }
}
