//! Cases of the probe host test.

/// One Python expression over the probe host's module and its expected `repr`.
pub(crate) struct ProbeHostTestCase {
    pub(crate) description: &'static str,
    pub(crate) expression: &'static str,
    pub(crate) expected_repr: &'static str,
}
