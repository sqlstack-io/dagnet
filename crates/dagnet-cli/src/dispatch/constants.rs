/// A `--select-file` line starting with this is a comment.
pub(crate) const SELECTOR_COMMENT_PREFIX: &str = "#";

use crate::dispatch::_helpers::routes::{route, same};
use crate::dispatch::models::{Field, Route, Source};
use crate::launcher::constants::JANITOR;

pub const SELECT: Field = Field {
    name: "select",
    source: Source::Select,
};
pub const EXCLUDE: Field = Field {
    name: "exclude",
    source: Source::TupleOf("exclude"),
};
pub const JSON_OUTPUT: Field = Field {
    name: "json_output",
    source: Source::Attr("json"),
};
pub const SELECTED_TARGET: Field = Field {
    name: "selected_target",
    source: Source::Attr("target"),
};
pub const JOB_SETTINGS: Field = same("job_settings");

const ASSET_FIELDS: &[Field] = &[
    same("command"),
    same("project"),
    SELECTED_TARGET,
    JSON_OUTPUT,
    SELECT,
    EXCLUDE,
    same("job"),
    JOB_SETTINGS,
    same("no_cache"),
    same("params"),
];
const CLEANUP_FIELDS: &[Field] = &[
    same("project"),
    same("target"),
    same("job"),
    same("auto_approve"),
    same("scan_store"),
    same("json"),
];

pub const ASSET_ROUTES: &[(&str, &Route)] = &[
    ("build", &route("build", "build_assets", ASSET_FIELDS)),
    ("plan", &route("plan", "build_assets", ASSET_FIELDS)),
    (JANITOR, &route(JANITOR, "_cleanup", CLEANUP_FIELDS)),
];
