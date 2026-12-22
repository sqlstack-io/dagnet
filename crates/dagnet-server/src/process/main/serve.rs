//! Stop accepting on shutdown or background role exit, then drain the request writer.
use crate::health::main::drain_server_requests::drain_server_requests;
use axum::Router;
use dagnet_store::store::errors::ControlError;
use tokio::sync::watch;
use tokio::task::JoinSet;

pub async fn serve(
    (listener, application): (tokio::net::TcpListener, Router),
    (ready, shutdown, stop): (
        impl FnOnce() + Send + 'static,
        impl Future<Output = ()> + Send + 'static,
        watch::Sender<bool>,
    ),
    (recording, stop_recording): (
        impl Future<Output = ()> + Send + 'static,
        watch::Sender<bool>,
    ),
    start_roles: impl FnOnce() -> JoinSet<Result<(), ControlError>>,
) -> Result<(), ControlError> {
    let mut writer = tokio::task::JoinSet::new();
    writer.spawn(recording);
    let recording = (writer, stop_recording);
    let mut roles = start_roles();
    let served = crate::process::main::serve_http::serve_http(
        (listener, application),
        (ready, shutdown, stop),
        &mut roles,
    )
    .await;
    drain_server_requests(recording).await;
    served
}
