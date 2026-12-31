use crate::standalone::main::{check_project::check_project, check_run::check_run};
use crate::standalone::tests::test_types::RunTestCase;

#[test]
fn given_target_overrides_when_checking_job_then_every_declared_target_must_fit() {
    let test_cases = [
        RunTestCase {
            description: "unrestricted jobs must also fit the smaller target",
            targets: "",
            expected_pair: Err(
                "error[D017] orders.toml:1:6: job 'orders_job' takes 2 slots under job concurrency limit 'api', more than its limit of 1 on target 'dev' take at most 1, or raise the limit in [targets.dev.job_concurrency_limits]",
            ),
        },
        RunTestCase {
            description: "restricted jobs publish their target limit",
            targets: "targets=['prod']",
            expected_pair: Ok((2, 3)),
        },
    ];
    for test_case in test_cases {
        let limits = check_project(
            "[job_concurrency_limits]\napi=2\n[targets.dev.job_concurrency_limits]\napi=1\n[targets.prod.job_concurrency_limits]\napi=3",
            None,
        )
        .expect("both targets override a declared job_concurrency_limit");
        let job = format!(
            "name='orders_job'\ndescription='Orders'\nselect='orders'\njob_concurrency_limits.api=2\n{}",
            test_case.targets
        );
        let pair = check_run(
            ("orders.toml", &job),
            (false, &mut std::collections::BTreeSet::new()),
            (&limits, "prod"),
            |_, _, _| Ok(()),
        )
        .map(|pairs| (pairs["api"]["amount"], pairs["api"]["limit"]));
        assert_eq!(
            pair,
            test_case.expected_pair.map_err(str::to_owned),
            "{}",
            test_case.description
        );
    }
}
