use crate::orchestration_files::models::FilePosition;
/// The 1-based line and character column of byte `offset` in `text`.
pub fn position(text: &str, offset: usize) -> FilePosition {
    let before: &str = &text[..offset.min(text.len())];
    let line_start: usize = before.rfind('\n').map_or(0, |index| index + 1);
    FilePosition {
        line: before.matches('\n').count() + 1,
        column: before[line_start..].chars().count() + 1,
    }
}
