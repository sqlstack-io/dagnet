//! Facts about one logging record that routing decisions read, and the names a host gives its records.

/// One record's logger family, level and SQL fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordFacts {
    /// The record comes from the Dagnet logger or one of its children.
    pub internal: bool,
    pub level: i64,
    /// The record carries a SQL digest field.
    pub has_sql_digest: bool,
    /// The record carries a SQL text field.
    pub has_sql_text: bool,
}

/// Which records one diagnostic destination receives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteOptions {
    /// Only Dagnet records reach this destination.
    pub internal_only: bool,
    /// Dagnet records reach this destination.
    pub allow_internal: bool,
    /// This destination receives SQL text, so it only accepts records that carry it.
    pub include_sql_text: bool,
}

/// How a console that is not in debug mode shows one third-party record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThirdPartyConsoleForm {
    /// The record stays off the console.
    Hidden,
    /// The first line of the message, without a traceback.
    Summary,
    /// The whole message and traceback.
    Full,
}

/// The logger and record field names one host's diagnostics use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagnosticNames {
    /// The host's root logger.
    pub logger_root: &'static str,
    /// The prefix of every child of the root logger.
    pub logger_prefix: &'static str,
    /// Other loggers whose records are internal, such as a recovery worker's.
    pub internal_loggers: &'static [&'static str],
    /// The prefix of every structured record field.
    pub field_prefix: &'static str,
    /// The record field holding SQL text.
    pub sql_text_field: &'static str,
    /// The record field holding a SQL statement's digest.
    pub sql_digest_field: &'static str,
    /// The record field marking a trusted private SQL record.
    pub sql_private_record_field: &'static str,
    /// The record field holding a SQL statement's action.
    pub sql_action_field: &'static str,
    /// The record field holding a SQL statement's intent.
    pub sql_intent_field: &'static str,
    /// The record field holding a SQL statement's query ID.
    pub sql_query_id_field: &'static str,
    /// The logger name of every retained SQL diagnostic.
    pub sql_logger_name: &'static str,
    /// The producer of retained diagnostics.
    pub producer: &'static str,
}
