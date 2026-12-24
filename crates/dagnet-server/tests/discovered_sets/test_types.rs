//! The readers a discovered-sets read is checked for, and what each should see.

use dagnet_auth::access::models::RoleKey;

/// A set as read back: its name, assets and node keys.
pub(crate) type SeenSet = (String, Vec<String>, Vec<String>);

pub(crate) struct ViewableTestCase {
    pub(crate) description: &'static str,
    pub(crate) reader: &'static str,
    /// A custom role the location publishes with view on these nodes, assigned or not.
    pub(crate) published_role: (&'static str, &'static [&'static str]),
    pub(crate) role: RoleKey,
    pub(crate) expected_sets: Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)>,
}
