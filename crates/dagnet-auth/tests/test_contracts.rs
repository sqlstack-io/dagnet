//! Store and credential contracts against a disposable control plane.

#[path = "access/test_contracts.rs"]
mod authorization;
#[path = "credentials/store/faults/helpers.rs"]
pub(crate) mod fault_helpers;
#[path = "credentials/store/faults/test_types.rs"]
pub(crate) mod fault_types;
#[path = "../../dagnet-store/tests/store/fixture/helpers.rs"]
mod store_helpers;
#[path = "../../dagnet-store/tests/store/fixture/test_types.rs"]
mod store_test_types;

#[path = "credentials/store/schema/test_contracts.rs"]
pub(crate) mod schema;

#[path = "access/locations/helpers.rs"]
mod location_helpers;
