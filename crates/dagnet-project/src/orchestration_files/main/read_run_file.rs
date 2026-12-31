//! Read the shared fields of a job. The host owns the work it can run.
use crate::orchestration_files::_helpers::reading::{check_keys, run_file};
use crate::orchestration_files::errors::FileError;
use crate::orchestration_files::main::toml_error::toml_error;
use crate::orchestration_files::models::RunFile;
use crate::rules::constants::JOB_KEYS;

pub fn read_run_file(text: &str) -> Result<RunFile, FileError> {
    check_keys(text, &JOB_KEYS, "job")?;
    let raw = toml::from_str(text).map_err(|error| toml_error(text, &error))?;
    run_file(text, raw)
}
