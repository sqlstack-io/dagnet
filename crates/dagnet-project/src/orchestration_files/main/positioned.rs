use crate::orchestration_files::main::position::position;
use crate::orchestration_files::models::Positioned;
use toml::Spanned;

/// The value with the position its span starts at.
pub fn positioned<T>(text: &str, spanned: Spanned<T>) -> Positioned<T> {
    let start: usize = spanned.span().start;
    Positioned {
        value: spanned.into_inner(),
        position: position(text, start),
    }
}
