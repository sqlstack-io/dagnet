use crate::authorization::actions::Action;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::AuditContext;
use uuid::Uuid;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DefaultRole {
    None,
    Viewer,
    AnonymousRunReader { evidence: bool },
}
impl AmbientGrant<Action> for DefaultRole {
    fn ambient_grant(&self, action: Action) -> Option<String> {
        (*self == Self::Viewer && action == Action::View)
            .then(|| "default:viewer".into())
            .or_else(|| {
                (matches!(self, Self::AnonymousRunReader { .. })
                    && (action == Action::View
                        || (matches!(self, Self::AnonymousRunReader { evidence: true })
                            && action == Action::ViewEvidence)))
                    .then(|| "anonymous-run-reads".into())
            })
    }
}
pub(crate) struct RoleFixture {
    pub(crate) context: AuditContext,
    pub(crate) location_id: Uuid,
    pub(crate) administrator: Uuid,
    pub(crate) member_id: Uuid,
}

/// One person or anonymous caller of the decision matrix, with the ambient role the server gives the request.
pub(crate) struct MatrixSubject {
    pub(crate) label: String,
    pub(crate) principal: uuid::Uuid,
    pub(crate) default_role: DefaultRole,
}
