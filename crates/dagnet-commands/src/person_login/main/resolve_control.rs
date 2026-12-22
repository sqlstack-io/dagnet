use crate::argv::models::Namespace;
use crate::person_login::models::LoginHost;
pub fn resolve_control(host: LoginHost, args: Namespace) -> Result<Namespace, std::io::Error> {
    crate::person_login::_helpers::session::control::resolve(host, args)
}
