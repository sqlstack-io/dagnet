use crate::resources::main::_parse_device::parse_device;
use crate::resources::models::{NvidiaLeaseBinder, StaticProbe};
use crate::resources::tests::test_types::BindingTestCase;
use crate::resources::types::{LeaseBinder, ResourceProbe};
use dagnet_control::resources::models::Grant;

#[test]
fn given_a_device_when_binding_then_use_its_uuid_and_only_share_under_mps() -> std::io::Result<()> {
    let test_cases = [
        BindingTestCase {
            description: "exclusive",
            amount: 1_000_000,
            shares: None,
            expected_success: true,
        },
        BindingTestCase {
            description: "no MPS",
            amount: 250_000,
            shares: None,
            expected_success: false,
        },
        BindingTestCase {
            description: "quarter",
            amount: 250_000,
            shares: Some(4),
            expected_success: cfg!(target_os = "linux"),
        },
    ];
    for test_case in test_cases {
        let device = parse_device(test_case.shares, "GPU-abc, NVIDIA A100, 40960, 20480")?;
        let units = StaticProbe(vec![device]).probe()?;
        assert_eq!(units[0].attributes["model"], "A100");
        assert_eq!(units[0].live_free_bytes, Some(21_474_836_480));
        let grant = Grant {
            unit_id: "GPU-abc".into(),
            amount_micros: test_case.amount,
            memory_bytes: 8_589_934_592,
        };
        let binding = NvidiaLeaseBinder { units: &units }.bind(&[grant]);
        assert_eq!(
            binding.is_ok(),
            test_case.expected_success,
            "{}",
            test_case.description
        );
        let environment = binding.unwrap_or_default().env_vars;
        assert_eq!(
            environment.get("CUDA_VISIBLE_DEVICES").map(String::as_str),
            test_case.expected_success.then_some("GPU-abc")
        );
        let shared = test_case.expected_success && test_case.shares.is_some();
        assert_eq!(
            environment
                .get("CUDA_MPS_ACTIVE_THREAD_PERCENTAGE")
                .map(String::as_str),
            shared.then_some("25")
        );
        assert_eq!(
            environment
                .get("CUDA_MPS_PINNED_DEVICE_MEM_LIMIT")
                .map(String::as_str),
            shared.then_some("GPU-abc=8192M")
        );
    }
    Ok(())
}
