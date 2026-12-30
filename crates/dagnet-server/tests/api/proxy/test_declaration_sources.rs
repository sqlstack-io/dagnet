//! A compile's job and trigger sources are kept with the snapshot, and people read them on the job and the trigger.
use crate::proxy::groups::graph;
use crate::proxy::test_types::DeclarationSourcesTestCase;
use crate::proxy::test_types::Published;
use crate::{
    store_helpers::{close_test_store, migrate_store, open_test_store, run},
    store_test_types::Backend,
};
use dagnet_server::access::models::Action;
use dagnet_server::api::models::DefaultRole;
use dagnet_server::declarations::main::list_person_triggers::list_person_triggers;
use dagnet_server::declarations::main::read_person_job::read_person_job;
use dagnet_server::declarations::models::ServerJobConcurrencyCaps;
use dagnet_server::scheduler::models::AssetRunHost;
use serde_json::{Value, json};

#[test]
fn given_published_declaration_sources_when_a_person_reads_a_job_and_its_schedule_then_each_shows_its_source()
 {
    let test_cases = [
        DeclarationSourcesTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_published: [Value::Null, json!(1)],
            expected_job_line: 1,
            expected_schedule_line: 3,
        },
        DeclarationSourcesTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_published: [Value::Null, json!(1)],
            expected_job_line: 1,
            expected_schedule_line: 3,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let setup = Published::new(store).await;
            let group = json!({"description":"Nightly","jobs":["orders_only_job","counted_job"]});
            let source = |line: u32, code: &str| json!({"source_file":"orchestration/jobs/orders.toml","line":line,"code":code});
            let compiled = |jobs: Value| {
                let mut compiled = graph(&group);
                compiled["Ok"]["jobs"]["orders_only_job"]["declared_at"] =
                    json!({"path":"orchestration/jobs/orders.toml","line":1});
                compiled["Ok"]["declarations"] = json!({
                    "jobs": jobs,
                    "triggers": {"nightly_job_group": source(3, "[schedule]\ncron = \"* * * * *\"\n")},
                });
                compiled
            };
            let mut published = Vec::new();
            for jobs in [
                json!({"missing_job": source(1, "name = \"missing_job\"\n")}),
                json!({"orders_only_job": source(1, "name = \"orders_only_job\"\n")}),
            ] {
                published.push(setup.publish_graph(&compiled(jobs)).await);
            }
            assert_eq!(
                published, test_case.expected_published,
                "{}: a source naming a job the snapshot lacks is refused",
                test_case.description
            );
            let reader = (&setup.context, setup.administrator);
            let job = read_person_job::<Action, AssetRunHost>(
                store,
                reader,
                (setup.location_id, "dev", "orders_only_job"),
                (DefaultRole::None, &ServerJobConcurrencyCaps::default()),
            )
            .await
            .expect("job read")
            .expect("published job");
            let declaration = job.declaration.expect("job source");
            assert_eq!(
                (
                    declaration.line,
                    declaration.code.as_str(),
                    job.declared_at.map(|at| at.path)
                ),
                (
                    test_case.expected_job_line,
                    "name = \"orders_only_job\"\n",
                    Some("orchestration/jobs/orders.toml".to_owned())
                ),
                "{}",
                test_case.description
            );
            let triggers = list_person_triggers::<Action, AssetRunHost>(
                store,
                reader,
                (setup.location_id, "dev"),
                DefaultRole::None,
            )
            .await
            .expect("trigger read");
            let lines: Vec<Option<u32>> = triggers
                .iter()
                .map(|trigger| trigger.declaration.as_ref().map(|source| source.line))
                .collect();
            assert_eq!(
                lines,
                [Some(test_case.expected_schedule_line)],
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
