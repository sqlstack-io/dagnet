//! Select one authentication method before starting the listener.
use crate::argv::{main::text::text, models::Namespace};
use crate::server_config::models::ServerConfig;
use dagnet_server::api::models::{ApiAuthentication, HumanLogin};
use dagnet_store::store::errors::ControlError;
use serde_json::json;

pub fn control_authentication(
    namespace: &Namespace,
    config: &ServerConfig,
) -> Result<ApiAuthentication, ControlError> {
    if config
        .server
        .cli_session_minutes
        .is_some_and(|minutes| minutes < dagnet_auth::credentials::constants::MIN_CLI_IDLE_MINUTES)
    {
        return Err(ControlError::Invalid(
            "[server] cli_session_minutes must be at least 5".into(),
        ));
    }
    let password = text(namespace, "control_password_origin")
        .or_else(|| config.server.password_origin.clone());
    let login = match (password, config.trusted_proxy.clone(), config.oidc.clone()) {
        (None, None, None) => HumanLogin::None,
        (Some(origin), None, None) => HumanLogin::Password(origin),
        (None, Some(settings), None) => HumanLogin::TrustedProxy(settings),
        (None, None, Some(settings)) => HumanLogin::Oidc(settings),
        (_, Some(_), _) => {
            return Err(ControlError::Invalid(
                "trusted-proxy authentication cannot be combined with other human authentication modes".into(),
            ));
        }
        _ => {
            return Err(ControlError::Invalid(
                "OIDC authentication cannot be combined with other human authentication modes"
                    .into(),
            ));
        }
    };
    Ok(ApiAuthentication {
        login,
        default_role: serde_json::from_value(json!(
            text(namespace, "control_default_role")
                .or_else(|| config.server.default_role.clone())
                .unwrap_or_else(|| "none".into())
        ))
        .map_err(|_| ControlError::Invalid("default role must be none or viewer".into()))?,
    })
}
