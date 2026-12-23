//! What a server says about the web UI its build script embeds.

/// The server's names for its UI build; a missing build is a Cargo warning unless the required variable is set.
#[derive(Clone, Copy, Debug)]
pub struct UiBuild<'a> {
    /// The server as messages name it, such as `dgn server`.
    pub server: &'a str,
    /// The built UI, relative to the crate's manifest directory.
    pub dist: &'a str,
    /// The environment variable that names another built UI to embed.
    pub dist_variable: &'a str,
    /// The environment variable that turns a missing build into a build failure.
    pub required_variable: &'a str,
    /// How to build the UI, for the message about a missing build.
    pub build_hint: &'a str,
}
