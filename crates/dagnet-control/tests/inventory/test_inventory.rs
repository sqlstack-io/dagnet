use chrono::{TimeDelta, Utc};
use uuid::Uuid;

use crate::store_helpers::{
    close_store, close_test_store, migrate_store, open_store, open_test_store, run,
};
use crate::store_test_types::Backend;
use crate::test_types::{PlacementTestCase, SessionTestCase};
use dagnet_control::inventory::main::{
    advertise::advertise, capacity::capacity, retire_session::retire_session,
    unplaceable::unplaceable, withdraw::withdraw, worker_readings::worker_readings,
};
use dagnet_control::inventory::models::{Reading, Unit};
use dagnet_store::store::main::write::write;
use dagnet_store::store::testing::{set_database_clock, with_database_clock};
use serde_json::json;

#[test]
fn given_busy_devices_when_planning_then_only_single_host_total_capacity_counts() {
    let host = Uuid::now_v7();
    let board = Reading {
        host_id: host,
        last_seen_at: Utc::now(),
        enforcement: "admission".into(),
        unit: Unit {
            unit_id: "gpu-1".into(),
            kind: "gpu".into(),
            capacity_microunits: 1_000_000,
            divisible: false,
            memory_bytes: 8 << 30,
            live_free_bytes: Some(0),
            attributes: [("model".into(), "large".into())].into(),
        },
    };
    let cpu = Reading {
        host_id: Uuid::now_v7(),
        last_seen_at: board.last_seen_at,
        enforcement: board.enforcement.clone(),
        unit: Unit {
            unit_id: "cpu".into(),
            kind: "cpu".into(),
            ..board.unit.clone()
        },
    };
    let requests = [
        (
            "busy".into(),
            json!({"gpu":1,"gpu_memory":"8Gi","selector":{"gpu.model":["large"]}}),
        ),
        ("fraction".into(), json!({"gpu":0.01,"gpu_memory":"1024Ki"})),
        ("memory".into(), json!({"memory":"8192Mi"})),
        (
            "model".into(),
            json!({"gpu":1,"selector":{"gpu.model":["small"]}}),
        ),
        ("oversize".into(), json!({"gpu":1,"gpu_memory":"8193Mi"})),
        ("precision".into(), json!({"gpu":0.0000001})),
        ("split".into(), json!({"cpu":1,"gpu":1})),
    ]
    .into();
    let mut readings = [board, cpu];
    let test_cases = [
        PlacementTestCase {
            description: "whole GPUs on separate hosts",
            shared: false,
            cpu_host: Uuid::now_v7(),
            expected_missing: &["fraction", "model", "oversize", "precision", "split"],
        },
        PlacementTestCase {
            description: "shared GPU on a separate host",
            shared: true,
            cpu_host: Uuid::now_v7(),
            expected_missing: &["model", "oversize", "precision", "split"],
        },
        PlacementTestCase {
            description: "whole GPU beside the CPU",
            shared: false,
            cpu_host: host,
            expected_missing: &["fraction", "model", "oversize", "precision"],
        },
    ];
    for test_case in test_cases {
        readings[0].unit.divisible = test_case.shared;
        readings[1].host_id = test_case.cpu_host;
        assert_eq!(
            unplaceable(&requests, &readings),
            test_case.expected_missing,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_a_host_when_its_session_expires_then_only_the_replacement_can_report() {
    let test_cases = [
        SessionTestCase {
            description: "SQLite fences the expired session",
            backend: Backend::Sqlite,
            expected_hosts: [1, 0, 1],
        },
        SessionTestCase {
            description: "PostgreSQL fences the expired session",
            backend: Backend::Postgres,
            expected_hosts: [1, 0, 1],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let other = open_store(&fixture.address).await.expect("another server");
            let host = Uuid::now_v7();
            let scope = (Uuid::now_v7(), "orders");
            let read = || write(store, |tx| capacity(tx, scope));
            let mut unit = Unit {
                unit_id: "device-1".into(),
                kind: "gpu".into(),
                capacity_microunits: 1_000_000,
                divisible: false,
                memory_bytes: 8192,
                live_free_bytes: Some(2048),
                attributes: [("model".into(), "small".into())].into(),
            };
            let start = Utc::now();
            with_database_clock(start, async {
                let units = std::slice::from_ref(&unit);
                let (first, second) = tokio::join!(
                    advertise(store, (host, None), units),
                    advertise(&other, (host, None), units)
                );
                assert_ne!(first.is_ok(), second.is_ok());
                let session = first.or(second).expect("one registration wins");
                set_database_clock(start + TimeDelta::seconds(10));
                unit.live_free_bytes = Some(1024);
                advertise(store, (host, Some(session)), std::slice::from_ref(&unit))
                    .await
                    .expect("heartbeat");
                set_database_clock(start + TimeDelta::seconds(39));
                let rows = read().await.expect("fresh inventory");
                assert_eq!(rows[0].unit, unit);
                set_database_clock(start + TimeDelta::seconds(40));
                let expired = read().await.expect("expired");
                assert!(advertise(store, (host, Some(session)), &[]).await.is_err());
                let next = advertise(&other, (host, None), std::slice::from_ref(&unit))
                    .await
                    .expect("restart");
                assert_ne!(session, next);
                assert!(advertise(store, (host, Some(session)), &[]).await.is_err());
                withdraw(store, session).await.expect("late shutdown");
                let replacement = read().await.expect("replacement");
                assert_eq!(
                    [rows.len(), expired.len(), replacement.len()],
                    test_case.expected_hosts,
                    "{}",
                    test_case.description
                );
                assert_eq!(replacement[0].unit, unit);
                withdraw(&other, next).await.expect("clean shutdown");
                assert!(read().await.expect("withdrawn").is_empty());
                let last = advertise(store, (host, None), std::slice::from_ref(&unit))
                    .await
                    .expect("immediate restart");
                let last_poll = start + TimeDelta::seconds(40);
                for (offset, expected) in [(-1, 1), (0, 0), (1, 0)] {
                    set_database_clock(last_poll + TimeDelta::hours(24) + TimeDelta::seconds(offset));
                    let visible = write(store, |tx| worker_readings::<Reading>(tx, scope, true)).await.expect("status");
                    assert_eq!(visible.len(), expected);
                    assert!(read().await.expect("placement").is_empty());
                }
                let expires = last_poll + TimeDelta::seconds(30);
                for (offset, expected) in [(-1, 1), (0, 0), (1, 0)] {
                    set_database_clock(expires + TimeDelta::days(7) + TimeDelta::seconds(offset));
                    let remaining = write(store, |tx| async move {
                        let tx = retire_session(tx, None).await?;
                        dagnet_store::store::main::query::query(tx,"SELECT session_id FROM {prefix}sandbox_worker_sessions WHERE session_id=$1",vec![dagnet_store::store::models::Parameter::Id(last)]).await
                    }).await.expect("retention");
                    assert_eq!(remaining.len(), expected);
                }
            })
            .await;
            close_store(other).await;
            close_test_store(fixture).await;
        });
    }
}
