use crate::api::constants::STANDALONE_LOGIN_PAGE;
use axum::Router;
use dagnet_store::store::models::ControlStore;

/// Mount behind the person guard for signed-in CLI sessions.
pub fn publisher_routes(store: &ControlStore) -> Router<ControlStore> {
    super::_scoped_publisher::scoped_publisher(store, STANDALONE_LOGIN_PAGE.browser.key_prefix)
}
