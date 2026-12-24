//! A large asset project republished through the publication routes while people read its node states and a load balancer polls `/livez`.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use chrono::Utc;
use dagnet_auth::access::main::people::bootstrap_user::bootstrap_user;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_auth::credentials::{main::tokens::issue_token::issue_token, models::CredentialScope};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_server::access::models::Action;
use dagnet_server::api::constants::{CHANGE_PROBE_DEADLINE, CHANGE_PROBE_INTERVAL};
use dagnet_server::api::main::transport::health_routes::health_routes;
use dagnet_server::api::main::transport::publication_routes::publication_routes;
use dagnet_server::api::models::{
    ChangeMessage, DefaultRole, MachineRelease, PublicationGrant, PublicationStore,
};
use dagnet_server::changes::main::resolve_changes::resolve_changes;
use dagnet_server::changes::types::ChangeMessage as ServerChange;
use dagnet_server::node_states::main::list_person_catalog_nodes::list_person_catalog_nodes;
use dagnet_server::node_states::main::read_person_node_states::read_person_node_states;
use dagnet_server::node_states::main::start_node_states::start_node_states;
use dagnet_server::node_states::models::NodeStateCache;
use dagnet_server::node_states::testing::take_bodies;
use dagnet_server::run_output::main::open_output_store::open_output_store;
use dagnet_server::scheduler::models::AssetRunHost;
use dagnet_store::store::main::open_store_with::open_store_with;
use dagnet_store::store::main::relay_changes::relay_changes;
use dagnet_store::store::main::subscribe_changes::subscribe_changes;
use dagnet_store::store::models::{ControlStore, StoreHost};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use crate::location_helpers::create_location;
use crate::proxy::helpers::owner;
use crate::proxy::test_types::RepublishLoad;
use crate::store_helpers::{HOST, close_test_store, migrate_store, open_test_store};
use crate::store_test_types::Backend;

/// People reading the node states while the republish lands.
const READERS: usize = 4;
/// The server runtime's worker threads.
const SERVER_THREADS: usize = 4;
/// How often the sampler looks for sessions idle in a transaction, and `/livez` is polled.
const SAMPLE_EVERY: Duration = Duration::from_millis(50);
/// How long readers may take to see the new snapshot.
const CATCH_UP_WITHIN: Duration = Duration::from_secs(120);
/// Set in the child process that measures, so no other test adds to the process-wide body counts.
const CHILD_VARIABLE: &str = "DAGNET_TEST_REPUBLISH_LOAD_CHILD";
/// Marks the measurement the child prints.
const MEASURED: &str = "republish load: ";

/// The republish measured in a child process running only `test`, on a runtime with worker threads of its own as a server has, so one request's work never stalls another's open transaction; `None` without PostgreSQL.
pub(crate) fn measured_in_own_process(test: &str, nodes: usize) -> Option<RepublishLoad> {
    let None = std::env::var_os(CHILD_VARIABLE) else {
        let measured = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(SERVER_THREADS)
            .enable_all()
            .build()
            .expect("server runtime")
            .block_on(Box::pin(republish_under_load(nodes)))?;
        println!(
            "{MEASURED}{}",
            serde_json::to_string(&measured).expect("JSON")
        );
        return Some(measured);
    };
    std::env::var_os("DAGNET_TEST_CONTROL_POSTGRES_URL")?;
    let name = test.split_once("::").map_or(test, |(_, path)| path);
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([name, "--exact", "--nocapture", "--test-threads", "1"])
        .env(CHILD_VARIABLE, "1")
        .output()
        .expect("run the measurement alone");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the measurement failed: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(
        stdout
            .lines()
            .find_map(|line| line.split_once(MEASURED))
            .map(|(_, measured)| serde_json::from_str(measured).expect("measurement"))
            .expect("the child reports its measurement"),
    )
}

/// Publish `nodes` assets, read their node states, then republish every definition changed while people keep reading and `/livez` keeps answering.
async fn republish_under_load(nodes: usize) -> Option<RepublishLoad> {
    let fixture = open_test_store(Backend::Postgres).await?;
    migrate_store(&fixture.store).await.expect("migrate");
    let store = open_store_with(
        &fixture.address,
        StoreHost {
            resolve: resolve_changes,
            ..HOST
        },
    )
    .await
    .expect("store with the server's change feed");
    let context = AuditContext {
        actor: "orders-admin".into(),
        granting_role: "admin".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let administrator = bootstrap_user(&store, &context, "orders-admin")
        .await
        .expect("administrator");
    let location_id = create_location(&store, "orders", "orders-admin")
        .await
        .expect("location");
    let publish = publisher(&store, location_id).await;
    let first = publish(asset_graph(nodes, 1)).await;
    let (changes, listener) = subscribe_changes::<ServerChange>(&store)
        .await
        .expect("change feed");
    let (cache, refreshing) = start_node_states::<AssetRunHost>(&store, &changes);
    let relay = tokio::spawn(relay_changes(
        store.clone(),
        (listener, changes.clone()),
        (
            (CHANGE_PROBE_INTERVAL, CHANGE_PROBE_DEADLINE),
            ChangeMessage::Resync,
        ),
    ));
    let refresh = tokio::spawn(refreshing);
    let person = (context.clone(), administrator, location_id);
    assert_eq!(
        read(&cache, &person).await,
        Some(first),
        "first snapshot read"
    );
    let _ = take_bodies();
    let livez = serve_livez().await;
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = std::thread::spawn({
        let (stop, database) = (
            stop.clone(),
            fixture.postgres.as_ref().expect("PostgreSQL").1.clone(),
        );
        move || sample_idle_transactions(&database, &stop)
    });
    let poller = tokio::spawn(poll_livez(livez, stop.clone()));
    let readers: Vec<_> = (0..READERS)
        .map(|_| {
            let (cache, person) = (cache.clone(), person.clone());
            tokio::spawn(async move { catch_up(&cache, &person).await })
        })
        .collect();
    let second = publish(asset_graph(nodes, 2)).await;
    let mut caught_up = true;
    for reader in readers {
        caught_up &= reader.await.expect("reader") == Some(second);
    }
    stop.store(true, Ordering::SeqCst);
    let (livez_answers, slowest_livez_ms) = poller.await.expect("livez poller");
    let (idle_samples, longest_idle_in_transaction_ms) = sampler.join().expect("sampler");
    let bodies = take_bodies();
    relay.abort();
    refresh.abort();
    drop(cache);
    drop(store);
    close_test_store(fixture).await;
    Some(RepublishLoad {
        caught_up,
        livez_answers,
        slowest_livez_ms,
        bodies,
        idle_samples,
        longest_idle_in_transaction_ms,
    })
}

/// A compiled asset graph of `nodes` assets in a chain whose descriptions are hash text, which compresses about as poorly as real documentation; `version` changes every one.
fn asset_graph(nodes: usize, version: u32) -> Value {
    let ids: Vec<String> = (0..nodes)
        .map(|index| format!("asset:orders_{index:04}"))
        .collect();
    let text = |id: &str| -> String {
        (0..54)
            .map(|piece| sha256_hex(format!("{version}/{id}/{piece}").as_bytes()))
            .collect()
    };
    json!({"Ok":{
        "nodes": ids.iter().map(|id| json!({"id": id, "kind": "asset", "description": text(id)})).collect::<Vec<_>>(),
        "edges": ids.windows(2).map(|pair| json!({"from_id": pair[0], "to_id": pair[1]})).collect::<Vec<_>>(),
        "jobs": {"orders_job": {"description": "Build orders", "selection": ["asset:orders_0000"]}},
    }})
}

/// Publish a compiled graph as the location's default snapshot through the publication routes, returning the snapshot's ID.
async fn publisher(store: &ControlStore, location_id: Uuid) -> impl AsyncFn(Value) -> Uuid + use<> {
    let token = issue_token(
        store,
        &owner(),
        CredentialScope::Location { location_id },
        Utc::now() + chrono::Duration::hours(1),
    )
    .await
    .expect("token");
    let root = tempfile::tempdir().expect("artifacts");
    let objects =
        open_output_store(format!("file://{}", root.path().display()), None).expect("objects");
    let release = MachineRelease {
        product: "DagNet",
        header: "x-dagnet-version",
        version: || Some("test"),
    };
    let targets = [(
        "dev".into(),
        PublicationStore {
            objects,
            allow_named_snapshots: false,
        },
    )];
    let routes =
        publication_routes(store, release, Arc::new(targets.into())).with_state(store.clone());
    let grant = PublicationGrant {
        location_id,
        target: "dev".into(),
        scheduled: true,
    };
    let submit = format!("/api/v1/locations/{location_id}/targets/dev/snapshots/default/requests");
    let digest = sha256_hex(b"orders");
    let send = {
        let routes = routes.clone();
        async move |request: Request<Body>| {
            let response = routes.clone().oneshot(request).await.expect("route");
            let status = response.status().as_u16();
            let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&bytes).expect("JSON reply"),
            )
        }
    };
    let uploaded = send(
        Request::put(format!(
            "/api/v1/locations/{location_id}/targets/dev/snapshots/default/bundles/{digest}/6"
        ))
        .extension(grant.clone())
        .body(Body::from("orders"))
        .expect("request"),
    )
    .await;
    assert_eq!(uploaded, (200, json!(true)), "bundle upload");
    let source = json!({"code_hash":digest,"env_hash":"b".repeat(64),"size":6,"uri":"file:///ignored","dirty":false});
    async move |graph: Value| {
        let _keep = &root;
        let (status, id) = send(
            Request::post(&submit)
                .header("content-type", "application/json")
                .extension(grant.clone())
                .body(Body::from(source.to_string()))
                .expect("request"),
        )
        .await;
        assert_eq!(status, 200, "publication request: {id}");
        let id: Uuid = serde_json::from_value(id).expect("request ID");
        let (status, generation) = send(
            Request::post(format!("{submit}/{id}"))
                .header("authorization", format!("Bearer {}", token.bearer))
                .header("x-dagnet-version", "test")
                .header("content-type", "application/json")
                .body(Body::from(graph.to_string()))
                .expect("request"),
        )
        .await;
        assert!(
            status == 200 && generation.is_i64(),
            "publication: {status} {generation}"
        );
        id
    }
}

/// The snapshot a person's node list and states read come from.
async fn read(
    cache: &NodeStateCache<AssetRunHost>,
    (context, principal, location_id): &(AuditContext, Uuid, Uuid),
) -> Option<Uuid> {
    let credentials = (context, *principal);
    let scope = (*location_id, "dev");
    let nodes = list_person_catalog_nodes::<Action, AssetRunHost>(
        cache,
        credentials,
        scope,
        DefaultRole::None,
    )
    .await
    .expect("node list");
    read_person_node_states::<Action, AssetRunHost>(cache, credentials, scope, DefaultRole::None)
        .await
        .expect("node states");
    nodes.etag.map(|etag| {
        etag.trim_matches('"')
            .parse()
            .expect("snapshot ID in the tag")
    })
}

/// Keep reading every 20 ms, as a person watching, until the reads come from a snapshot other than the one they start on, or give up.
async fn catch_up(
    cache: &NodeStateCache<AssetRunHost>,
    person: &(AuditContext, Uuid, Uuid),
) -> Option<Uuid> {
    let started = read(cache, person).await;
    let deadline = Instant::now() + CATCH_UP_WITHIN;
    for _ in 0_u64.. {
        let true = Instant::now() < deadline else {
            break;
        };
        let now = read(cache, person).await;
        let true = now == started else {
            return now;
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

/// `/livez` served on a socket of its own, as the server serves it.
async fn serve_livez() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("livez socket");
    let address = listener.local_addr().expect("livez address");
    tokio::spawn(async move { axum::serve(listener, health_routes::<()>()).await });
    address
}

/// Whether one `GET /livez` on a fresh connection answered 200 within 10 s.
async fn livez_answers(address: std::net::SocketAddr) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let ask = async {
        let mut stream = tokio::net::TcpStream::connect(address).await.ok()?;
        stream
            .write_all(b"GET /livez HTTP/1.1\r\nHost: livez\r\nConnection: close\r\n\r\n")
            .await
            .ok()?;
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).await.ok()?;
        Some(reply.starts_with(b"HTTP/1.1 200"))
    };
    tokio::time::timeout(Duration::from_secs(10), ask)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// `/livez` answers and the slowest answer in milliseconds, polled every `SAMPLE_EVERY` until `stop`; an unanswered poll counts as slower than any limit.
async fn poll_livez(address: std::net::SocketAddr, stop: Arc<AtomicBool>) -> (usize, u64) {
    let (mut answers, mut slowest) = (0, 0);
    for _ in 0_u64.. {
        let false = stop.load(Ordering::SeqCst) else {
            break;
        };
        let asked = Instant::now();
        let answered = livez_answers(address).await;
        let took = u64::try_from(asked.elapsed().as_millis()).unwrap_or(u64::MAX);
        answers += usize::from(answered);
        slowest = slowest.max([u64::MAX, took][usize::from(answered)]);
        tokio::time::sleep(SAMPLE_EVERY).await;
    }
    (answers, slowest)
}

/// Sample `database`'s sessions idle in a transaction every `SAMPLE_EVERY` until `stop`, on a thread and runtime of its own: the most samples that saw one session idle between the same two statements, and that gap's longest in milliseconds. A server that blocks its own runtime can't stop the sampler, so a stuck transaction keeps being counted, while a paused test process or database server pauses the sampler too and adds at most a sample or two.
fn sample_idle_transactions(database: &str, stop: &AtomicBool) -> (usize, u64) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("sampler runtime")
        .block_on(async {
            let url = std::env::var("DAGNET_TEST_CONTROL_POSTGRES_URL").expect("PostgreSQL URL");
            let pool = sqlx_postgres::PgPoolOptions::new()
                .max_connections(1)
                .connect(&url)
                .await
                .expect("sampler connection");
            let mut seen: HashMap<(i32, String), usize> = HashMap::new();
            let (mut samples, mut longest) = (0_usize, 0_f64);
            let mut tick = tokio::time::interval(SAMPLE_EVERY);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            for _ in 0_u64.. {
                tick.tick().await;
                let false = stop.load(Ordering::SeqCst) else {
                    break;
                };
                let idle: Vec<(i32, String, f64)> = sqlx_core::query_as::query_as(
                    "SELECT pid, state_change::text, \
                     (EXTRACT(EPOCH FROM (clock_timestamp() - state_change)) * 1000)::float8 \
                     FROM pg_stat_activity WHERE datname = $1 AND state = 'idle in transaction'",
                )
                .bind(database)
                .fetch_all(&pool)
                .await
                .expect("sample sessions");
                seen = idle
                    .into_iter()
                    .map(|(pid, since, idle_ms)| {
                        let count = seen.get(&(pid, since.clone())).copied().unwrap_or(0) + 1;
                        (samples, longest) = std::cmp::max_by(
                            (samples, longest),
                            (count, idle_ms),
                            |(a, a_ms), (b, b_ms)| a.cmp(b).then(a_ms.total_cmp(b_ms)),
                        );
                        ((pid, since), count)
                    })
                    .collect();
            }
            pool.close().await;
            (samples, longest as u64)
        })
}
