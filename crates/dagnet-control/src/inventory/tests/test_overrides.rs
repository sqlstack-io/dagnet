use crate::inventory::main::resolve_resource_overrides::resolve_resource_overrides as resolve;
use crate::inventory::tests::test_types::OverrideTestCase;
use serde_json::{Value, json};

#[test]
fn given_selected_assets_when_overriding_then_only_complete_values_apply() {
    let test_cases = [
        OverrideTestCase {
            description: "a mixed profile skips CPU assets as a whole",
            values: &["large"],
            expected_requests: Some(json!([{"cpu":2,"gpu":1,"memory":"8Gi"},{"cpu":1},null])),
        },
        OverrideTestCase {
            description: "separate memory applies independently and scopes only narrow",
            values: &[
                "large",
                "memory=4Gi",
                "gpu=0.5@orders",
                "gpu_memory=1Gi",
                "cpu=3@returns",
            ],
            expected_requests: Some(
                json!([{"cpu":2,"gpu":0.5,"gpu_memory":"1Gi","memory":"4Gi"},{"cpu":3,"memory":"4Gi"},null]),
            ),
        },
        OverrideTestCase {
            description: "unknown profile",
            values: &["unknown"],
            expected_requests: None,
        },
        OverrideTestCase {
            description: "outside selection",
            values: &["cpu=1", "memory=4Gi@other"],
            expected_requests: None,
        },
        OverrideTestCase {
            description: "unapplied second value",
            values: &["cpu=1", "gpu=1@returns"],
            expected_requests: None,
        },
        OverrideTestCase {
            description: "fraction without memory",
            values: &["gpu=0.25"],
            expected_requests: None,
        },
        OverrideTestCase {
            description: "size overflows bytes",
            values: &["memory=8589934592Gi"],
            expected_requests: None,
        },
        OverrideTestCase {
            description: "device below one millionth",
            values: &["gpu=0.0000001,gpu_memory=1Gi"],
            expected_requests: None,
        },
    ];
    for test_case in test_cases {
        let assets = [
            ("orders".into(), json!({"cpu":2,"gpu":1})),
            ("returns".into(), json!({"cpu":1})),
            ("items".into(), Value::Null),
        ]
        .into();
        let profiles = [("large".into(), json!({"gpu":1,"memory":"8Gi"}))].into();
        let values = test_case.values.iter().map(|v| (*v, None));
        let result = resolve(assets, &profiles, values, |name| {
            Ok([name.into(), "not_selected".into()].into())
        });
        let requests = result.ok().map(|changes| {
            json!([
                changes["orders"]["after"],
                changes["returns"]["after"],
                changes["items"]["after"]
            ])
        });
        assert_eq!(
            requests, test_case.expected_requests,
            "{}",
            test_case.description
        );
    }
}
