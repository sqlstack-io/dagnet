use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::Response;
use chrono::Utc;
use uuid::Uuid;

use crate::api::constants::RUNS_PATH_PREFIX;
use crate::health::models::ServerHealth;
use dagnet_api::api::constants::MAX_REFUSAL_REASON_CHARS;
use dagnet_api::api::models::{ApiErrorBody, ApiErrorCode, ErrorCause, ErrorReply};
use dagnet_store::causes::main::log_cause::log_cause;
pub(crate) fn error_reply(
    mut response: Response,
    (request_id, read): (Uuid, &str),
    health: &ServerHealth,
    redact_text: crate::api::types::RedactText,
) -> Response {
    let Some(ErrorReply { mut body, cause }) = response.extensions_mut().remove::<ErrorReply>()
    else {
        return response;
    };
    let Some(cause) = cause else {
        let status = response.status();
        let run = addressed_run(read);
        let Some(line) = failure_line(status, (request_id, read, run), (&body, redact_text)) else {
            return response;
        };
        body.request_id = Some(request_id);
        body.run_id = run;
        let logged_by_its_read = status == StatusCode::GATEWAY_TIMEOUT;
        if !logged_by_its_read {
            eprintln!("{line}");
        }
        return rewritten(response, &body);
    };
    let cause = health.locate(cause);
    let since = health.control_failed(&cause, (Utc::now(), Some(request_id)));
    log_cause(Some(request_id), &cause);
    body.request_id = Some(request_id);
    body.error.clone_from(&cause.message);
    body.cause = Some(ErrorCause {
        case: cause.case,
        since,
    });
    rewritten(response, &body)
}

/// `response` with `body` in place of the body it had.
fn rewritten(response: Response, body: &ApiErrorBody) -> Response {
    let Ok(bytes) = serde_json::to_vec(body) else {
        return response;
    };
    let (mut parts, _) = response.into_parts();
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(bytes))
}

/// The run a `/api/runs/{run_id}/...` or `/api/control/locations/{location_id}/targets/{target}/runs/{run_id}/...` request addresses.
fn addressed_run(read: &str) -> Option<Uuid> {
    let (_, path) = read.split_once(' ')?;
    let rest = path.strip_prefix(RUNS_PATH_PREFIX).or_else(|| {
        let segments: Vec<&str> = path.splitn(9, '/').collect();
        match segments.as_slice() {
            [
                "",
                "api",
                "control",
                "locations",
                _,
                "targets",
                _,
                "runs",
                rest,
            ] => Some(*rest),
            _ => None,
        }
    })?;
    let segment = rest.split('/').next()?;
    let Ok(run_id) = Uuid::parse_str(segment) else {
        return None;
    };
    Some(run_id)
}

/// The log line for a refused or failed request without a control database cause, naming the request, what it asked, its status, code, field and run, and the redacted start of its reason; none for a 401, 403 or 404 that addresses no run, the everyday answer to an expired session or a missing item, nor for a success. A wrong-shaped body's reason can quote request values, so it is left out.
pub(crate) fn failure_line(
    status: StatusCode,
    (request_id, read, run): (Uuid, &str, Option<Uuid>),
    (body, redact_text): (&ApiErrorBody, crate::api::types::RedactText),
) -> Option<String> {
    let quiet = match status {
        status if status.is_server_error() => false,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => run.is_none(),
        status => !status.is_client_error(),
    };
    if quiet {
        return None;
    }
    let detail: String = [
        body.code.map(|code| format!("code {}", code.as_str())),
        body.field.as_ref().map(|field| format!("field {field}")),
        run.map(|run_id| format!("run {run_id}")),
    ]
    .into_iter()
    .flatten()
    .map(|part| format!(", {part}"))
    .collect();
    let verb = if status.is_server_error() {
        "Failed"
    } else {
        "Refused"
    };
    let reason = if body.code == Some(ApiErrorCode::WrongShape) {
        "the body doesn't have the shape this route takes".to_owned()
    } else {
        redact_text(
            &body
                .error
                .chars()
                .take(MAX_REFUSAL_REASON_CHARS)
                .collect::<String>(),
        )
    };
    Some(format!(
        "{verb} {read} with HTTP {} (request {request_id}{detail}): {reason}",
        status.as_u16()
    ))
}
