//! `dgn server` documents the shared contract less the routes it does not mount.
use crate::api::constants::{STANDALONE_LOGIN_PAGE, STANDALONE_UNMOUNTED_PATHS};
use crate::api::main::transport::openapi_document::openapi_document;
use crate::api::models::StandaloneContract;
use utoipa::OpenApi;
use utoipa::openapi::schema::{ObjectBuilder, SchemaType};

#[must_use]
pub fn standalone_openapi_document() -> utoipa::openapi::OpenApi {
    let mut document = openapi_document(
        STANDALONE_LOGIN_PAGE,
        StandaloneContract::openapi(),
        utoipa::openapi::OpenApi::default(),
    );
    document
        .paths
        .paths
        .retain(|path, _| !STANDALONE_UNMOUNTED_PATHS.contains(&path.as_str()));
    document
        .components
        .get_or_insert_with(Default::default)
        .schemas
        .insert(
            "Value".into(),
            ObjectBuilder::new()
                .schema_type(SchemaType::AnyValue)
                .into(),
        );
    document
}
