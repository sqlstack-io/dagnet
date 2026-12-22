use serde::Serialize;
/// Local credential commands cannot return a warehouse work record.
#[derive(Debug, Serialize)]
pub(crate) enum NoWorkRecord {}
