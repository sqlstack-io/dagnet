#[derive(Clone, Copy, Debug)]
pub enum RunProcessExit {
    Code(i64),
    Absent,
}

impl RunProcessExit {
    pub const fn code(self) -> Option<i64> {
        match self {
            Self::Code(code) => Some(code),
            Self::Absent => None,
        }
    }
}
