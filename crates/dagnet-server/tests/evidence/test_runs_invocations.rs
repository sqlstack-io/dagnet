use crate::evidence::helpers::{fastest, listed, seeded_store};
use crate::evidence::test_types::RunsInvocationsTestCase;
use crate::store_helpers::run;
use dagnet_server::runs::main::claims::claim_id::claim_id;
use uuid::Uuid;

const LISTED_RUNS: u128 = 200;

#[test]
fn given_many_events_and_claims_when_listing_runs_invocations_then_each_run_costs_one_claim_lookup()
{
    let test_cases = [RunsInvocationsTestCase {
        description: "claimed runs name their task process, unclaimed ones only their scheduler",
        heavy_store: (1_000, 50_000),
        expected_namespaces: vec![
            (0, vec!["scheduler/{run}", "worker/{claim}"]),
            (1, vec!["scheduler/{run}"]),
        ],
        expected_max_ratio: 3.0,
    }];
    for test_case in test_cases {
        run(async {
            let run_ids: Vec<Uuid> = (1..=LISTED_RUNS).map(Uuid::from_u128).collect();
            let light = seeded_store(&run_ids, (0, 0)).await;
            let heavy = seeded_store(&run_ids, test_case.heavy_store).await;

            let listed = listed(&heavy.0, &run_ids).await;
            let ratio = fastest(&heavy.0, &run_ids).await.as_secs_f64()
                / fastest(&light.0, &run_ids).await.as_secs_f64();

            for (index, expected) in &test_case.expected_namespaces {
                let run_id = run_ids[*index];
                let expected: Vec<String> = expected
                    .iter()
                    .map(|name| {
                        name.replace("{run}", &run_id.to_string())
                            .replace("{claim}", &claim_id(run_id).to_string())
                    })
                    .collect();
                assert_eq!(listed[&run_id], expected, "{}", test_case.description);
            }
            assert!(
                ratio <= test_case.expected_max_ratio,
                "{}: the heavy store's listing took {ratio:.1}x the light store's",
                test_case.description
            );
        });
    }
}
