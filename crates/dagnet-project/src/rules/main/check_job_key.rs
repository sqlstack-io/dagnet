//! Check mapping keys, keeping the hosts' project and declaration diagnostics distinct.
use crate::rules::constants::SUGGESTION_CUTOFF;
use crate::rules::models::Problem;
use dagnet_core::text::main::close_matches::close_matches;
pub fn check_job_key(name: &str, allowed: &[&str], kind: &str) -> Result<(), Problem> {
    if allowed.contains(&name) {
        return Ok(());
    }
    let help = if let Some(nearest) = close_matches(name, allowed, 1, SUGGESTION_CUTOFF).first() {
        format!("did you mean '{nearest}'?")
    } else {
        let mut sorted = allowed.to_vec();
        sorted.sort_unstable();
        format!("supported keys: {}", sorted.join(", "))
    };
    Err(Problem {
        rule: crate::rules::models::Rule::UnknownKey,
        path: name.to_owned(),
        allowed: allowed.iter().map(|key| (*key).to_owned()).collect(),
        message: format!("unknown {kind} key '{name}'"),
        help: Some(help),
    })
}
