use crate::dispatch::models::{CallShape, Field, Route, Source};
pub(crate) const fn same(name: &'static str) -> Field {
    Field {
        name,
        source: Source::Attr(name),
    }
}

pub(crate) const fn route(
    slot: &'static str,
    implementation: &'static str,
    arguments: &'static [Field],
) -> Route {
    Route {
        slot,
        implementation,
        arguments,
        shape: CallShape {
            slot_positional: 0,
            implementation_keywords: true,
        },
        implementation_extra: None,
        unavailable_code: None,
    }
}
