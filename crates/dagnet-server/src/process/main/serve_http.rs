//! Stop accepting on shutdown or background role exit, with or without a host request writer.
use axum::Router;
use dagnet_store::store::errors::ControlError;
use tokio::sync::watch;
use tokio::task::JoinSet;

pub async fn serve_http(
    (listener, application): (tokio::net::TcpListener, Router),
    (ready, shutdown, stop): (
        impl FnOnce() + Send + 'static,
        impl Future<Output = ()> + Send + 'static,
        watch::Sender<bool>,
    ),
    roles: &mut JoinSet<Result<(), ControlError>>,
) -> Result<(), ControlError> {
    let server = axum::serve(
        listener,
        application.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown.await;
        stop.send_replace(true);
    });
    ready();
    tokio::select! {
        result = async { server.await } => { result?; Ok(()) },
        Some(ended) = roles.join_next() => ended?,
    }
}
