use crate::test_types::{MigrationFilesTestCase, ShippedMigrationFilesTestCase};
use dagnet_store::migrations::{
    constants::{CORE, CORE_BASELINE},
    testing::migration_file_mismatches,
};
#[test]
fn given_the_shipped_migration_files_when_listed_then_each_number_names_the_one_migration_at_that_version()
 {
    let test_cases = [ShippedMigrationFilesTestCase {
        description: "every migration number has exactly the SQLite and PostgreSQL files of the migration at that version",
        directory: "src/migrations/sql",
        expected_mismatches: &[],
    }];
    for test_case in test_cases {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(test_case.directory);
        assert_eq!(
            migration_file_mismatches(&directory, CORE_BASELINE, CORE.migrations),
            test_case.expected_mismatches,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_migration_files_that_clash_or_are_missing_when_listed_then_each_wrong_number_is_reported()
{
    let test_cases = [
        MigrationFilesTestCase {
            description: "two branches that each added migration 0035",
            files: &[
                "0035_rewrite_history_in_request.sqlite.sql",
                "0035_rewrite_history_in_request.postgres.sql",
                "0035_plan_polls.sqlite.sql",
                "0035_plan_polls.postgres.sql",
            ],
            migrations: 1,
            expected_mismatches: &[
                "0035: plan_polls.postgres.sql plan_polls.sqlite.sql rewrite_history_in_request.postgres.sql rewrite_history_in_request.sqlite.sql / rewrite_history_in_request",
            ],
        },
        MigrationFilesTestCase {
            description: "a migration listed without its files",
            files: &[
                "0035_rewrite_history_in_request.sqlite.sql",
                "0035_rewrite_history_in_request.postgres.sql",
            ],
            migrations: 2,
            expected_mismatches: &["0036:  / registered_kinds"],
        },
    ];
    for test_case in test_cases {
        let written = tempfile::tempdir().expect("migration directory");
        for file in test_case.files {
            std::fs::write(written.path().join(file), "SELECT 1").expect("migration file");
        }
        assert_eq!(
            migration_file_mismatches(
                written.path(),
                CORE_BASELINE,
                &CORE.migrations[..test_case.migrations]
            ),
            test_case.expected_mismatches,
            "{}",
            test_case.description
        );
    }
}
