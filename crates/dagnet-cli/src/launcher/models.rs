use crate::argv::models::{TypeFailure, Value};
use crate::argv::types::ArgvHost;
use dagnet_core::text::main::python_str_repr::python_str_repr;
use std::path::Path;

/// The host release and executable pair that can serve an invocation.
#[derive(Debug)]
pub struct LaunchContext<'a> {
    pub domain: &'a str,
    pub version: &'a str,
    pub program: &'a Path,
    pub python_cli: &'a Path,
}
#[derive(Debug)]
pub(crate) struct AssetHost;

impl ArgvHost for AssetHost {
    fn convert(&mut self, _: &str, text: &str) -> Result<Value, TypeFailure> {
        Ok(Value::Str(text.to_owned()))
    }
    fn repr(&self, text: &str) -> String {
        python_str_repr(text)
    }
    fn program_version(&mut self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }
}
