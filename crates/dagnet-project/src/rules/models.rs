//! Effective limits and host-independent diagnostics. Hosts supply their own source locations.
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolLimits {
    pub declared: BTreeMap<String, u32>,
    pub targets: BTreeMap<String, BTreeMap<String, u32>>,
}

impl PoolLimits {
    #[must_use]
    pub fn on(&self, target: &str) -> &BTreeMap<String, u32> {
        self.targets.get(target).unwrap_or(&self.declared)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    #[default]
    InvalidValue,
    UnknownKey,
    UndeclaredPool,
    ExcessAmount,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    pub rule: Rule,
    pub path: String,
    pub allowed: Vec<String>,
    pub message: String,
    pub help: Option<String>,
}

impl Problem {
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }
}
