//! The built web UI `dgn server` serves.

use dagnet_server::api::models::UiAsset;

/// The built web UI, embedded by the build script under the `ui` feature; empty without it.
pub(crate) fn ui_assets() -> &'static [UiAsset] {
    static UI_ASSETS: &[UiAsset] = include!(concat!(env!("OUT_DIR"), "/ui_assets.rs"));
    UI_ASSETS
}
