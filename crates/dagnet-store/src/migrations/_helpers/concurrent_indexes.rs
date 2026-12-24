//! The concurrent indexes a schema's components list, each with the statement PostgreSQL builds it with.

use crate::migrations::_helpers::schema_text::{render, statements};
use crate::migrations::models::Schema;
use crate::store::errors::ControlError;
use crate::store::models::ControlStore;

/// The forms a concurrent index statement takes, each with the form PostgreSQL builds it in.
const CONCURRENT_FORMS: [(&str, &str); 2] = [
    (
        "CREATE INDEX IF NOT EXISTS ",
        "CREATE INDEX CONCURRENTLY IF NOT EXISTS ",
    ),
    (
        "CREATE UNIQUE INDEX IF NOT EXISTS ",
        "CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS ",
    ),
];

/// Each component's concurrent indexes, in order, as the index name and the statement PostgreSQL builds it with; a statement in another form is refused on every database, before anything changes.
pub(crate) fn concurrent_builds(
    store: &ControlStore,
    schema: &Schema<'_>,
) -> Result<Vec<(String, String)>, ControlError> {
    schema
        .components
        .iter()
        .flat_map(|component| statements(component.concurrent_indexes))
        .map(|statement| concurrent_build(&render(schema, store, statement)))
        .collect()
}

/// The index a concurrent statement names and the statement PostgreSQL builds it with, or why the statement is not one.
fn concurrent_build(statement: &str) -> Result<(String, String), ControlError> {
    written_index(statement)
        .map(|(name, (built, rest))| (name.to_owned(), format!("{built}{rest}")))
        .ok_or_else(|| {
            ControlError::Schema(format!(
                "a concurrent index is written as `CREATE [UNIQUE] INDEX IF NOT EXISTS <name> ON ...`, not `{statement}`"
            ))
        })
}

/// The index `statement` creates when it is written as `CREATE [UNIQUE] INDEX IF NOT EXISTS <name> ON ...`, with the concurrent form of its opening and the rest of the statement.
pub(crate) fn written_index(statement: &str) -> Option<(&str, (&'static str, &str))> {
    CONCURRENT_FORMS.iter().find_map(|(written, built)| {
        let rest: &str = statement.strip_prefix(written)?;
        Some((rest.split_whitespace().next()?, (*built, rest)))
    })
}
