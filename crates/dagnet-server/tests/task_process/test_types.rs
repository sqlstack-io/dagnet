/// How long ago a supervisor sent SIGTERM and how much grace the task process's stopping steps have left, under a 10-minute cap.
pub(super) struct KillDueTestCase {
    pub(super) description: &'static str,
    pub(super) elapsed_seconds: u64,
    pub(super) stopping_left_seconds: u64,
    pub(super) expected_kill: bool,
}

/// A `[server] max_cancel_grace` value and the cap it sets in seconds, or its refusal.
pub(super) struct MaxCancelGraceTestCase {
    pub(super) description: &'static str,
    pub(super) text: &'static str,
    pub(super) expected_cap: Result<u64, &'static str>,
}

/// How long a task process went unheard before it lost its server, and the grace its Python steps get.
pub(super) struct LostControlGraceTestCase {
    pub(super) description: &'static str,
    pub(super) silent_seconds: u64,
    pub(super) expected_grace_seconds: u64,
    /// Whether the steps stop, with the task process's stop margin, before the server's silence limit releases the run's claims.
    pub(super) expected_before_release: bool,
}
