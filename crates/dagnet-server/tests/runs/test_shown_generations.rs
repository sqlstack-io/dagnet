use crate::runs::helpers::shown_asset_run;
use crate::runs::test_types::ShownGenerationsTestCase;
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_an_asset_run_on_a_named_snapshot_when_it_is_listed_then_it_shows_the_generations_it_was_queued_on_and_builds()
 {
    let test_cases = [
        ShownGenerationsTestCase {
            description: "a run that moved from generation 1 to 2 before it started",
            queued_on: Some(1),
            expected_generations: (Some("nightly"), Some(2), Some(1)),
        },
        ShownGenerationsTestCase {
            description: "a run that started on the generation it was queued on",
            queued_on: None,
            expected_generations: (Some("nightly"), Some(2), None),
        },
    ];
    for backend in [Backend::Sqlite, Backend::Postgres] {
        for test_case in &test_cases {
            run(async {
                let Some(test_store) = open_test_store(backend).await else {
                    return;
                };
                let store = &test_store.store;
                migrate_store(store).await.expect("migrate");
                let shown = shown_asset_run(store, test_case.queued_on).await;
                assert_eq!(shown.git_branch.as_deref(), Some("reports"));
                assert_eq!(shown.git_revision.as_deref(), Some("cafe1234"));
                assert_eq!(shown.git_dirty, Some(true));
                assert_eq!(
                    (
                        shown.snapshot_name.as_deref(),
                        shown.name_generation,
                        shown.queued_generation
                    ),
                    test_case.expected_generations,
                    "{} on {backend:?}",
                    test_case.description
                );
                close_test_store(test_store).await;
            });
        }
    }
}
