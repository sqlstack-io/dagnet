use crate::api::_helpers::machine::unauthorized::unauthorized;
use crate::api::_helpers::transport::bearer_token::bearer_token;
use axum::http::{HeaderMap, header};
use dagnet_api::api::errors::ApiError;
pub(in crate::api) fn bearer(headers: &HeaderMap) -> Result<&str, ApiError> {
    let value = headers
        .get(header::AUTHORIZATION)
        .ok_or_else(unauthorized)?
        .to_str()
        .map_err(|_| unauthorized())?;
    bearer_token(value).ok_or_else(unauthorized)
}
