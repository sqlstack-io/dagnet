//! Diagnostic logging record names, fields and messages.

use crate::diagnostic_routing::models::DiagnosticNames;

/// The root Dagnet logger name.
pub const LOGGER_ROOT_NAME: &str = "dagnet";
/// The prefix of every Dagnet child logger name.
pub const LOGGER_PREFIX: &str = "dagnet.";
/// The prefix of every Dagnet structured record field.
pub const FIELD_PREFIX: &str = "dagnet_";
/// The record field holding a SQL statement's digest.
pub const SQL_DIGEST_FIELD: &str = "dagnet_sql_digest";
/// The record field holding SQL text.
pub const SQL_TEXT_FIELD: &str = "dagnet_sql";
/// The record field marking a trusted private SQL record.
pub const SQL_PRIVATE_RECORD_FIELD: &str = "dagnet_private_sql_record";
/// The message replacing every SQL record's text.
pub const REDACTED_SQL_LOG_MESSAGE: &str = "SQL diagnostic omitted";
/// The message of a record whose text cannot be formatted.
pub const UNFORMATTABLE_MESSAGE: &str = "<unformattable diagnostic message>";
/// The logger name of every retained SQL diagnostic.
pub const SQL_LOGGER_NAME: &str = "dagnet.sql";
/// The producer of retained diagnostics.
pub const DIAGNOSTIC_PRODUCER: &str = "dagnet";
/// The source of diagnostics retained from Python logging.
pub const DIAGNOSTIC_SOURCE: &str = "python_logging";
/// The retained field holding private SQL text.
pub const SQL_TEXT_DIAGNOSTIC_FIELD: &str = "sql_text";
/// Formatter-populated record fields never treated as structured extras.
pub const FORMATTER_RECORD_FIELDS: [&str; 2] = ["message", "asctime"];
/// The SQL digest field value prefix.
pub const SQL_DIGEST_PREFIX: &str = "sha256:";
/// The SQL action, intent and query ID record fields, in record order.
pub const SQL_ACTION_FIELD: &str = "dagnet_sql_action";
pub const SQL_INTENT_FIELD: &str = "dagnet_sql_intent";
pub const SQL_QUERY_ID_FIELD: &str = "dagnet_sql_query_id";
/// Execution identity fields, in diagnostic order.
pub const IDENTITY_FIELDS: [&str; 7] = [
    "invocation_id",
    "run_id",
    "resource_id",
    "resource_attempt_id",
    "operation_id",
    "statement_id",
    "log_stream_id",
];
/// The identity field defaulted to the handler's invocation.
pub const INVOCATION_ID_FIELD: &str = "invocation_id";
/// Structured fields a retained diagnostic may carry, in retention order.
pub const SAFE_FIELDS: [&str; 7] = [
    "sql_action",
    "sql_digest",
    "sql_intent",
    "sql_query_id",
    "channel",
    "subscriber",
    "error_type",
];
/// The safe fields a retained SQL diagnostic keeps.
pub const SQL_SAFE_FIELDS: [&str; 4] = ["sql_action", "sql_digest", "sql_intent", "sql_query_id"];
/// Python logging level numbers.
pub const LEVEL_INFO: i64 = 20;
pub const LEVEL_WARNING: i64 = 30;
pub const LEVEL_ERROR: i64 = 40;
pub const LEVEL_CRITICAL: i64 = 50;
/// Directories that hold installed packages, even inside a project (a project `.venv`).
pub const PACKAGE_DIRECTORIES: [&str; 2] = ["site-packages", "dist-packages"];

/// Dagnet's own logger and record field names.
pub const DAGNET_DIAGNOSTIC_NAMES: DiagnosticNames = DiagnosticNames {
    logger_root: LOGGER_ROOT_NAME,
    logger_prefix: LOGGER_PREFIX,
    internal_loggers: &[],
    field_prefix: FIELD_PREFIX,
    sql_text_field: SQL_TEXT_FIELD,
    sql_digest_field: SQL_DIGEST_FIELD,
    sql_private_record_field: SQL_PRIVATE_RECORD_FIELD,
    sql_action_field: SQL_ACTION_FIELD,
    sql_intent_field: SQL_INTENT_FIELD,
    sql_query_id_field: SQL_QUERY_ID_FIELD,
    sql_logger_name: SQL_LOGGER_NAME,
    producer: DIAGNOSTIC_PRODUCER,
};
