/// Variables whose value changes between otherwise identical shell commands.
pub const VOLATILE_ENVIRONMENT: [&str; 4] = ["OLDPWD", "PWD", "SHLVL", "_"];
/// The launch key's stamp of a file that does not exist.
pub const MISSING_FILE_STAMP: &[u8] = b"missing";
pub(crate) const JANITOR: &str = "janitor";
pub(crate) const SERVER: &str = "server";
pub(crate) const LOCATION: &str = "location";
pub(crate) const PUBLISH: &str = "publish";
pub(crate) const WORKER: &str = "worker";
