//! Serve the latest committed snapshot on an ephemeral loopback port.

use std::error::Error;
use std::io::Write;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use dagnet_api::api::main::resource_routes::resource_routes;
use dagnet_api::api::models::ResourcePrincipal;
use dagnet_store::store::main::read_records::read_records;
use dagnet_store::store::models::ControlStore;
use serde_json::Value;
use tokio::net::TcpListener;

use crate::smoke::main::_publish::publish;

#[tokio::main(flavor = "current_thread")]
pub(super) async fn dev(plan: Value) -> Result<(), Box<dyn Error>> {
    let store = publish(plan).await?;
    let mut router = Router::new()
        .route("/api/snapshot", get(snapshot))
        .with_state(store.clone());
    if let Ok(config) = std::env::var("DGN_SMOKE_PRINCIPALS") {
        let principals: std::collections::BTreeMap<String, ResourcePrincipal> =
            serde_json::from_str(&config)?;
        router = router.merge(
            resource_routes(&store)
                .await?
                .layer(axum::middleware::from_fn(
                    move |mut request: axum::extract::Request, next: axum::middleware::Next| {
                        let principal = request
                            .headers()
                            .get(axum::http::header::AUTHORIZATION)
                            .and_then(|v| match v.to_str() {
                                Ok(text) => text.strip_prefix("Bearer "),
                                Err(_) => None,
                            })
                            .and_then(|v| principals.get(v))
                            .cloned();
                        async move {
                            if let Some(identity) = principal {
                                request.extensions_mut().insert(identity);
                            }
                            next.run(request).await
                        }
                    },
                )),
        );
    }
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    writeln!(
        std::io::stdout().lock(),
        "http://{}",
        listener.local_addr()?
    )?;
    axum::serve(listener, router).await?;
    Ok(())
}

async fn snapshot(State(store): State<ControlStore>) -> Result<Json<Value>, StatusCode> {
    let mut rows: Vec<Value> = read_records(
        &store,
        "SELECT snapshot FROM {prefix}snapshots ORDER BY id DESC LIMIT 1",
        vec![],
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut row = rows.pop().ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(row["snapshot"].take()))
}
