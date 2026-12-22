//! The CLI and location use the same authenticated origin and refusal handling as a worker.

use crate::bindings::_helpers::python::commands::LOGIN_HOST;
use dagnet_api::api::main::{client_response::client_response, connect_client::connect_client};
use dagnet_api::api::models::ClientRelease;
use dagnet_commands::argv::models::{Namespace, Value as Argument};
use dagnet_commands::person_login::main::resolve_origin::resolve_origin;
use dagnet_commands::person_login::main::{
    authorized::authorized, connect::connect, environment_api_key::environment_api_key,
    load_credential::load_credential,
};
use dagnet_commands::person_login::models::{PersonClient, PersonCredential};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::{PyErr, PyResult, Python, pyclass, pymethods};
use reqwest::{Method, Url};
use serde_json::Value;
use tokio::runtime::{Builder, Runtime};
const HTTPS: &str = "https";

#[pyclass(module = "dagnet._native")]
pub(crate) struct PublicationClient {
    runtime: Runtime,
    base: Url,
    caller: Caller,
}

enum Caller {
    Key(reqwest::Client),
    Person(PersonClient, String, String),
    Confirmed(reqwest::Client, String),
    Session(PersonClient, Box<PersonCredential>),
}

#[pymethods]
impl PublicationClient {
    #[new]
    #[pyo3(signature=(origin, credential, location, target))]
    fn new(origin: &str, credential: Option<&str>, location: &str, target: &str) -> PyResult<Self> {
        Self::for_target(origin, credential, (location, target), false)
    }

    #[staticmethod]
    #[pyo3(signature=(origin, credential, scope, allow_http_login))]
    fn for_target(
        origin: &str,
        credential: Option<&str>,
        scope: (&str, &str),
        allow_http_login: bool,
    ) -> PyResult<Self> {
        let (location, target) = scope;
        let key = match credential {
            Some(token) => Some(token.to_owned()),
            None => environment_api_key(LOGIN_HOST.key_env)?,
        };
        let (mut base, caller) = if let Some(key) = key {
            let connection = connect_client(
                origin,
                &key,
                ClientRelease {
                    header: "x-dagnet-version",
                    version: Some(env!("CARGO_PKG_VERSION")),
                },
            )
            .map_err(invalid)?;
            if connection.base_url.scheme() != HTTPS
                && !matches!(
                    connection.base_url.host_str(),
                    Some("localhost" | "127.0.0.1" | "[::1]")
                )
            {
                return Err(PyValueError::new_err("Snapshot publication requires HTTPS"));
            }
            (connection.base_url, Caller::Key(connection.client))
        } else {
            let mut args = Namespace::default();
            args.set("login_server", Argument::Str(origin.into()));
            args.set("target", Argument::Str(target.into()));
            args.set("allow_http_login", Argument::Bool(allow_http_login));
            let origin = resolve_origin(LOGIN_HOST, &args).map_err(invalid)?;
            if origin.starts_with("http://") {
                drop(dagnet_commands::terminal::main::write_output::write_output(
                    &[(
                        dagnet_commands::argv::models::Stream::Stderr,
                        "Warning: plain HTTP exposes your CLI session to anyone who can read network traffic.\n",
                    )],
                ));
            }
            (
                Url::parse(&origin).map_err(invalid)?,
                Caller::Person(connect(&origin, None)?, location.into(), target.into()),
            )
        };
        let runtime = Builder::new_current_thread().enable_all().build()?;
        base.path_segments_mut()
            .map_err(|()| invalid("Invalid server origin"))?
            .pop_if_empty()
            .extend([
                "api",
                "v1",
                "locations",
                location,
                "targets",
                target,
                "snapshots",
            ]);
        Ok(Self {
            runtime,
            base,
            caller,
        })
    }

    fn prepare(&mut self, py: Python<'_>, name: &str, confirmation: (bool, &str)) -> PyResult<()> {
        let Caller::Person(client, location, target) = &self.caller else {
            return Ok(());
        };
        if name == dagnet_store::snapshots::constants::DEFAULT {
            let (no_browser, checkout) = confirmation;
            let details: Value = serde_json::from_str(checkout).map_err(invalid)?;
            let body =
                serde_json::json!({"location_id":location,"target":target,"checkout":details});
            let secret = py.detach(|| {
                self.runtime.block_on(
                    dagnet_commands::person_login::main::confirm_publication::confirm_publication(
                        LOGIN_HOST.program,
                        client,
                        (no_browser, body),
                        &|message| {
                            drop(dagnet_commands::terminal::main::write_output::write_output(
                                &[(dagnet_commands::argv::models::Stream::Stderr, message)],
                            ));
                        },
                    ),
                )
            })?;
            self.caller = Caller::Confirmed(client.client.clone(), secret);
        } else {
            let credential = load_credential(LOGIN_HOST, &client.origin)?
                .ok_or_else(|| invalid("Not signed in; run dgn login or set DAGNET_API_KEY"))?;
            self.base
                .path_segments_mut()
                .map_err(|()| invalid("Invalid server origin"))?
                .pop()
                .push("session-snapshots");
            self.caller = Caller::Session(connect(&client.origin, None)?, Box::new(credential));
        }
        Ok(())
    }

    #[pyo3(signature=(segments, body=None, upload=None))]
    fn request(
        &self,
        py: Python<'_>,
        segments: Vec<String>,
        body: Option<&str>,
        upload: Option<Vec<u8>>,
    ) -> PyResult<String> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| invalid("Invalid server origin"))?
            .extend(segments);
        let send = |method| -> PyResult<_> {
            Ok(match &self.caller {
                Caller::Key(client) => client.request(method, url),
                Caller::Person(..) => {
                    return Err(invalid("Confirm the checkout before publishing"));
                }
                Caller::Confirmed(client, secret) => client.request(method, url).header(
                    reqwest::header::AUTHORIZATION,
                    format!("Publication {secret}"),
                ),
                Caller::Session(client, credential) => {
                    authorized(client, method, url.path(), credential)?
                }
            })
        };
        let request = match (body, upload) {
            (None, None) => send(Method::GET)?,
            (Some(json), None) => {
                send(Method::POST)?.json(&serde_json::from_str::<Value>(json).map_err(invalid)?)
            }
            (None, Some(bytes)) => send(Method::PUT)?.body(bytes),
            _ => return Err(PyValueError::new_err("Expected a single request body")),
        };
        let result: Value = py
            .detach(|| self.runtime.block_on(client_response(request)))
            .map_err(invalid)?;
        Ok(result.to_string())
    }
}

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}
