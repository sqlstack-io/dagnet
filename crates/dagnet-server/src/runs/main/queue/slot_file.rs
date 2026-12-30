use crate::runs::constants::FILE_SLOT_PREFIX;
/// The database file of a file slot key; none for a job concurrency limit's.
pub fn slot_file(key: &str) -> Option<&str> {
    key.strip_prefix(FILE_SLOT_PREFIX)?
        .split_once(':')
        .map(|(_, file)| file)
}
