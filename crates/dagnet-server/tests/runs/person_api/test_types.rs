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

pub(crate) struct HeldPageTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: crate::store_test_types::Backend,
    pub(crate) expected_selection: serde_json::Value,
}

pub(crate) struct PersonReadTestCase {
    pub(crate) description: &'static str,
    pub(crate) default_role: dagnet_server::api::models::DefaultRole,
    pub(crate) path: &'static str,
    pub(crate) expected_status: u16,
    pub(crate) expected_body: serde_json::Value,
}

/// One read of a target's snapshot document: who reads, which kind, the ETag they already hold, and what they get back.
pub(crate) struct SnapshotDocumentTestCase {
    pub(crate) description: &'static str,
    /// The reader's name, and the name of the custom role it holds.
    pub(crate) reader: &'static str,
    /// A custom role the location publishes with view on these nodes, assigned to the reader.
    pub(crate) viewed_nodes: &'static [&'static str],
    pub(crate) kind: &'static str,
    /// The If-None-Match the request sends; `{etag}` stands for the ETag a reader of every node got.
    pub(crate) if_none_match: &'static str,
    pub(crate) expected_status: u16,
    /// Whether the response names the current snapshot as its ETag.
    pub(crate) answers: bool,
    pub(crate) expected_body: serde_json::Value,
}
