//! Recheck the credential and live target grant before emitting any scoped change, including keepalives.
use crate::api::constants::{STREAM_BUFFERING_HEADER, STREAM_CACHE_CONTROL};
use crate::api::models::{ChangeMessage, ChangeStream, ChangeSubscriber, NodeStatusUpdate};
use crate::api::types::ChangeWatch;
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::{IntoResponse, Response, Sse, sse::Event};
use dagnet_auth::credentials::main::sessions::authenticate_session::authenticate_session;
use dagnet_auth::credentials::main::tokens::authenticate_token::authenticate_token;
use dagnet_auth::credentials::models::{CredentialScope, SessionAccess};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use futures_util::stream;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

pub(in crate::api) fn stream_changes<W: ChangeWatch>(
    (store, subscriber): (ControlStore, ChangeSubscriber),
    (location_id, target): (Uuid, String),
    (receiver, stopped): (
        broadcast::Receiver<ChangeMessage<W::Topic>>,
        watch::Receiver<bool>,
    ),
    (updates, watch): (broadcast::Receiver<NodeStatusUpdate>, W),
) -> Response {
    let state = ChangeStream {
        store,
        subscriber,
        location_id,
        target_hash: sha256_hex(target.as_bytes()),
        target,
        receiver,
        updates,
        _watch: watch,
        stopped,
        keepalive: tokio::time::interval(Duration::from_secs(15)),
        initial: true,
        sequence: 0,
    };
    let headers = [
        (header::CACHE_CONTROL, STREAM_CACHE_CONTROL),
        (HeaderName::from_static(STREAM_BUFFERING_HEADER), "no"),
    ];
    (headers, Sse::new(stream::try_unfold(state, next_event))).into_response()
}

/// Whether the subscriber may still receive this stream, checked before every emission.
async fn still_authorized<W: ChangeWatch>(state: &ChangeStream<W>) -> Result<bool, ControlError> {
    let header = |value: &HeaderValue| {
        value
            .to_str()
            .map(str::to_owned)
            .map_err(|error| ControlError::Invalid(error.to_string()))
    };
    match &state.subscriber {
        ChangeSubscriber::Development => Ok(true),
        ChangeSubscriber::Location(token) => {
            let identity = authenticate_token(&state.store, &header(token)?).await?;
            Ok(identity.is_some_and(|identity| {
                identity.scope
                    == CredentialScope::Location {
                        location_id: state.location_id,
                    }
            }))
        }
        ChangeSubscriber::Person {
            principal_id,
            session,
            default_role,
            ..
        } => {
            if let Some(session) = session {
                let identity =
                    authenticate_session(&state.store, &header(session)?, SessionAccess::Read)
                        .await?;
                if identity.is_none_or(|identity| identity.principal_id != *principal_id) {
                    return Ok(false);
                }
            }
            W::holds_view(
                &state.store,
                *principal_id,
                (state.location_id, &state.target),
                *default_role,
            )
            .await
        }
    }
}

/// Revalidate every emission and number each person's events for gap detection within this connection.
async fn next_event<W: ChangeWatch>(
    mut state: ChangeStream<W>,
) -> Result<Option<(Event, ChangeStream<W>)>, ControlError> {
    let emit = |mut state: ChangeStream<W>, event: Event| {
        let event = if matches!(state.subscriber, ChangeSubscriber::Person { .. }) {
            state.sequence += 1;
            event.id(format!("1:{}", state.sequence))
        } else {
            event
        };
        Ok(Some((event, state)))
    };
    loop {
        if *state.stopped.borrow() {
            return Ok(None);
        }
        let message = if std::mem::take(&mut state.initial) {
            Some(ChangeMessage::Resync)
        } else {
            tokio::select! {
                _ = state.stopped.changed() => return Ok(None),
                _ = state.keepalive.tick() => None,
                message = state.receiver.recv() => match message {
                    Ok(message) => Some(message),
                    Err(broadcast::error::RecvError::Lagged(_)) => Some(ChangeMessage::Resync),
                    Err(broadcast::error::RecvError::Closed) => return Ok(None),
                },
                update = state.updates.recv() => match update {
                    Ok(update) if update.location_id == state.location_id && update.target_hash == state.target_hash => {
                        if !still_authorized(&state).await? {
                            return Ok(None);
                        }
                        let data = match state.subscriber {
                            ChangeSubscriber::Person { .. } => update.person_data.unwrap_or(update.data),
                            _ => update.data,
                        };
                        let event = Event::default().event("changed").data(&*data);
                        return emit(state, event);
                    }
                    Ok(_) => continue,
                    Err(broadcast::error::RecvError::Lagged(_)) => Some(ChangeMessage::Resync),
                    Err(broadcast::error::RecvError::Closed) => return Ok(None),
                },
            }
        };
        let keepalive = message.is_none();
        let topic = match message {
            Some(ChangeMessage::Changed {
                location_id,
                target_hash,
                topic,
            }) => {
                if location_id != state.location_id || target_hash != state.target_hash {
                    continue;
                }
                let person = matches!(state.subscriber, ChangeSubscriber::Person { .. });
                let Some(topic) = W::visible_topic(topic, location_id, person) else {
                    continue;
                };
                Some(topic)
            }
            Some(ChangeMessage::Resync) => Some("all".into()),
            Some(ChangeMessage::CredentialsChanged) | None => None,
        };
        let mut notice = serde_json::json!({"topic": topic});
        if let ChangeSubscriber::Person {
            principal_id,
            default_role,
            view,
            ..
        } = &state.subscriber
            && let Some(id) = topic.as_deref().and_then(|name| name.strip_prefix("run:"))
            && let Ok(id) = Uuid::parse_str(id)
            && let Some(delta) = state
                ._watch
                .run_delta(
                    &state.store,
                    (*principal_id, *default_role),
                    (state.location_id, &state.target),
                    (id, &state.receiver, view),
                )
                .await?
        {
            notice["delta"] = delta;
        }
        if !still_authorized(&state).await? {
            return Ok(None);
        }
        if topic.is_some() {
            let event = Event::default()
                .event("changed")
                .json_data(notice)
                .map_err(|error| ControlError::Invalid(error.to_string()))?;
            return emit(state, event);
        }
        if keepalive {
            let event = Event::default().event("keepalive").data("{}");
            return emit(state, event);
        }
    }
}
