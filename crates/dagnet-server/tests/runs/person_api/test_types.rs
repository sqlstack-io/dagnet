use serde::Serialize;
use uuid::Uuid;

#[derive(serde::Deserialize)]
pub(crate) struct FakeFollow {
    pub(crate) events_after: i64,
    pub(crate) notes_after: i64,
}

/// One fake check result: which check was read and how many results were asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct FakeCheck {
    pub(crate) check: String,
    pub(crate) limit: u32,
}

/// The fake host's event page: the page it was asked for, echoed back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct FakeEventPage {
    pub(crate) run: Option<Uuid>,
    pub(crate) after: i64,
    pub(crate) limit: u32,
    pub(crate) types: Vec<String>,
}

pub(crate) struct PersonReadTestCase {
    pub(crate) description: &'static str,
    pub(crate) default_role: dagnet_server::api::models::DefaultRole,
    pub(crate) path: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_body: serde_json::Value,
}
