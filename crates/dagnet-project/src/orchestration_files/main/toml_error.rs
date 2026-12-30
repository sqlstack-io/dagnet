use crate::orchestration_files::main::error_at::error_at;

use crate::orchestration_files::errors::FileError;
/// A TOML syntax or type error, at the span the parser reports.
pub fn toml_error(text: &str, error: &toml::de::Error) -> FileError {
    error_at(
        text,
        error.span().map_or(0, |span| span.start),
        error.message().trim_end().to_owned(),
    )
}
