#[derive(Clone, Copy, Debug)]
pub enum TaskProcessExit {
    Code(i64),
    Absent,
}

impl TaskProcessExit {
    pub const fn code(self) -> Option<i64> {
        match self {
            Self::Code(code) => Some(code),
            Self::Absent => None,
        }
    }
}
