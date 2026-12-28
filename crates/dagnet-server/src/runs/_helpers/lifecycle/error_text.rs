//! Node error text is normalized while a run change is read, so no caller stores or returns it raw.

/// The longest failure phase token a task process may report.
const MAX_PHASE_LENGTH: usize = 32;

pub(crate) fn is_phase_token(phase: &str) -> bool {
    (1..=MAX_PHASE_LENGTH).contains(&phase.len()) && phase.bytes().all(is_phase_byte)
}

const fn is_phase_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte == b'_'
}
