/// Serves the states a test set for the location, under one unchanging snapshot.
#[derive(Debug)]
pub(crate) struct SetStates;

pub(crate) struct PushedStatesTestCase {
    pub(crate) description: &'static str,
    pub(crate) changed: usize,
    pub(crate) expected_pushed: Option<usize>,
}

pub(crate) struct HeldTargetTestCase {
    pub(crate) description: &'static str,
    pub(crate) watched: bool,
    /// Another refresh pass due, and a refresh pending.
    pub(crate) pending: (bool, bool),
    pub(crate) expected_held_and_refreshed: (bool, bool),
}

pub(crate) struct HeldChecksTestCase {
    pub(crate) description: &'static str,
    pub(crate) signals_during_read: usize,
    pub(crate) expected_held: Option<&'static str>,
}
