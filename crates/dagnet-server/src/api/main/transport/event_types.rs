/// Parse a comma-separated run event filter. An empty list selects every event type.
pub fn event_types(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|kind| !kind.is_empty())
        .map(str::to_owned)
        .collect()
}
