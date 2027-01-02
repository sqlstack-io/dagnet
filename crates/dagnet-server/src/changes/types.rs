pub type ChangeMessage = crate::api::models::ChangeMessage<crate::changes::models::ChangeTopic>;

pub type ReadSlot<V> = std::sync::Arc<tokio::sync::Mutex<Option<V>>>;
