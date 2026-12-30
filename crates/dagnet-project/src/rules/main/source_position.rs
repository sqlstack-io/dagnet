//! Locate a failing key only when a diagnostic needs rendering.
use crate::orchestration_files::models::FilePosition;
use toml::de::{DeTable, DeValue};

pub fn source_position(text: &str, path: &str) -> Option<FilePosition> {
    let parsed = match DeTable::parse(text) {
        Ok(parsed) => parsed,
        Err(error) => {
            return error
                .span()
                .map(|s| crate::orchestration_files::_helpers::reading::position(text, s.start));
        }
    };
    let mut table = parsed.get_ref();
    let mut offset = None;
    for name in path.split('.') {
        let Some((key, value)) = table.get_key_value(name) else {
            break;
        };
        offset = Some(key.span().start);
        let DeValue::Table(nested) = value.get_ref() else {
            break;
        };
        table = nested;
    }
    Some(crate::orchestration_files::_helpers::reading::position(
        text, offset?,
    ))
}
