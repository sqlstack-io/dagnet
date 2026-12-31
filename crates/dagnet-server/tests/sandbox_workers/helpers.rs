use crate::sandbox_workers::_helpers::cleanup::{finished_containers, remove_finished};
use crate::sandbox_workers::_helpers::docker::docker_client;
use crate::sandbox_workers::models::Removal;
use futures_util::{StreamExt, TryStreamExt, stream};
use serde_json::{Value, json};
use uuid::Uuid;

/// Run against a disposable Docker or Podman socket and a local image with a shell.
pub(super) async fn remaining(count: usize) -> Result<usize, Box<dyn std::error::Error>> {
    let socket = std::env::var("TEST_CONTAINER_SOCKET")?;
    let image = std::env::var("TEST_CONTAINER_IMAGE")?;
    let client = docker_client(socket.as_ref())?;
    let location = Uuid::new_v4();
    let identity = ("dagnet", "io.dagnet");
    for index in 0..count {
        let run = Uuid::new_v4();
        let claim = Uuid::new_v4();
        let labels = [
            json!({"io.dagnet.claim-id":claim}),
            json!({"io.dagnet.claim-id":claim,"io.dagnet.location-id":location,"io.dagnet.run-id":run}),
        ];
        let labels = &labels[index % labels.len()];
        let body = json!({"Image":image,"Entrypoint":["/bin/sh"],"Cmd":["-c","echo done; exit 7"],"Labels":labels,"HostConfig":{"NetworkMode":"none"}});
        let created: Value = client
            .post(format!(
                "http://localhost/containers/create?name=dagnet-{location}-{run}"
            ))
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let id = created["Id"].as_str().ok_or("missing container ID")?;
        let url = format!("http://localhost/containers/{id}");
        client
            .post(format!("{url}/start"))
            .send()
            .await?
            .error_for_status()?;
        client
            .post(format!("{url}/wait"))
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let recovered = docker_client(socket.as_ref())?;
        let mut poll = tokio::time::interval(std::time::Duration::from_millis(20));
        let mut listings = stream::poll_fn(|cx| poll.poll_tick(cx).map(Some))
            .then(|_| finished_containers(&recovered, identity, location))
            .try_filter(|rows| std::future::ready(!rows.is_empty()))
            .boxed();
        let list = tokio::time::timeout(std::time::Duration::from_secs(5), listings.try_next())
            .await??
            .expect("exited worker");
        assert_eq!(list, [(id.to_owned(), run, claim)]);
        assert!(
            finished_containers(&recovered, identity, Uuid::new_v4())
                .await?
                .is_empty()
        );
        remove_finished(&recovered, id, Removal::Keep, 0).await?;
        remove_finished(&recovered, id, Removal::RemoveAfter(59), 60).await?;
        let inspected: Value = recovered
            .get(format!("{url}/json"))
            .send()
            .await?
            .json()
            .await?;
        assert_eq!(inspected["State"]["ExitCode"], 7);
        let output = recovered
            .get(format!("{url}/logs?stdout=true"))
            .send()
            .await?
            .text()
            .await?;
        assert!(output.contains("done"));
        remove_finished(&recovered, id, Removal::RemoveAfter(60), 60).await?;
        assert!(
            finished_containers(&recovered, identity, location)
                .await?
                .is_empty()
        );
    }
    Ok(finished_containers(&client, identity, location)
        .await?
        .len())
}
