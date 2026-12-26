/// One request to a development listener, with `{port}` standing for the listener's port.
pub(crate) struct DevelopmentHostTestCase {
    pub(crate) description: &'static str,
    pub(crate) bind: &'static str,
    pub(crate) allowed: &'static [&'static str],
    pub(crate) host: &'static str,
    pub(crate) origin: Option<&'static str>,
    pub(crate) expected_status: reqwest::StatusCode,
}

/// A development listener beyond loopback without the opt-in.
pub(crate) struct DevelopmentListenerTestCase {
    pub(crate) description: &'static str,
    pub(crate) bind: &'static str,
    pub(crate) expected_refusal: &'static str,
}

pub(crate) struct UiAssetTestCase {
    pub(crate) description: &'static str,
    pub(crate) method: reqwest::Method,
    pub(crate) path: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_body: &'static str,
    pub(crate) expected_cache: Option<&'static str>,
    /// Whether the response carries the UI's content security policy.
    pub(crate) expected_policy: bool,
}

pub(crate) struct UiPathTestCase {
    pub(crate) description: &'static str,
    pub(crate) path: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_body: &'static str,
}

pub(crate) struct ServerErrorTestCase {
    pub(crate) description: &'static str,
    pub(crate) path: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_body: &'static str,
}
pub(crate) struct CompressionTestCase {
    pub(crate) description: &'static str,
    pub(crate) method: reqwest::Method,
    /// `{location}` stands for the fixture's location ID.
    pub(crate) path: &'static str,
    pub(crate) accept_encoding: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_gzip: bool,
}
pub(crate) struct SourcesTestCase {
    pub(crate) description: &'static str,
    /// Changes the sources of one file declaring `helpers::SOURCE_ASSETS` assets; none drops them.
    pub(crate) sources: fn(serde_json::Value) -> Option<serde_json::Value>,
    pub(crate) expected_kinds: &'static [&'static str],
    pub(crate) expected_last_lines: Option<serde_json::Value>,
    pub(crate) expected_error: Option<&'static str>,
}

pub(crate) struct FailureLineTestCase {
    pub(crate) description: &'static str,
    pub(crate) status: u16,
    pub(crate) read: &'static str,
    /// The line expected, with `{request}` and `{run}` for the request's and the run's IDs; none when nothing is logged.
    pub(crate) expected_line: Option<&'static str>,
}

pub(crate) struct FailedRunReadTestCase {
    pub(crate) description: &'static str,
    pub(crate) status: u16,
    /// Whether the reply names its request and the run, as a run page shows them.
    pub(crate) expected_named: bool,
}
