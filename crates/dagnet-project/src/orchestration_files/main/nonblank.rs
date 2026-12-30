use crate::orchestration_files::main::error_at::error_at;
use crate::orchestration_files::main::positioned::positioned;
use crate::orchestration_files::models::Positioned;
use toml::Spanned;

use crate::orchestration_files::errors::FileError;
/// A string that must hold more than whitespace.
pub fn nonblank(
    text: &str,
    value: Spanned<String>,
    what: &str,
) -> Result<Positioned<String>, FileError> {
    if value.get_ref().trim().is_empty() {
        return Err(error_at(
            text,
            value.span().start,
            format!("{what} must not be blank"),
        ));
    }
    Ok(positioned(text, value))
}
