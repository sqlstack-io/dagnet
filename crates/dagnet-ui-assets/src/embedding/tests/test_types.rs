/// `files` are written under the built UI's directory; `expected_routes` are the paths served, in table order.
pub(super) struct AssetTableTestCase {
    pub(super) description: &'static str,
    pub(super) files: &'static [&'static str],
    pub(super) expected_routes: &'static [&'static str],
}
