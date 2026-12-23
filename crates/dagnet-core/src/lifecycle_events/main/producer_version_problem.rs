//! `producer_version_problem`: the producer version rule of a lifecycle event.

/// The rule a lifecycle event's producer breaks: producers other than the host's own, `own`, must name their version.
#[must_use]
pub fn producer_version_problem(
    producer: Option<&str>,
    has_version: bool,
    own: &str,
) -> Option<String> {
    (producer != Some(own) && !has_version)
        .then(|| format!("producer_version is required when producer is not '{own}'"))
}
