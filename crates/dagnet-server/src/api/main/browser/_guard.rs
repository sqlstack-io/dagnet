use crate::api::constants::{CLI_LOGIN_PAGE, HTTP_LOGIN_ALLOWED, HTTP_LOGIN_HEADER};
use crate::api::{
    _helpers::browser::browser_guard::check_request,
    main::{transport::_deny::deny, transport::_private_cache_control::private_cache_control},
    models::{BrowserNames, BrowserOrigin, CliLoginPolicy},
};
use axum::{
    Extension,
    extract::{Request, State},
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};
use dagnet_api::api::errors::ApiError;
/// Refuses a trusted peer under another site's `Host`, as a DNS-rebinding page sends, then checks writes.
pub(in crate::api) async fn guard(
    State(names): State<BrowserNames>,
    Extension(origin): Extension<BrowserOrigin>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let (context, allowed) = check_request(&request, &origin, names)?;
    let http = origin.0.starts_with("http://");
    let cli = request.uri().path().starts_with("/api/auth/cli/")
        || request.uri().path() == CLI_LOGIN_PAGE
        || super::_session_header::session_header(request.headers());
    let enabled = request
        .extensions()
        .get::<CliLoginPolicy>()
        .is_some_and(|policy| policy.allow_http_login);
    let mut response = if !allowed || (http && cli && !enabled) {
        deny(&context)?
    } else {
        request.extensions_mut().insert(context);
        next.run(request).await
    };
    private_cache_control(&mut response);
    if http && cli && enabled && response.status().is_success() {
        response.headers_mut().insert(
            HTTP_LOGIN_HEADER,
            HeaderValue::from_static(HTTP_LOGIN_ALLOWED),
        );
    }
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
