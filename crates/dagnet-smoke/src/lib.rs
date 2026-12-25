//! A test host with its own declarations: it runs the engine without DagNet's asset API, and its `fixture-host`
//! serves the API schema the UI is checked against. It is no proof of the installed product, which `make readiness`
//! checks with the installed `dgn` alone.

#![forbid(unsafe_code)]

pub mod smoke;
