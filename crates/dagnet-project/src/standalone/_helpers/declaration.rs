//! Validate group members against previously read jobs at their source positions.
use crate::orchestration_files::errors::FileError;
use crate::orchestration_files::main::{
    read_group_file::read_group_file, read_run_file::read_run_file,
};
use crate::orchestration_files::models::RunFile;
use std::collections::BTreeSet;

pub(crate) fn read_declaration(
    text: &str,
    group: bool,
    jobs: &BTreeSet<String>,
) -> Result<RunFile, FileError> {
    if !group {
        return read_run_file(text);
    }
    let group = read_group_file(text)?;
    for member in group.jobs {
        if !jobs.contains(&member.value) {
            return Err(FileError {
                position: member.position,
                message: format!(
                    "job group '{}': no job declares '{}'",
                    group.run.name.value, member.value
                ),
                help: None,
            });
        }
    }
    Ok(group.run)
}
