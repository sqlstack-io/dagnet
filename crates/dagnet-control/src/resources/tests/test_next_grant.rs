use crate::resources::main::_next_grant::next_grant;
use crate::resources::models::{Demand, Grant, ResourceUnit, TaskRequest};
use crate::resources::tests::test_types::PlacementTestCase;

#[test]
fn given_a_busy_gpu_when_claiming_then_respect_capacity_memory_and_queue_order() {
    let units = [ResourceUnit {
        unit_id: "gpu:0".into(),
        kind: "gpu".into(),
        capacity_micros: 1_000_000,
        divisible: true,
        memory_bytes: 16,
        live_free_bytes: Some(10),
        max_shares: Some(4),
        attributes: [("model".into(), "A".into())].into(),
    }];
    let active = [Grant {
        unit_id: "gpu:0".into(),
        amount_micros: 250_000,
        memory_bytes: 5,
    }];
    let test_cases = [
        PlacementTestCase {
            description: "exact fit",
            queue: &[("A", 750_000, 10)],
            expected_index: Some(0),
        },
        PlacementTestCase {
            description: "one micro over",
            queue: &[("A", 750_001, 10)],
            expected_index: None,
        },
        PlacementTestCase {
            description: "live memory",
            queue: &[("A", 250_000, 11)],
            expected_index: None,
        },
        PlacementTestCase {
            description: "other hardware",
            queue: &[("B", 1_000_000, 16), ("A", 250_000, 4)],
            expected_index: Some(1),
        },
        PlacementTestCase {
            description: "drain for whole device",
            queue: &[("A", 1_000_000, 16), ("A", 250_000, 4)],
            expected_index: None,
        },
    ];
    for test_case in test_cases {
        let tasks: Vec<_> = test_case
            .queue
            .iter()
            .map(|&(model, amount_micros, memory_bytes)| TaskRequest {
                node: "orders".into(),
                invocation: None,
                resources: [(
                    "gpu".into(),
                    Demand {
                        amount_micros,
                        memory_bytes,
                        attributes: [("model".into(), vec![model.into()])].into(),
                    },
                )]
                .into(),
            })
            .collect();
        let actual = next_grant(&units, &active, &tasks);
        assert_eq!(
            actual.map(|(i, _)| i),
            test_case.expected_index,
            "{}",
            test_case.description
        );
    }
}
