pub(crate) struct SilencingProxy {
    pub(crate) pool: sqlx_postgres::PgPool,
    pub(crate) silence: tokio::sync::watch::Sender<bool>,
    pub(crate) task: tokio::task::JoinHandle<()>,
}
